//! Format cards: a shape that crosses a boundary, with the crates that write and read it.

use super::*;
use crate::part::{LABEL_W, VALUE_COL, flow, glyph_of, row, words};
use agora_graph::formats::declared;
use agora_model::agora_json::Object;
use agora_model::{EdgeKind, Value};

/// A format's handle, `ID@V`: its node id without the `format:` prefix.
pub(crate) fn handle(n: &Node) -> &str {
    n.id.0.strip_prefix("format:").unwrap_or(&n.id.0)
}

/// `REPO/CRATE` for a crate id.
fn crate_name(id: &NodeId) -> &str {
    id.0.strip_prefix("crate:").unwrap_or(&id.0)
}

/// The declared crates of one end: found ones with their glyph, a missing one in amber,
/// one outside the scan dimmed.
fn ends(graph: &Graph, n: &Node, role: EdgeKind, vocab: &Vocab, style: &Style) -> Vec<Line> {
    let w = style.width.saturating_sub(VALUE_COL).max(12);
    let list = declared(n, role);
    if list.is_empty() {
        return vec![vec![cell("none declared", Tone::Amber)]];
    }
    let gap = |id: &NodeId| {
        graph
            .format_gaps()
            .iter()
            .any(|g| g.format == n.id && &g.krate == id && g.role == role)
    };
    let atoms = list
        .iter()
        .map(|id| match graph.node(id) {
            None if id.0 == agora_graph::formats::OUTSIDE => {
                vec![cell("outside the map", Tone::Normal)]
            }
            Some(c) => vec![
                cell(
                    &format!("{} ", glyph_of(vocab, style, &c.kind)),
                    Tone::Normal,
                ),
                cell(crate_name(id), Tone::Bright),
            ],
            None if gap(id) => vec![cell(&format!("{} not found", crate_name(id)), Tone::Amber)],
            None => vec![cell(&format!("{} not scanned", crate_name(id)), Tone::Dim)],
        })
        .collect();
    flow(atoms, "  ", w)
}

/// One format's card: its name and version, then kind, handle, writers and readers.
pub(crate) fn card(graph: &Graph, n: &Node, vocab: &Vocab, style: &Style) -> String {
    let w = style.width.saturating_sub(VALUE_COL).max(12);
    let mut out = String::new();
    let version = attr_u64(n, "format.v").map_or(String::new(), |v| format!("v{v}"));
    let mut head: Vec<Line> = split_name(&n.name, style.width.max(1))
        .into_iter()
        .map(|piece| vec![cell(&piece, Tone::Bright)])
        .collect();
    let last = head.last_mut().expect("a name has one piece");
    if line_len(last) + 2 + len(&version) <= style.width {
        last.push(cell("  ", Tone::Normal));
        last.push(cell(&version, Tone::Bright));
    } else {
        head.push(vec![cell(&version, Tone::Bright)]);
    }
    for line in &head {
        out.push_str(&paint_line(style, line, 0));
        out.push('\n');
    }
    let kind = match vocab.kind("format") {
        Some(k) => {
            let mut atoms: Vec<Line> = vec![
                vec![cell(&glyph_of(vocab, style, "format"), Tone::Normal)],
                vec![cell(&k.label, Tone::Bright), cell(",", Tone::Muted)],
            ];
            atoms.extend(words(&k.meaning, Tone::Muted));
            flow(atoms, " ", w)
        }
        None => vec![vec![cell("format", Tone::Bright)]],
    };
    row(&mut out, style, "KIND", &kind);
    row(
        &mut out,
        style,
        "ID",
        &[vec![cell(handle(n), Tone::Normal)]],
    );
    row(
        &mut out,
        style,
        "WRITERS",
        &ends(graph, n, EdgeKind::Writes, vocab, style),
    );
    row(
        &mut out,
        style,
        "READERS",
        &ends(graph, n, EdgeKind::Reads, vocab, style),
    );
    debug_assert!(LABEL_W >= len("READERS"));
    out
}

