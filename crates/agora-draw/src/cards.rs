//! One card per crate, with the same fields as the terminal part card.

use crate::text::{esc, plural};
use agora_graph::Graph;
use agora_layout::{depth_name, depths};
use agora_model::{Node, NodeId, Value, Vocab};
use std::collections::BTreeMap;

struct Ctx<'a> {
    graph: &'a Graph,
    vocab: &'a Vocab,
    slugs: &'a BTreeMap<NodeId, String>,
    public: bool,
}

fn attr_str<'a>(n: &'a Node, key: &str) -> Option<&'a str> {
    n.attrs.get(key)?.as_str()
}

fn strings(v: &Value) -> Option<Vec<&str>> {
    v.as_array()?.iter().map(Value::as_str).collect()
}

fn plated(n: &Node) -> Option<u8> {
    n.layer.filter(|l| *l <= 7)
}

fn from_config(n: &Node) -> bool {
    attr_str(n, "layer.from") == Some("config")
}

fn shown_name(of: &Node, from: &Node) -> String {
    if of.repo == from.repo {
        of.name.clone()
    } else {
        format!("{}/{}", of.repo, of.name)
    }
}

fn dim(text: &str) -> String {
    format!("<span class=\"dim\">{}</span>", esc(text))
}

fn words(items: &[&str]) -> String {
    items
        .iter()
        .map(|s| format!("<b>{}</b>", esc(s)))
        .collect::<Vec<_>>()
        .join(" ")
}

fn row(out: &mut String, label: &str, value: &str) {
    out.push_str(&format!("<dt>{label}</dt><dd>{value}</dd>\n"));
}

