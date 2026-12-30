//! Formats on the stack as risers: one thin line per format that runs down through the
//! floors beside its crates, like a service shaft. A tap runs along the gap above each end's
//! box; a dot marks a crate that writes the format, a ring one that reads it.

use crate::text::esc;
use agora_graph::Graph;
use agora_graph::formats::declared;
use agora_model::{EdgeKind, NodeId};
use std::collections::BTreeMap;

/// The space between two boxes.
pub(crate) const GAP: usize = 6;

/// Where a crate's box sits.
#[derive(Clone, Copy)]
pub(crate) struct Spot {
    pub(crate) x: usize,
    pub(crate) y: usize,
    pub(crate) w: usize,
}

/// The width of one riser's lane in a column's gutter.
pub(crate) const LANE: usize = 10;

/// How far apart two marks on one box sit, and the first one's distance from the box's end.
const MARK: usize = 8;

/// One format's riser before it is placed.
pub(crate) struct Riser {
    /// `ID@V`, the label at the top.
    handle: String,
    /// The hover text: name, handle, writers and readers.
    title: String,
    /// The column whose gutter holds it: its first writer's on the stack, else first reader's.
    pub(crate) column: usize,
    /// Its place in that gutter, counted from the column's edge.
    pub(crate) lane: usize,
    /// Each end on the stack: whether it writes, whether it reads.
    ends: Vec<(NodeId, bool, bool)>,
}

/// The risers for every format with an end on the stack, in id order, each given a lane.
pub(crate) fn plan(graph: &Graph, column_of: &BTreeMap<NodeId, usize>) -> Vec<Riser> {
    let mut lanes: BTreeMap<usize, usize> = BTreeMap::new();
    let mut out = Vec::new();
    for format in graph.formats() {
        let writers = graph.format_crates(&format.id, EdgeKind::Writes);
        let readers = graph.format_crates(&format.id, EdgeKind::Reads);
        let Some(&column) = writers
            .iter()
            .chain(&readers)
            .find_map(|c| column_of.get(*c))
        else {
            continue;
        };
        let mut ends: BTreeMap<NodeId, (bool, bool)> = BTreeMap::new();
        for c in writers.iter().filter(|c| column_of.contains_key(**c)) {
            ends.entry((*c).clone()).or_default().0 = true;
        }
        for c in readers.iter().filter(|c| column_of.contains_key(**c)) {
            ends.entry((*c).clone()).or_default().1 = true;
        }
        let handle = format.id.0.strip_prefix("format:").unwrap_or(&format.id.0);
        let names = |role| {
            let v: Vec<String> = declared(format, role)
                .iter()
                .map(|c| c.0.strip_prefix("crate:").unwrap_or(&c.0).to_string())
                .collect();
            if v.is_empty() {
                "none".into()
            } else {
                v.join(", ")
            }
        };
        let lane = lanes.entry(column).or_default();
        out.push(Riser {
            handle: handle.to_string(),
            title: format!(
                "{} ({handle}) · writers {} · readers {}",
                format.name,
                names(EdgeKind::Writes),
                names(EdgeKind::Reads)
            ),
            column,
            lane: *lane,
            ends: ends.into_iter().map(|(c, (w, r))| (c, w, r)).collect(),
        });
        *lane += 1;
    }
    out
}

/// How many lanes each of `columns` columns needs.
pub(crate) fn lanes(risers: &[Riser], columns: usize) -> Vec<usize> {
    let mut out = vec![0; columns];
    for r in risers {
        out[r.column] = out[r.column].max(r.lane + 1);
    }
    out
}

/// The height the labels need above the stack: the longest turned on its side in 10 pixel
/// monospace, or nothing when there are no risers.
pub(crate) fn label_room(risers: &[Riser]) -> usize {
    risers
        .iter()
        .map(|r| r.handle.chars().count() * 31 / 5 + 10)
        .max()
        .unwrap_or(0)
}

