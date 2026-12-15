//! The page renderer: the stack and a card for every crate as one HTML file.
//!
//! The page has inline CSS and inline SVG, no script, and makes no network request.
//! Links and the CSS `:target` rule do the clicking.
#![forbid(unsafe_code)]

mod base64;
mod cards;
mod stack;
mod text;

use agora_graph::Graph;
use agora_graph::catalogue::Catalogue;
use agora_layout::StackLayout;
use agora_model::{Fact, Node, Value, Vocab};
use std::fmt;
use std::path::PathBuf;
use text::{esc, plural};

pub use base64::encode as base64_encode;
pub use text::slugs;

/// Why a font could not be used.
#[derive(Debug, PartialEq, Eq)]
pub enum DrawError {
    /// The font file has an extension this page cannot embed.
    UnsupportedFont(String),
}

impl fmt::Display for DrawError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DrawError::UnsupportedFont(ext) => {
                write!(
                    f,
                    "font type .{ext} is not supported (use woff2, woff, ttf or otf)"
                )
            }
        }
    }
}

impl std::error::Error for DrawError {}

/// A font file to embed for headings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFace {
    bytes: Vec<u8>,
    mime: &'static str,
    format: &'static str,
}

impl FontFace {
    /// A font from its file extension and bytes.
    pub fn new(extension: &str, bytes: Vec<u8>) -> Result<FontFace, DrawError> {
        let (mime, format) = match extension.to_ascii_lowercase().as_str() {
            "woff2" => ("font/woff2", "woff2"),
            "woff" => ("font/woff", "woff"),
            "ttf" => ("font/ttf", "truetype"),
            "otf" => ("font/otf", "opentype"),
            other => return Err(DrawError::UnsupportedFont(other.to_string())),
        };
        Ok(FontFace {
            bytes,
            mime,
            format,
        })
    }
}

const BODY_FONT: &str = "ui-monospace, monospace";