impl Ctx<'_> {
    /// Links to the cards of the crates in the list, each with its layer.
    fn links(&self, list: &[&NodeId], from: &Node) -> String {
        let mut nodes: Vec<&Node> = list.iter().filter_map(|id| self.graph.node(id)).collect();
        nodes.sort_by(|a, b| (&a.name, &a.repo).cmp(&(&b.name, &b.repo)));
        nodes.dedup_by(|a, b| a.id == b.id);
        nodes
            .iter()
            .map(|n| {
                let name = esc(&shown_name(n, from));
                let layer = plated(n).map_or(String::new(), |l| {
                    format!(" <span class=\"muted\">L{l}</span>")
                });
                match self.slugs.get(&n.id) {
                    Some(slug) => format!("<a href=\"#card-{slug}\">{name}</a>{layer}"),
                    None => format!("{name}{layer}"),
                }
            })
            .collect::<Vec<_>>()
            .join("  ")
    }

    fn outside(&self, n: &Node) -> String {
        match n.attrs.get("cargo.third_party") {
            None => dim("not read"),
            Some(v) => match (strings(v), v.as_u64()) {
                (Some(names), _) if names.is_empty() => dim("none"),
                (Some(names), _) => {
                    format!(
                        "{}: {}",
                        plural(names.len(), "crate", "crates"),
                        words(&names)
                    )
                }
                (None, Some(0)) => dim("none"),
                (None, Some(c)) => plural(c as usize, "crate", "crates"),
                _ => dim("not read"),
            },
        }
    }

    fn modules(&self, n: &Node) -> String {
        match n.attrs.get("cargo.modules").and_then(strings) {
            None => dim("not read"),
            Some(m) if m.is_empty() => dim("none"),
            Some(m) => format!("{}: {}", plural(m.len(), "module", "modules"), words(&m)),
        }
    }

    fn release(&self, n: &Node) -> String {
        let parts: Vec<String> = ["cargo.version", "cargo.license"]
            .iter()
            .filter_map(|k| attr_str(n, k))
            .map(esc)
            .collect();
        if parts.is_empty() {
            dim("not set")
        } else {
            parts.join(" ")
        }
    }

    /// Reads and edits agents made in the crate; `None` unless the view was asked for them.
    fn spend(&self, n: &Node) -> Option<String> {
        let get = |k: &str| n.attrs.get(k).and_then(Value::as_u64);
        let (reads, edits, sessions) = (
            get("spend.reads")?,
            get("spend.edits")?,
            get("spend.sessions")?,
        );
        if reads + edits == 0 {
            return Some(dim("no reads or edits"));
        }
        let n = |x: u64| usize::try_from(x).unwrap_or(usize::MAX);
        Some(format!(
            "{}, {} in {}",
            plural(n(reads), "read", "reads"),
            plural(n(edits), "edit", "edits"),
            plural(n(sessions), "session", "sessions"),
        ))
    }

    fn checks(&self, n: &Node, layer: u8) -> Vec<(&'static str, String)> {
        let mut checks = Vec::new();
        let broken: Vec<&Node> = self
            .graph
            .layer_violations()
            .into_iter()
            .filter(|(from, _)| *from == n.id)
            .filter_map(|(_, to)| self.graph.node(&to))
            .collect();
        if broken.is_empty() {
            checks.push((
                "ok",
                "layer rule ok: every dependency points down".to_string(),
            ));
        } else {
            let names: Vec<String> = broken
                .iter()
                .map(|b| format!("{} (L{})", shown_name(b, n), b.layer.unwrap_or(0)))
                .collect();
            checks.push((
                "alert",
                format!(
                    "layer rule broken: L{layer} depends upward on {}",
                    names.join(", ")
                ),
            ));
        }
        if self.vocab.kind(&n.kind).is_some() {
            let origin = if from_config(n) { " (config)" } else { "" };
            checks.push((
                "ok",
                format!("plate ok: layer {layer}, kind {}{origin}", n.kind),
            ));
        } else {
            checks.push((
                "alert",
                format!("plate wrong: kind {} is not in the vocabulary", n.kind),
            ));
        }
        if let Some((_, own, plate)) = self
            .graph
            .plate_conflicts()
            .into_iter()
            .find(|(id, _, _)| *id == n.id)
        {
            checks.push((
                "amber",
                format!("plate conflict: crate says L{own}, config says L{plate}; the crate wins"),
            ));
        }
        checks
    }

    fn card(&self, n: &Node, depth: usize) -> String {
        let slug = &self.slugs[&n.id];
        let mut out = format!("<article class=\"card\" id=\"card-{slug}\">\n");
        let badge = match plated(n) {
            Some(l) => format!("<span class=\"badge\">L{l}</span>"),
            None => "<span class=\"badge amber\">NEEDS A PLATE</span>".to_string(),
        };
        out.push_str(&format!(
            "<h3>{} {badge}</h3>\n<p class=\"back\"><a href=\"#map\">back to the map</a></p>\n<dl>\n",
            esc(&n.name)
        ));

        let kind = match self.vocab.kind(&n.kind) {
            Some(k) => format!(
                "{} <b>{}</b> <span class=\"muted\">{}</span>",
                esc(&k.glyph),
                esc(&k.label),
                esc(&k.meaning)
            ),
            None => format!("<b>{}</b>", esc(&n.kind)),
        };
        row(&mut out, "KIND", &kind);

        let mut repo = esc(&n.repo);
        if !self.public
            && let Some(dir) = attr_str(n, "cargo.manifest_dir").filter(|d| *d != ".")
        {
            repo.push_str(&format!("  <span class=\"muted\">{}</span>", esc(dir)));
        }
        row(&mut out, "REPO", &repo);

        let layer = match plated(n) {
            Some(l) => {
                let name = self.vocab.layer(l).map_or("", |d| d.name.as_str());
                let origin = if from_config(n) {
                    "  <span class=\"muted\">from config</span>"
                } else {
                    ""
                };
                format!("<b>L{l}</b> {}{origin}", esc(name))
            }
            None => "<span class=\"amber\">not labelled</span>".to_string(),
        };
        row(&mut out, "LAYER", &layer);
        row(
            &mut out,
            "DEPTH",
            &format!(
                "<b>d{depth},</b> <span class=\"muted\">{}</span>",
                esc(&depth_name(depth))
            ),
        );
        match (&n.description, self.public) {
            (Some(d), _) => row(&mut out, "SAYS", &esc(d)),
            (None, false) => row(&mut out, "SAYS", &dim("no description yet")),
            (None, true) => {}
        }

        let uses = self.graph.uses(&n.id);
        row(
            &mut out,
            "USES",
            &if uses.is_empty() {
                dim("nothing")
            } else {
                self.links(&uses, n)
            },
        );
        let used_by = self.graph.used_by(&n.id);
        row(
            &mut out,
            "USED BY",
            &if used_by.is_empty() {
                dim("nothing in its repo")
            } else {
                self.links(&used_by, n)
            },
        );
        if !self.public {
            row(&mut out, "OUTSIDE", &self.outside(n));
        }
        if !self.public || n.attrs.contains_key("cargo.modules") {
            row(&mut out, "PARTS", &self.modules(n));
        }
        if !self.public
            || ["cargo.version", "cargo.license"]
                .iter()
                .any(|k| attr_str(n, k).is_some())
        {
            row(&mut out, "RELEASE", &self.release(n));
        }
        if !self.public
            && let Some(spend) = self.spend(n)
        {
            row(&mut out, "SPEND", &spend);
        }
        if !self.public
            && let Some(layer) = plated(n)
        {
            let items: String = self
                .checks(n, layer)
                .into_iter()
                .map(|(tone, text)| format!("<li class=\"{tone}\">{}</li>", esc(&text)))
                .collect();
            row(&mut out, "CHECKS", &format!("<ul>{items}</ul>"));
        }
        out.push_str("</dl>\n");
        if plated(n).is_none() && !self.public {
            out.push_str(&format!(
                "<p class=\"hint\">To place it, add to its Cargo.toml: \
<code>[package.metadata.agora]</code> <code>layer = N</code> (0 to 7), \
or to the configuration: <code>{}</code></p>\n",
                esc(&format!(
                    "\"plates\": {{\"{}\": {{\"{}\": N}}}}",
                    n.repo, n.name
                ))
            ));
        }
        out.push_str("</article>\n");
        out
    }
}

/// Every crate's card, in graph order.
pub fn cards(
    graph: &Graph,
    vocab: &Vocab,
    nodes: &[&Node],
    slugs: &BTreeMap<NodeId, String>,
    public: bool,
) -> String {
    let ctx = Ctx {
        graph,
        vocab,
        slugs,
        public,
    };
    let depth = depths(graph);
    nodes
        .iter()
        .map(|n| ctx.card(n, depth.get(&n.id).copied().unwrap_or(0)))
        .collect()
}
