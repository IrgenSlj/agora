//! The stack on a narrow screen: one repository at a time, as a list of its layers. A row of
//! choices switches it, with no script. The wide picture and this list are never shown together.

use crate::stack::{bands, box_label};
use crate::text::{esc, slot_in};
use agora_graph::Graph;
use agora_layout::StackLayout;
use agora_model::{NodeId, Vocab};
use std::collections::BTreeMap;
use std::fmt::Write;

/// The list's styles, and one rule per repository that shows its list while it is chosen.
pub(crate) fn css(repos: usize) -> String {
    let mut out = String::from(
        "\
.one{display:none}
@media screen and (max-width:760px){
#map .scroll,#map .wide{display:none}
.one{position:relative;display:grid;grid-template-columns:1fr 1fr;gap:4px}
.one input{position:absolute;opacity:0;pointer-events:none}
.one label{display:flex;align-items:center;gap:8px;min-height:44px;padding:0 12px;border:1px solid var(--line);border-radius:4px;background:var(--panel);cursor:pointer;overflow-wrap:anywhere}
.one label::before{content:\"\";flex:none;width:10px;height:10px;border-radius:2px;background:var(--series)}
.one label span{margin-left:auto;color:var(--dim);font:12px ui-monospace,monospace}
.one input:checked+label{border-color:var(--accent);background:var(--raised);font-weight:600}
.one input:focus-visible+label{outline:2px solid var(--person);outline-offset:2px}
.one ol{display:none;grid-column:1/-1;margin:8px 0 0;padding:0;list-style:none}
.one li{display:flex;gap:8px;align-items:center;min-height:28px;padding:4px 0;border-top:1px solid var(--line)}
.one li b{flex:none;width:28px;color:var(--accent);font:700 13px ui-monospace,monospace}
.one li b.amber{color:var(--warn)}
.one li div{display:flex;flex-wrap:wrap;gap:4px;color:var(--dim)}
.one a{display:inline-flex;align-items:center;min-height:44px;padding:0 10px;border:1px solid var(--series);border-radius:4px;background:var(--panel);color:var(--text);text-decoration:none;font:13px ui-monospace,monospace;overflow-wrap:anywhere}
",
    );
    for k in 1..=repos {
        let _ = writeln!(
            out,
            ".one input:nth-of-type({k}):checked~ol:nth-of-type({k}){{display:block}}"
        );
    }
    out.push_str("}\n");
    out
}

/// The choices, then each repository's layers from the top down. Every crate links to its card.
pub(crate) fn html(
    graph: &Graph,
    layout: &StackLayout,
    vocab: &Vocab,
    slugs: &BTreeMap<NodeId, String>,
) -> String {
    let bands = bands(layout, vocab);
    let mut out = String::from("<div class=\"one\" role=\"group\" aria-label=\"Repository\">\n");
    let crates = |c: usize| bands.iter().map(|b| b.cells[c].len()).sum::<usize>();
    // The list opens on a repository that has something to show.
    let first = (0..layout.columns.len()).find(|&c| crates(c) > 0);
    for (c, name) in layout.columns.iter().enumerate() {
        let checked = if c == first.unwrap_or(0) {
            " checked"
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "<input type=\"radio\" name=\"one\" id=\"one-{c}\"{checked}>\
<label for=\"one-{c}\" style=\"--series:var(--repo{})\">{}<span>{}</span></label>",
            slot_in(graph, name),
            esc(name),
            crates(c),
        );
    }
    for (c, name) in layout.columns.iter().enumerate() {
        let prefix = layout.prefixes.get(c).and_then(Option::as_ref);
        let _ = writeln!(
            out,
            "<ol aria-label=\"{}, top layer first\" style=\"--series:var(--repo{})\">",
            esc(name),
            slot_in(graph, name)
        );
        for band in bands.iter().filter(|b| !b.plate || !b.cells[c].is_empty()) {
            let tone = if band.plate { " class=\"amber\"" } else { "" };
            let _ = write!(
                out,
                "<li><b{tone} title=\"{}\">{}</b><div>",
                esc(&band.name),
                esc(&band.id)
            );
            let mut none = true;
            for id in &band.cells[c] {
                let (Some(n), Some(slug)) = (graph.node(id), slugs.get(id)) else {
                    continue;
                };
                none = false;
                let glyph = vocab.kind(&n.kind).map_or("", |k| k.glyph.as_str());
                let label = format!("{glyph} {}", box_label(&n.name, prefix));
                let _ = write!(out, "<a href=\"#card-{slug}\">{}</a>", esc(label.trim()));
            }
            out.push_str(if none {
                "none</div></li>\n"
            } else {
                "</div></li>\n"
            });
        }
        out.push_str("</ol>\n");
    }
    out.push_str("</div>\n");
    out
}
