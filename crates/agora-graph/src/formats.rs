//! Formats on the map: shapes that cross a boundary, each with the crates that write and
//! read it. A format is a node of its own, `format:ID@V`, in no one repository.

use crate::{Graph, new_node};
use agora_model::{Edge, EdgeKind, Fact, Node, NodeId, Value};
use std::collections::{BTreeMap, BTreeSet};

/// The end that is no crate on the map: a person, an agent or another program. It counts as
/// a writer or reader, draws no edge and never keeps a format from public output.
pub const OUTSIDE: &str = "outside";

/// A declared crate the map does not hold, though its repository was scanned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormatGap {
    /// The format that names it.
    pub format: NodeId,
    /// The crate as declared.
    pub krate: NodeId,
    /// `writes` or `reads`.
    pub role: EdgeKind,
}

impl Graph {
    /// Adds a node for each format with a crate in a scanned repository, or with none
    /// declared, and an edge from each mapped writer and reader. Crates come first.
    pub(crate) fn add_formats(&mut self, by_subject: &BTreeMap<&str, Vec<&Fact>>) {
        let scanned: BTreeSet<String> = self.repos().iter().map(|r| r.name.clone()).collect();
        for (subject, facts) in by_subject.range("format:"..) {
            let Some(handle) = subject.strip_prefix("format:") else {
                break;
            };
            let id = NodeId((*subject).to_string());
            let (mut writers, mut readers) = (Vec::new(), Vec::new());
            let mut node = new_node(id.clone(), "format", "", "");
            node.attrs.insert(
                "format.id".to_string(),
                Value::from(handle.rsplit_once('@').map_or(handle, |(h, _)| h)),
            );
            for f in facts {
                match (f.key.as_str(), &f.value) {
                    ("format.writer", Value::String(c)) => writers.push(NodeId(c.clone())),
                    ("format.reader", Value::String(c)) => readers.push(NodeId(c.clone())),
                    ("format.name", Value::String(n)) => node.name = n.clone(),
                    _ => {
                        node.attrs.insert(f.key.clone(), f.value.clone());
                    }
                }
            }
            let in_scan = |c: &NodeId| c.repository().is_some_and(|r| scanned.contains(r));
            let mut crates = writers.iter().chain(&readers).filter(|c| c.is_crate());
            if crates.clone().next().is_some() && !crates.any(in_scan) {
                continue;
            }
            for (list, key) in [
                (&mut writers, "format.writers"),
                (&mut readers, "format.readers"),
            ] {
                list.sort();
                list.dedup();
                let ids: Vec<Value> = list.iter().map(|c| Value::from(c.0.as_str())).collect();
                node.attrs.insert(key.to_string(), Value::Array(ids));
            }
            if node.name.is_empty() {
                node.name = handle.to_string();
            }
            for (list, role) in [(&writers, EdgeKind::Writes), (&readers, EdgeKind::Reads)] {
                for c in list.iter().filter(|c| in_scan(c)) {
                    if self.index.contains_key(c) {
                        self.edges.push(Edge {
                            from: c.clone(),
                            to: id.clone(),
                            kind: role,
                        });
                    } else {
                        self.format_gaps.push(FormatGap {
                            format: id.clone(),
                            krate: c.clone(),
                            role,
                        });
                    }
                }
            }
            self.add(node);
        }
    }

    /// Every format on the map, in id order.
    pub fn formats(&self) -> Vec<&Node> {
        self.nodes.iter().filter(|n| n.id.is_format()).collect()
    }

    /// Declared writers and readers that the scanned repositories do not hold.
    pub fn format_gaps(&self) -> &[FormatGap] {
        &self.format_gaps
    }

    /// The ends of `role` edges into a format: its writers or its readers, in id order.
    pub fn format_crates(&self, format: &NodeId, role: EdgeKind) -> Vec<&NodeId> {
        let mut v: Vec<&NodeId> = self
            .edges
            .iter()
            .filter(|e| e.kind == role && e.to == *format)
            .map(|e| &e.from)
            .collect();
        v.sort();
        v
    }

    /// The formats a crate writes or reads, by `role`, in id order.
    pub fn crate_formats(&self, krate: &NodeId, role: EdgeKind) -> Vec<&NodeId> {
        let mut v: Vec<&NodeId> = self
            .edges
            .iter()
            .filter(|e| e.kind == role && e.from == *krate)
            .map(|e| &e.to)
            .collect();
        v.sort();
        v
    }
}

