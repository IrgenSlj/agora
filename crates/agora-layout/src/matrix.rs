//! The dependency matrix: crates in layer order on both axes, a mark where a row uses a column.

use agora_graph::Graph;
use agora_model::NodeId;
use std::collections::BTreeMap;

/// What one use says about the layer rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mark {
    /// The user sits on a higher layer, or the same one: the rule holds.
    Down,
    /// One side has no layer, so the rule cannot be checked.
    Open,
    /// The user sits on a lower layer: the rule breaks.
    Up,
}

/// A square matrix. Row `i` uses column `j` where `marks` holds `(i, j)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Matrix {
    /// The order on both axes: crate or repository ids.
    pub order: Vec<NodeId>,
    /// The layer of each entry in `order`; none for repositories and unlabelled crates.
    pub layers: Vec<Option<u8>>,
    /// The marks by (row, column).
    pub marks: BTreeMap<(usize, usize), Mark>,
}

impl Matrix {
    /// Every crate, or the crates of one repository. Layers rise down the page; within a
    /// layer, a crate comes after the crates it uses there, so a use that keeps the rule
    /// lands below the diagonal. Unlabelled crates come last.
    pub fn crates(graph: &Graph, repo: Option<&str>) -> Matrix {
        let repos: Vec<String> = graph.repos().iter().map(|r| r.name.clone()).collect();
        let mut nodes: Vec<_> = repos
            .iter()
            .filter(|r| repo.is_none_or(|want| want == r.as_str()))
            .flat_map(|r| graph.crates_in(r))
            .collect();
        let bucket = |layer: Option<u8>| layer.map_or(u16::MAX, u16::from);
        let rank: BTreeMap<NodeId, usize> = nodes
            .iter()
            .map(|n| {
                let peers: Vec<NodeId> = nodes
                    .iter()
                    .filter(|m| bucket(m.layer) == bucket(n.layer))
                    .map(|m| m.id.clone())
                    .collect();
                (n.id.clone(), chain(graph, &n.id, &peers, &mut Vec::new()))
            })
            .collect();
        let repo_index = |name: &str| repos.iter().position(|r| r == name);
        nodes.sort_by(|a, b| {
            (bucket(a.layer), rank[&a.id], repo_index(&a.repo), &a.name).cmp(&(
                bucket(b.layer),
                rank[&b.id],
                repo_index(&b.repo),
                &b.name,
            ))
        });
        let order: Vec<NodeId> = nodes.iter().map(|n| n.id.clone()).collect();
        let layers = nodes.iter().map(|n| n.layer).collect();
        let at: BTreeMap<&NodeId, usize> =
            order.iter().enumerate().map(|(i, id)| (id, i)).collect();
        let mut marks = BTreeMap::new();
        for (i, n) in nodes.iter().enumerate() {
            for to in graph.uses(&n.id) {
                if let (Some(&j), Some(m)) = (at.get(to), graph.node(to)) {
                    marks.insert((i, j), mark(n.layer, m.layer));
                }
            }
        }
        Matrix {
            order,
            layers,
            marks,
        }
    }

    /// The repositories with crates, in configuration order. Row `i` uses column `j` when a
    /// crate of one uses a crate of the other; the mark is the worst of those uses.
    pub fn repos(graph: &Graph) -> Matrix {
        let order: Vec<NodeId> = graph
            .repos()
            .iter()
            .filter(|r| !graph.crates_in(&r.name).is_empty())
            .map(|r| r.id.clone())
            .collect();
        let names: Vec<String> = order
            .iter()
            .filter_map(|id| graph.node(id))
            .map(|r| r.name.clone())
            .collect();
        let at = |repo: &str| names.iter().position(|n| n == repo);
        let mut marks: BTreeMap<(usize, usize), Mark> = BTreeMap::new();
        for name in &names {
            for c in graph.crates_in(name) {
                for to in graph.uses(&c.id) {
                    let Some(m) = graph.node(to) else { continue };
                    if let (Some(i), Some(j)) = (at(&c.repo), at(&m.repo))
                        && i != j
                    {
                        let new = mark(c.layer, m.layer);
                        let old = marks.entry((i, j)).or_insert(new);
                        *old = (*old).max(new);
                    }
                }
            }
        }
        Matrix {
            layers: vec![None; order.len()],
            order,
            marks,
        }
    }