/// The SVG for every riser. `gutters[c]` is the x where column `c`'s gutter starts; `top` is
/// the stack's first floor, where each riser starts under its label.
pub(crate) fn svg(
    risers: &[Riser],
    spots: &BTreeMap<NodeId, Spot>,
    gutters: &[usize],
    top: usize,
) -> String {
    let mut out = String::new();
    for r in risers {
        let x = gutters[r.column] + r.lane * LANE + LANE / 2;
        let mut taps = String::new();
        let mut bottom = top;
        for (id, writes, reads) in &r.ends {
            let Some(s) = spots.get(id) else {
                continue;
            };
            // The tap runs in the gap above the box, where no box stands in any column, and
            // its mark sits on the box's top edge, so it reads as that box's and no other's.
            // Each lane marks a little further in, so risers that tap one box stay apart.
            let y = s.y - GAP / 2;
            let inset = (MARK + r.lane * MARK).min(s.w / 2);
            let end = if s.x + s.w <= x {
                s.x + s.w - inset
            } else {
                s.x + inset
            };
            bottom = bottom.max(y);
            taps.push_str(&format!(
                "<line x1=\"{x}\" y1=\"{y}\" x2=\"{end}\" y2=\"{y}\"/>"
            ));
            let edge = s.y;
            if *reads {
                taps.push_str(&format!(
                    "<circle cx=\"{end}\" cy=\"{edge}\" r=\"4\" class=\"reads\"/>"
                ));
            }
            if *writes {
                taps.push_str(&format!(
                    "<circle cx=\"{end}\" cy=\"{edge}\" r=\"3\" class=\"writes\"/>"
                ));
            }
        }
        let label = top - 4;
        out.push_str(&format!(
            "<g class=\"riser\"><title>{}</title>\
<line x1=\"{x}\" y1=\"{top}\" x2=\"{x}\" y2=\"{bottom}\" class=\"hit\"/>\
<line x1=\"{x}\" y1=\"{top}\" x2=\"{x}\" y2=\"{bottom}\"/>{taps}\
<text x=\"{}\" y=\"{label}\" transform=\"rotate(-90 {} {label})\" class=\"small\">{}</text></g>\n",
            esc(&r.title),
            x + 3,
            x + 3,
            esc(&r.handle)
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_model::{Fact, Value, json};
    use std::path::PathBuf;

    /// Two repositories side by side; `wire` crosses them, `log` is written and read by one
    /// crate, `conf` comes from outside, and `lost` names only a crate the map lacks.
    fn graph() -> Graph {
        let f = |s: &str, k: &str, v: Value| Fact::new(s, k, v, "t", "t");
        let mut facts = vec![
            f("crate:a/core", "cargo.layer", json!(1)),
            f("crate:a/app", "cargo.layer", json!(6)),
            f("crate:a/app", "cargo.uses", json!("crate:a/core")),
            f("crate:b/view", "cargo.layer", json!(5)),
        ];
        for (id, name, writers, readers) in [
            (
                "wire@1",
                "Wire",
                &["crate:a/core"][..],
                &["crate:b/view"][..],
            ),
            ("log@1", "Log", &["crate:a/app"], &["crate:a/app"]),
            ("conf@1", "Configuration", &["outside"], &["crate:a/app"]),
            ("lost@1", "Lost", &["crate:c/gone"], &[]),
        ] {
            let s = format!("format:{id}");
            facts.push(f(&s, "format.name", json!(name)));
            facts.push(f(&s, "format.v", json!(1)));
            facts.extend(writers.iter().map(|w| f(&s, "format.writer", json!(*w))));
            facts.extend(readers.iter().map(|r| f(&s, "format.reader", json!(*r))));
        }
        let repos = ["a", "b"].map(|r| (r.to_string(), PathBuf::from(format!("/r/{r}"))));
        Graph::from_facts(&facts, &repos)
    }

    fn id(s: &str) -> NodeId {
        NodeId(s.to_string())
    }

    #[test]
    fn a_riser_sits_beside_its_first_writer_and_marks_each_end() {
        let g = graph();
        let column_of: BTreeMap<NodeId, usize> = [("a/app", 0), ("a/core", 0), ("b/view", 1)]
            .into_iter()
            .map(|(c, n)| (id(&format!("crate:{c}")), n))
            .collect();
        let risers = plan(&g, &column_of);
        let got: Vec<(&str, usize, usize, usize)> = risers
            .iter()
            .map(|r| (r.handle.as_str(), r.column, r.lane, r.ends.len()))
            .collect();
        assert_eq!(
            got,
            [("conf@1", 0, 0, 1), ("log@1", 0, 1, 1), ("wire@1", 0, 2, 2)]
        );
        assert_eq!(lanes(&risers, 2), [3, 0]);
        assert_eq!(risers[1].ends, [(id("crate:a/app"), true, true)]);
        assert_eq!(
            risers[0].title,
            "Configuration (conf@1) · writers outside · readers a/app"
        );
        assert_eq!(label_room(&risers), 6 * 31 / 5 + 10);
        assert_eq!(label_room(&[]), 0);
    }

    #[test]
    fn taps_run_in_the_gap_above_each_box_to_its_near_side() {
        let g = graph();
        let column_of: BTreeMap<NodeId, usize> = [("a/core", 0), ("b/view", 1)]
            .into_iter()
            .map(|(c, n)| (id(&format!("crate:{c}")), n))
            .collect();
        let risers = plan(&g, &column_of);
        let spots: BTreeMap<NodeId, Spot> = [
            (
                "a/core",
                Spot {
                    x: 160,
                    y: 300,
                    w: 100,
                },
            ),
            (
                "b/view",
                Spot {
                    x: 300,
                    y: 200,
                    w: 100,
                },
            ),
        ]
        .into_iter()
        .map(|(c, s)| (id(&format!("crate:{c}")), s))
        .collect();
        let out = svg(&risers, &spots, &[270, 420], 60);
        assert_eq!(out.matches("<g class=\"riser\">").count(), 1, "{out}");
        // The riser at 275 runs from the top to the lower tap. Each tap runs in the gap above its
        // box and ends in a mark on the box's top edge; a/core is left of the riser, b/view right.
        for want in [
            "<line x1=\"275\" y1=\"60\" x2=\"275\" y2=\"297\"/>",
            "<line x1=\"275\" y1=\"297\" x2=\"252\" y2=\"297\"/>\
<circle cx=\"252\" cy=\"300\" r=\"3\" class=\"writes\"/>",
            "<line x1=\"275\" y1=\"197\" x2=\"308\" y2=\"197\"/>\
<circle cx=\"308\" cy=\"200\" r=\"4\" class=\"reads\"/>",
            "transform=\"rotate(-90 278 56)\" class=\"small\">wire@1</text>",
        ] {
            assert!(out.contains(want), "{want}\n{out}");
        }
    }

    #[test]
    fn risers_that_tap_one_box_mark_it_at_different_places() {
        let g = graph();
        let column_of: BTreeMap<NodeId, usize> = [(id("crate:a/app"), 0)].into_iter().collect();
        let risers = plan(&g, &column_of);
        let spots: BTreeMap<NodeId, Spot> = [(
            id("crate:a/app"),
            Spot {
                x: 160,
                y: 100,
                w: 100,
            },
        )]
        .into_iter()
        .collect();
        let out = svg(&risers, &spots, &[270], 60);
        // conf@1 in lane 0 marks the box nearest the gutter, log@1 in lane 1 eight pixels in.
        for want in [
            "<circle cx=\"252\" cy=\"100\" r=\"4\" class=\"reads\"/>",
            "<circle cx=\"244\" cy=\"100\" r=\"4\" class=\"reads\"/>\
<circle cx=\"244\" cy=\"100\" r=\"3\" class=\"writes\"/>",
        ] {
            assert!(out.contains(want), "{want}\n{out}");
        }
    }
}