/// The crates a format declares in a role, mapped or not, from its node.
pub fn declared(format: &Node, role: EdgeKind) -> Vec<NodeId> {
    let key = match role {
        EdgeKind::Writes => "format.writers",
        _ => "format.readers",
    };
    format
        .attrs
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|s| NodeId(s.to_string()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_model::json;
    use std::path::PathBuf;

    fn f(subject: &str, key: &str, value: Value) -> Fact {
        Fact::new(subject, key, value, "test", "t")
    }

    fn krate(repo: &str, name: &str) -> Fact {
        f(
            &format!("crate:{repo}/{name}"),
            "cargo.targets",
            json!(["lib"]),
        )
    }

    fn format(id: &str, name: &str, writers: &[&str], readers: &[&str]) -> Vec<Fact> {
        let s = format!("format:{id}");
        let mut v = vec![
            f(&s, "format.name", json!(name)),
            f(&s, "format.v", json!(1)),
        ];
        v.extend(writers.iter().map(|w| f(&s, "format.writer", json!(*w))));
        v.extend(readers.iter().map(|r| f(&s, "format.reader", json!(*r))));
        v
    }

    fn graph(facts: &[Fact], repos: &[&str]) -> Graph {
        let roots: Vec<(String, PathBuf)> = repos
            .iter()
            .map(|r| (r.to_string(), PathBuf::from(format!("/r/{r}"))))
            .collect();
        Graph::from_facts(facts, &roots)
    }

    fn id(s: &str) -> NodeId {
        NodeId(s.to_string())
    }

    #[test]
    fn the_outside_end_counts_but_draws_no_edge_and_no_gap() {
        let mut facts = vec![krate("one", "cli")];
        facts.extend(format("conf@1", "Conf", &[OUTSIDE], &["crate:one/cli"]));
        facts.extend(format("hand@1", "Hand", &[OUTSIDE], &["crate:two/far"]));
        let g = graph(&facts, &["one"]);
        let conf = g.node(&id("format:conf@1")).expect("conf is on the map");
        assert_eq!(declared(conf, EdgeKind::Writes), [id(OUTSIDE)]);
        assert!(g.format_crates(&conf.id, EdgeKind::Writes).is_empty());
        assert!(g.format_gaps().is_empty());
        assert!(
            g.node(&id("format:hand@1")).is_none(),
            "its only crate is outside the scan"
        );
    }

    #[test]
    fn a_format_joins_its_writer_and_readers_across_repositories() {
        let mut facts = vec![
            krate("one", "log"),
            krate("two", "app"),
            krate("one", "cli"),
        ];
        facts.extend(format(
            "log@1",
            "Scan log",
            &["crate:one/log"],
            &["crate:two/app", "crate:one/cli"],
        ));
        let g = graph(&facts, &["one", "two"]);
        let log = id("format:log@1");
        let node = g.node(&log).expect("format node");
        assert_eq!(
            (node.kind.as_str(), node.name.as_str()),
            ("format", "Scan log")
        );
        assert_eq!(node.repo, "");
        assert_eq!(node.attrs["format.id"], json!("log"));
        assert_eq!(
            g.format_crates(&log, EdgeKind::Writes),
            [&id("crate:one/log")]
        );
        assert_eq!(
            g.format_crates(&log, EdgeKind::Reads),
            [&id("crate:one/cli"), &id("crate:two/app")]
        );
        assert_eq!(
            g.crate_formats(&id("crate:two/app"), EdgeKind::Reads),
            [&log]
        );
        assert!(g.format_gaps().is_empty());
        // A format is not a crate: no repository lists it, and it changes no depth.
        assert!(g.crates_in("one").iter().all(|n| n.id.is_crate()));
        assert!(g.uses(&id("crate:two/app")).is_empty());
    }

    #[test]
    fn two_versions_live_side_by_side() {
        let mut facts = vec![krate("one", "a"), krate("one", "b")];
        facts.extend(format("wire@1", "Wire", &["crate:one/a"], &["crate:one/b"]));
        facts.extend(format("wire@2", "Wire", &["crate:one/b"], &["crate:one/a"]));
        let g = graph(&facts, &["one"]);
        let ids: Vec<&str> = g.formats().iter().map(|n| n.id.0.as_str()).collect();
        assert_eq!(ids, ["format:wire@1", "format:wire@2"]);
        assert_eq!(
            g.crate_formats(&id("crate:one/a"), EdgeKind::Writes),
            [&id("format:wire@1")]
        );
    }

    #[test]
    fn an_unknown_crate_in_a_scanned_repository_is_a_gap() {
        let mut facts = vec![krate("one", "a")];
        facts.extend(format("x@1", "X", &["crate:one/ghost"], &["crate:one/a"]));
        let g = graph(&facts, &["one"]);
        assert_eq!(
            g.format_gaps(),
            [FormatGap {
                format: id("format:x@1"),
                krate: id("crate:one/ghost"),
                role: EdgeKind::Writes,
            }]
        );
        assert!(
            g.format_crates(&id("format:x@1"), EdgeKind::Writes)
                .is_empty()
        );
        let node = g.node(&id("format:x@1")).expect("still on the map");
        assert_eq!(declared(node, EdgeKind::Writes), [id("crate:one/ghost")]);
    }

    #[test]
    fn a_crate_outside_the_scan_is_neither_an_edge_nor_a_gap() {
        let mut facts = vec![krate("one", "a")];
        facts.extend(format("x@1", "X", &["crate:one/a"], &["crate:far/b"]));
        facts.extend(format("y@1", "Y", &["crate:far/b"], &[]));
        let g = graph(&facts, &["one"]);
        assert!(g.format_gaps().is_empty());
        assert!(
            g.format_crates(&id("format:x@1"), EdgeKind::Reads)
                .is_empty()
        );
        assert!(
            g.node(&id("format:y@1")).is_none(),
            "no end of it was scanned"
        );
    }

    #[test]
    fn a_format_that_declares_no_crate_stays_on_the_map() {
        let facts = format("lone@1", "Lone", &[], &[]);
        let g = graph(&facts, &["one"]);
        assert_eq!(g.formats().len(), 1);
    }
}