    /// How many marks break the rule.
    pub fn upward(&self) -> usize {
        self.marks.values().filter(|m| **m == Mark::Up).count()
    }
}

fn mark(from: Option<u8>, to: Option<u8>) -> Mark {
    match (from, to) {
        (Some(a), Some(b)) if a < b => Mark::Up,
        (Some(_), Some(_)) => Mark::Down,
        _ => Mark::Open,
    }
}

/// The longest chain of uses from `id` through `peers`; a cycle stops the chain.
fn chain(graph: &Graph, id: &NodeId, peers: &[NodeId], path: &mut Vec<NodeId>) -> usize {
    path.push(id.clone());
    let mut best = 0;
    for to in graph.uses(id) {
        if peers.contains(to) && !path.contains(to) {
            best = best.max(1 + chain(graph, to, peers, path));
        }
    }
    path.pop();
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_model::{Fact, json};
    use std::path::PathBuf;

    fn graph() -> Graph {
        let f = |s: &str, k: &str, v| Fact::new(s, k, v, "t", "t");
        let facts = vec![
            f("crate:a/app", "cargo.layer", json!(6)),
            f("crate:a/app", "cargo.uses", json!("crate:a/core")),
            f("crate:a/core", "cargo.layer", json!(1)),
            f("crate:a/core", "cargo.uses", json!("crate:a/base")),
            f("crate:a/base", "cargo.layer", json!(1)),
            f("crate:b/low", "cargo.layer", json!(0)),
            f("crate:b/low", "cargo.uses", json!("crate:a/core")),
            f("crate:b/loose", "cargo.targets", json!(["lib"])),
            f("crate:b/loose", "cargo.uses", json!("crate:b/low")),
        ];
        let repos = [
            ("a".to_string(), PathBuf::from("/a")),
            ("b".to_string(), PathBuf::from("/b")),
            ("none".to_string(), PathBuf::from("/n")),
        ];
        Graph::from_facts(&facts, &repos)
    }

    fn names(m: &Matrix) -> Vec<&str> {
        m.order.iter().map(|id| id.0.as_str()).collect()
    }

    #[test]
    fn layers_rise_and_users_follow_what_they_use() {
        let m = Matrix::crates(&graph(), None);
        assert_eq!(
            names(&m),
            [
                "crate:b/low",
                "crate:a/base",
                "crate:a/core",
                "crate:a/app",
                "crate:b/loose"
            ]
        );
        assert_eq!(m.layers, [Some(0), Some(1), Some(1), Some(6), None]);
    }

    #[test]
    fn an_upward_use_lands_above_the_diagonal() {
        let m = Matrix::crates(&graph(), None);
        assert_eq!(m.marks.get(&(0, 2)), Some(&Mark::Up));
        assert_eq!(m.marks.get(&(2, 1)), Some(&Mark::Down));
        assert_eq!(m.marks.get(&(3, 2)), Some(&Mark::Down));
        assert_eq!(m.marks.get(&(4, 0)), Some(&Mark::Open));
        assert_eq!(m.upward(), 1);
        for (&(i, j), &mark) in &m.marks {
            assert_eq!(j > i, mark == Mark::Up, "({i}, {j}) is {mark:?}");
        }
    }

    #[test]
    fn one_repository_keeps_its_own_uses() {
        let m = Matrix::crates(&graph(), Some("b"));
        assert_eq!(names(&m), ["crate:b/low", "crate:b/loose"]);
        assert_eq!(m.marks.len(), 1);
    }

    #[test]
    fn repositories_take_the_worst_mark() {
        let m = Matrix::repos(&graph());
        assert_eq!(names(&m), ["repo:a", "repo:b"]);
        assert_eq!(m.marks.get(&(1, 0)), Some(&Mark::Up));
        assert_eq!(m.marks.len(), 1);
    }
}