/// The handles of the formats a crate writes or reads, as card atoms.
pub(crate) fn of_crate(
    graph: &Graph,
    krate: &NodeId,
    role: EdgeKind,
    vocab: &Vocab,
    style: &Style,
) -> Vec<Line> {
    graph
        .crate_formats(krate, role)
        .into_iter()
        .filter_map(|id| graph.node(id))
        .map(|f| {
            vec![
                cell(
                    &format!("{} ", glyph_of(vocab, style, "format")),
                    Tone::Normal,
                ),
                cell(handle(f), Tone::Bright),
            ]
        })
        .collect()
}

/// The handles of the formats a crate writes or reads, for JSON.
pub(crate) fn handles(graph: &Graph, krate: &NodeId, role: EdgeKind) -> Vec<String> {
    graph
        .crate_formats(krate, role)
        .into_iter()
        .filter_map(|id| graph.node(id))
        .map(|f| handle(f).to_string())
        .collect()
}

/// A format as `show --json` and the catalogue write it: the configuration's own shape.
pub(crate) fn json(n: &Node) -> Value {
    let names = |role| -> Vec<String> {
        declared(n, role)
            .iter()
            .map(|id| crate_name(id).to_string())
            .collect()
    };
    let id = attr_str(n, "format.id").unwrap_or_default();
    Value::Object(
        Object::new()
            .with("id", id)
            .with("name", &n.name)
            .with("v", attr_u64(n, "format.v"))
            .with("writers", names(EdgeKind::Writes))
            .with("readers", names(EdgeKind::Reads)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::part::{render_parts, render_parts_json};
    use crate::tests::{golden, style};
    use agora_model::Fact;
    use std::path::PathBuf;

    /// `log@2` is written by alpha/core, read by alpha/app, a missing crate and a crate
    /// outside the scan; `note@1` names no crate at all.
    fn graph() -> Graph {
        let f = |s: &str, k: &str, v: &str| Fact::new(s, k, Value::from(v), "t", "t");
        let facts = vec![
            f("crate:alpha/core", "cargo.description", "The core"),
            f("crate:alpha/app", "cargo.uses", "crate:alpha/core"),
            f("format:log@2", "format.name", "Scan log"),
            Fact::new("format:log@2", "format.v", Value::from(2u32), "t", "t"),
            f("format:log@2", "format.writer", "crate:alpha/core"),
            f("format:log@2", "format.reader", "crate:alpha/app"),
            f("format:log@2", "format.reader", "crate:alpha/gone"),
            f("format:log@2", "format.reader", "crate:beta/viewer"),
            f("format:note@1", "format.name", "Note"),
            f("format:conf@1", "format.name", "Configuration"),
            f("format:conf@1", "format.writer", "outside"),
            f("format:conf@1", "format.reader", "crate:alpha/app"),
        ];
        Graph::from_facts(&facts, &[("alpha".to_string(), PathBuf::from("/r/alpha"))])
    }

    fn ids(g: &Graph, names: &[&str]) -> Vec<NodeId> {
        names
            .iter()
            .flat_map(|n| crate::find_parts(g, n))
            .map(|n| n.id.clone())
            .collect()
    }

    #[test]
    fn a_format_is_found_by_id_handle_or_node_id() {
        let g = graph();
        for name in ["log", "log@2", "format:log@2"] {
            assert_eq!(ids(&g, &[name]), [NodeId("format:log@2".into())], "{name}");
        }
        assert!(ids(&g, &["log@1"]).is_empty());
        assert_eq!(crate::near_names(&g, "lo"), ["log@2"]);
    }

    #[test]
    fn format_cards_golden() {
        let g = graph();
        let out = render_parts(
            &g,
            &ids(&g, &["log", "core", "note", "conf"]),
            &Vocab::builtin(),
            &style(),
        );
        golden("part_format.txt", &out);
    }

    #[test]
    fn show_json_lists_formats_and_what_each_crate_writes_and_reads() {
        let g = graph();
        let doc = agora_model::agora_json::parse(&render_parts_json(&g, &ids(&g, &["app", "log"])))
            .expect("json");
        let text = agora_model::agora_json::to_string(&doc);
        assert!(
            text.contains(r#""writes":[],"reads":["conf@1","log@2"]"#),
            "{text}"
        );
        assert!(
            text.contains(
                r#""formats":[{"id":"log","name":"Scan log","v":2,"writers":["alpha/core"],"readers":["alpha/app","alpha/gone","beta/viewer"]}]"#
            ),
            "{text}"
        );
    }
}