const CSS: &str = "\
:root{color-scheme:dark}
*{box-sizing:border-box}
body{margin:0;padding:24px;background:#030806;color:#1FCC77;font:14px/1.5 ui-monospace, monospace}
a{color:#33FF99}
h1,h2,h3{font-family:var(--head);font-weight:normal;color:#33FF99;margin:0}
h1{font-size:44px;letter-spacing:.08em}
h2{font-size:20px;margin:32px 0 8px}
h3{font-size:18px}
.counts{margin:4px 0 0;color:#2A9960}
.counts b,.badge,b{color:#33FF99;font-weight:normal}
.muted{color:#2A9960}
.dim{color:#0F6B40}
.amber{color:#FFB000}
.alert{color:#FF5A3C}
.small{font-size:10px}
.note{color:#FFB000;margin:8px 0 0}
.legend{color:#2A9960;margin:8px 0 0}
.scroll{overflow-x:auto;border:1px solid #0F6B40;padding:8px}
svg text{font:12px ui-monospace, monospace;fill:#1FCC77}
svg .bright{fill:#33FF99}
svg .muted{fill:#2A9960}
svg .amber{fill:#FFB000}
svg .small{font-size:10px}
svg .rule{stroke:#0F6B40;stroke-width:1}
svg .box{fill:#06140D;stroke:#1FCC77}
svg .box.plate{stroke:#FFB000}
svg a:hover .box{fill:#0B2A1B;stroke:#33FF99}
svg .bad{stroke:#FF5A3C;stroke-width:1.5}
svg .head{fill:#FF5A3C}
.card{border:1px solid #0F6B40;padding:12px 16px;margin:12px 0}
.card:target{border-color:#33FF99;background:#06140D;box-shadow:0 0 0 1px #33FF99}
.back{margin:0 0 8px;font-size:12px}
dl{display:grid;grid-template-columns:max-content 1fr;gap:2px 16px;margin:0}
dt{color:#2A9960}
dd{margin:0;overflow-wrap:anywhere}
ul{margin:0;padding:0;list-style:none}
li.ok{color:#33FF99}
li.alert{color:#FF5A3C}
li.amber{color:#FFB000}
.hint{color:#2A9960;margin:8px 0 0}
code{color:#1FCC77}
";

fn counts_line(graph: &Graph, nodes: &[&Node]) -> String {
    let repos = graph.repos().len();
    let on_layers = nodes
        .iter()
        .filter(|n| n.layer.is_some_and(|l| l <= 7))
        .count();
    let need = nodes.len() - on_layers;
    let violations = graph.layer_violations().len();
    let need_text = if need == 1 {
        "needs a plate"
    } else {
        "need a plate"
    };
    let parts = [
        plural(repos, "repo", "repos"),
        plural(nodes.len(), "crate", "crates"),
        format!("{on_layers} on layers"),
        format!("{need} {need_text}"),
        plural(violations, "layer violation", "layer violations"),
    ];
    parts
        .iter()
        .map(|p| {
            let (n, rest) = p.split_once(' ').unwrap_or((p, ""));
            format!("<b>{}</b> {}", esc(n), esc(rest))
        })
        .collect::<Vec<_>>()
        .join(" &middot; ")
}

fn plate_note(graph: &Graph) -> String {
    let stray = graph.stray_plates();
    let conflicts = graph.plate_conflicts();
    let mut parts = Vec::new();
    if !stray.is_empty() {
        let ids: Vec<&str> = stray.iter().map(|id| id.0.as_str()).collect();
        parts.push(format!(
            "{}: {} {} no crate",
            plural(stray.len(), "stray plate", "stray plates"),
            ids.join(", "),
            if stray.len() == 1 { "names" } else { "name" }
        ));
    }
    if !conflicts.is_empty() {
        let items: Vec<String> = conflicts
            .iter()
            .map(|(id, own, plate)| {
                let name = graph.node(id).map_or(id.0.as_str(), |n| n.name.as_str());
                format!("{name} crate L{own}, config L{plate}")
            })
            .collect();
        parts.push(format!(
            "{}: {}",
            plural(conflicts.len(), "plate conflict", "plate conflicts"),
            items.join("; ")
        ));
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!("<p class=\"note\">PLATES  {}</p>\n", esc(&parts.join(". ")))
    }
}

/// The whole page for a graph. The same input gives the same page.
pub fn render_html(
    graph: &Graph,
    layout: &StackLayout,
    vocab: &Vocab,
    font: Option<&FontFace>,
) -> String {
    page(graph, layout, vocab, font, false)
}

/// The page for the catalogue alone. It is built from the catalogue's fields only, so it holds
/// no path, branch or change count. The same catalogue gives the same page, with no date.
pub fn render_public(cat: &Catalogue, vocab: &Vocab, font: Option<&FontFace>) -> String {
    let graph = public_graph(cat);
    page(&graph, &StackLayout::build(&graph), vocab, font, true)
}

/// A graph made from the catalogue and nothing else. Every repository root is empty.
pub fn public_graph(cat: &Catalogue) -> Graph {
    let at = "0";
    let source = "catalogue";
    let mut facts = Vec::new();
    for repo in &cat.repos {
        for k in &repo.crates {
            let subject = format!("crate:{}/{}", repo.name, k.name);
            let mut put = |key: &str, value: Value| {
                facts.push(Fact::new(&subject, key, value, source, at));
            };
            put("cargo.kind", Value::from(k.kind.as_str()));
            if let Some(layer) = k.layer {
                put("cargo.layer", Value::from(i32::from(layer)));
            }
            let texts = [
                ("cargo.description", &k.description),
                ("cargo.license", &k.licence),
                ("cargo.version", &k.version),
                ("cargo.edition", &k.edition),
            ];
            for (key, text) in texts {
                if let Some(t) = text {
                    put(key, Value::from(t.as_str()));
                }
            }
            let lists = [("cargo.targets", &k.targets), ("cargo.modules", &k.modules)];
            for (key, items) in lists {
                if !items.is_empty() {
                    let items: Vec<Value> = items.iter().map(|i| Value::from(i.as_str())).collect();
                    put(key, Value::Array(items));
                }
            }
            for used in &k.uses {
                let home = cat
                    .repos
                    .iter()
                    .find(|r| r.name == repo.name && r.crates.iter().any(|c| &c.name == used))
                    .or_else(|| {
                        cat.repos
                            .iter()
                            .find(|r| r.crates.iter().any(|c| &c.name == used))
                    });
                if let Some(home) = home {
                    put(
                        "cargo.uses",
                        Value::from(format!("crate:{}/{used}", home.name)),
                    );
                }
            }
        }
    }
    let roots: Vec<(String, PathBuf)> = cat
        .repos
        .iter()
        .map(|r| (r.name.clone(), PathBuf::new()))
        .collect();
    Graph::from_facts(&facts, &roots)
}

fn public_line(nodes: &[&Node], graph: &Graph) -> String {
    format!(
        "<b>public crates:</b> {} in {}",
        nodes.len(),
        plural(graph.repos().len(), "repository", "repositories")
    )
}

fn page(
    graph: &Graph,
    layout: &StackLayout,
    vocab: &Vocab,
    font: Option<&FontFace>,
    public: bool,
) -> String {
    let nodes: Vec<&Node> = graph.nodes().iter().filter(|n| n.kind != "repo").collect();
    let slugs = text::slugs(&nodes);

    let mut css = String::new();
    let head_stack = match font {
        Some(f) => {
            css.push_str(&format!(
                "@font-face{{font-family:\"Agora Heading\";src:url(data:{};base64,{}) format(\"{}\")}}\n",
                f.mime,
                base64::encode(&f.bytes),
                f.format
            ));
            format!("\"Agora Heading\", {BODY_FONT}")
        }
        None => BODY_FONT.to_string(),
    };
    css.push_str(&format!(":root{{--head:{head_stack}}}\n"));
    css.push_str(CSS);

    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    out.push_str("<title>Agora</title>\n<style>\n");
    out.push_str(&css);
    out.push_str("</style>\n</head>\n<body>\n<header>\n<h1>AGORA</h1>\n");
    if public {
        out.push_str(&format!(
            "<p class=\"counts\">{}</p>\n",
            public_line(&nodes, graph)
        ));
    } else {
        out.push_str(&format!(
            "<p class=\"counts\">{}</p>\n",
            counts_line(graph, &nodes)
        ));
        out.push_str(&plate_note(graph));
    }
    out.push_str("</header>\n<main>\n<section id=\"map\">\n<h2>STACK MAP</h2>\n");
    out.push_str("<div class=\"scroll\">\n");
    out.push_str(&stack::svg(graph, layout, vocab, &slugs));
    out.push_str("</div>\n");
    out.push_str(
        "<p class=\"legend\">Parts placed by layer, one column per repository. \
A red arrow is a use that depends upward. Click a crate for its card.</p>\n</section>\n",
    );
    out.push_str("<section id=\"cards\">\n<h2>PART CARDS</h2>\n");
    out.push_str(&cards::cards(graph, vocab, &nodes, &slugs, public));
    out.push_str("</section>\n</main>\n</body>\n</html>\n");
    out
}

#[cfg(test)]
mod tests;
