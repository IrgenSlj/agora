//! Layouts: the stack (parts placed by layer and repository), the cube and the matrix.

#![cfg_attr(not(test), warn(clippy::unwrap_used))]
#![forbid(unsafe_code)]

use agora_graph::Graph;
use agora_model::NodeId;
use std::collections::BTreeMap;

mod cube;
mod cube_view;
mod matrix;
mod treemap;
pub use cube::{
    Block, Cube, CubeLayout, FLOORS, File, Group, MIX, Part, Role, SIDE, Size, floor_gap,
};
pub use cube_view::{
    CALLOUT_GAP, Callout, NAME_PX, NAME_ROOM, Name, Point, Projection, STILL_ZOOM, STRIP_PX, UNIT,
    View, hull, inside, strip_zooms,
};
pub use matrix::{Mark, Matrix};
pub use treemap::{Rect, squarify};

/// One layer across all repositories.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The layer number.
    pub layer: u8,
    /// One cell per repository column, each holding crates sorted by name.
    pub cells: Vec<Vec<NodeId>>,
}

/// Crates of one repository that share a dependency depth.
pub type DepthRow = (usize, Vec<NodeId>);

/// Where every crate sits: by layer when labelled, by dependency depth when not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackLayout {
    /// Repository names, in configuration order.
    pub columns: Vec<String>,
    /// Layers 7 down to 0 that hold at least one crate, top first.
    pub layered: Vec<Row>,
    /// Per column, the unlabelled crates grouped by depth, shallowest first.
    pub unlabelled: Vec<Vec<DepthRow>>,
    /// Per column, the crate name prefix its crates share (such as `june-`), if any.
    pub prefixes: Vec<Option<String>>,
}

/// The most common `<word>-` start among the names, if at least two names share it.
/// On a tie the prefix that sorts first wins.
pub fn shared_prefix<'a>(names: impl Iterator<Item = &'a str>) -> Option<String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for name in names {
        if let Some(i) = name.find('-').filter(|i| *i > 0 && *i + 1 < name.len()) {
            *counts.entry(&name[..=i]).or_insert(0) += 1;
        }
    }
    let mut best: Option<(&str, usize)> = None;
    for (prefix, n) in counts {
        if n >= 2 && best.is_none_or(|b| n > b.1) {
            best = Some((prefix, n));
        }
    }
    best.map(|b| b.0.to_string())
}

/// The plain-English name of a dependency depth: `rests on nothing`, `one step up`, ...
pub fn depth_name(depth: usize) -> String {
    const WORDS: [&str; 10] = [
        "rests on nothing",
        "one step up",
        "two steps up",
        "three steps up",
        "four steps up",
        "five steps up",
        "six steps up",
        "seven steps up",
        "eight steps up",
        "nine steps up",
    ];
    WORDS
        .get(depth)
        .map_or_else(|| format!("{depth} steps up"), |w| (*w).to_string())
}

/// Every crate's dependency depth within its repository: 0 for a crate that
/// uses nothing in its repository, otherwise the longest chain of uses.
pub fn depths(graph: &Graph) -> BTreeMap<NodeId, usize> {
    graph
        .nodes()
        .iter()
        .filter(|n| n.id.is_crate())
        .map(|n| (n.id.clone(), graph.depth(&n.id)))
        .collect()
}

impl StackLayout {
    /// Places every crate of the graph.
    pub fn build(graph: &Graph) -> StackLayout {
        let columns: Vec<String> = graph.repos().iter().map(|r| r.name.clone()).collect();
        let crates: Vec<_> = columns.iter().map(|c| graph.crates_in(c)).collect();
        let layered = (0..=7u8)
            .rev()
            .filter_map(|layer| {
                let cells: Vec<Vec<NodeId>> = crates
                    .iter()
                    .map(|col| {
                        col.iter()
                            .filter(|n| n.layer == Some(layer))
                            .map(|n| n.id.clone())
                            .collect()
                    })
                    .collect();
                cells
                    .iter()
                    .any(|c| !c.is_empty())
                    .then_some(Row { layer, cells })
            })
            .collect();
        let depth = depths(graph);
        let unlabelled = crates
            .iter()
            .map(|col| {
                let mut rows: Vec<DepthRow> = Vec::new();
                for n in col.iter().filter(|n| n.layer.is_none_or(|l| l > 7)) {
                    let d = depth.get(&n.id).copied().unwrap_or(0);
                    match rows.iter_mut().find(|r| r.0 == d) {
                        Some(r) => r.1.push(n.id.clone()),
                        None => rows.push((d, vec![n.id.clone()])),
                    }
                }
                rows.sort_by_key(|r| r.0);
                rows
            })
            .collect();
        let prefixes = crates
            .iter()
            .map(|col| shared_prefix(col.iter().map(|n| n.name.as_str())))
            .collect();
        StackLayout {
            columns,
            layered,
            unlabelled,
            prefixes,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_model::Fact;
    use agora_model::json;
    use std::path::PathBuf;

    fn graph() -> Graph {
        let f = |s: &str, k: &str, v| Fact::new(s, k, v, "t", "t");
        let facts = vec![
            f("crate:a/zed", "cargo.layer", json!(3)),
            f("crate:a/amy", "cargo.layer", json!(3)),
            f("crate:a/low", "cargo.layer", json!(0)),
            f("crate:a/plain", "cargo.targets", json!(["lib"])),
            f("crate:a/user", "cargo.uses", json!("crate:a/plain")),
        ];
        let repos = [
            ("a".to_string(), PathBuf::from("/a")),
            ("empty".to_string(), PathBuf::from("/e")),
        ];
        Graph::from_facts(&facts, &repos)
    }

    #[test]
    fn layers_are_top_first_and_sorted() {
        let l = StackLayout::build(&graph());
        assert_eq!(l.columns, ["a", "empty"]);
        let layers: Vec<u8> = l.layered.iter().map(|r| r.layer).collect();
        assert_eq!(layers, [3, 0]);
        let names: Vec<&str> = l.layered[0].cells[0].iter().map(|i| i.0.as_str()).collect();
        assert_eq!(names, ["crate:a/amy", "crate:a/zed"]);
        assert!(l.layered[0].cells[1].is_empty());
    }

    #[test]
    fn unlabelled_group_by_depth() {
        let l = StackLayout::build(&graph());
        assert_eq!(l.unlabelled.len(), 2);
        assert_eq!(l.unlabelled[0].len(), 2);
        assert_eq!(l.unlabelled[0][0].0, 0);
        assert_eq!(l.unlabelled[0][1].0, 1);
        assert!(l.unlabelled[1].is_empty());
    }

    #[test]
    fn shared_prefix_needs_two_crates() {
        let p = |v: &[&str]| shared_prefix(v.iter().copied());
        assert_eq!(p(&["june-a", "june-b", "xtask"]), Some("june-".into()));
        assert_eq!(p(&["june-a", "xtask"]), None);
        assert_eq!(p(&["a-x", "a-y", "b-x", "b-y"]), Some("a-".into()));
        assert_eq!(p(&["a-x", "a-y", "b-x", "b-y", "b-z"]), Some("b-".into()));
        assert_eq!(p(&["solo", "alone"]), None);
    }

    #[test]
    fn depth_names() {
        assert_eq!(depth_name(0), "rests on nothing");
        assert_eq!(depth_name(2), "two steps up");
        assert_eq!(depth_name(9), "nine steps up");
        assert_eq!(depth_name(12), "12 steps up");
    }
}
