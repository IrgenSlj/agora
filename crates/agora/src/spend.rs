//! Session spend on the map: the reads and edits agents made in each crate's files.
//!
//! Worked out on each run from granted session records, for private views only. The facts
//! made here go into the graph a view draws, never into the log or the catalogue.

use agora_graph::Graph;
use agora_model::{Fact, Value};
use agora_source::sessions::Touch;
use std::collections::{BTreeMap, BTreeSet};

/// Where spend facts come from.
const SOURCE: &str = "sessions";

/// Reads, edits and sessions per crate, as facts on every crate of the graph; a crate no
/// session touched gets zeros. A file belongs to the crate whose folder holds it, the
/// deepest; a file in no crate's folder counts for none.
pub fn facts(graph: &Graph, touches: &[Touch], at: &str) -> Vec<Fact> {
    #[derive(Default)]
    struct Sum<'a> {
        reads: u64,
        edits: u64,
        sessions: BTreeSet<&'a str>,
    }
    let mut sums: BTreeMap<String, Sum<'_>> = BTreeMap::new();
    let mut dirs: BTreeMap<&str, Vec<(String, Vec<&str>)>> = BTreeMap::new();
    for repo in graph.repos() {
        for node in graph.crates_in(&repo.name) {
            let dir = node
                .attrs
                .get("cargo.manifest_dir")
                .and_then(Value::as_str)
                .unwrap_or(".");
            let parts: Vec<&str> = dir
                .split('/')
                .filter(|p| !p.is_empty() && *p != ".")
                .collect();
            dirs.entry(repo.name.as_str())
                .or_default()
                .push((node.id.0.clone(), parts));
            sums.entry(node.id.0.clone()).or_default();
        }
    }
    for t in touches {
        let path: Vec<&str> = t.path.split('/').collect();
        let owner = dirs
            .get(t.repo.as_str())
            .into_iter()
            .flatten()
            .filter(|(_, parts)| path.len() > parts.len() && path.starts_with(parts))
            .max_by_key(|(_, parts)| parts.len());
        let Some((id, _)) = owner else { continue };
        let sum = sums.entry(id.clone()).or_default();
        sum.reads += t.reads;
        sum.edits += t.edits;
        sum.sessions.insert(&t.session);
    }
    sums.into_iter()
        .flat_map(|(id, s)| {
            [
                ("spend.reads", s.reads),
                ("spend.edits", s.edits),
                ("spend.sessions", s.sessions.len() as u64),
            ]
            .map(|(key, n)| {
                Fact::new(
                    &id,
                    key,
                    Value::from(u32::try_from(n).unwrap_or(u32::MAX)),
                    SOURCE,
                    at,
                )
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_model::json;
    use std::path::PathBuf;

    fn graph() -> Graph {
        let f = |s: &str, k: &str, v: Value| Fact::new(s, k, v, "t", "t");
        let facts = vec![
            f("crate:app/app", "cargo.manifest_dir", json!(".")),
            f("crate:app/core", "cargo.manifest_dir", json!("crates/core")),
            f(
                "crate:app/quiet",
                "cargo.manifest_dir",
                json!("crates/quiet"),
            ),
        ];
        Graph::from_facts(&facts, &[("app".into(), PathBuf::from("/w/app"))])
    }

    fn touch(session: &str, repo: &str, path: &str, reads: u64, edits: u64) -> Touch {
        Touch {
            session: session.into(),
            repo: repo.into(),
            path: path.into(),
            reads,
            edits,
        }
    }

    fn get(facts: &[Fact], subject: &str, key: &str) -> u64 {
        facts
            .iter()
            .find(|f| f.subject == subject && f.key == key)
            .and_then(|f| f.value.as_u64())
            .unwrap_or_else(|| panic!("{subject} {key}"))
    }

    #[test]
    fn the_deepest_crate_folder_owns_a_file() {
        let touches = [
            touch("s1", "app", "crates/core/src/lib.rs", 3, 1),
            touch("s2", "app", "crates/core/src/x.rs", 1, 0),
            touch("s1", "app", "src/main.rs", 2, 2),
            touch("s1", "app", "README.md", 1, 0),
            touch("s1", "other", "crates/core/src/lib.rs", 9, 9),
        ];
        let f = facts(&graph(), &touches, "t");
        assert_eq!(get(&f, "crate:app/core", "spend.reads"), 4);
        assert_eq!(get(&f, "crate:app/core", "spend.edits"), 1);
        assert_eq!(get(&f, "crate:app/core", "spend.sessions"), 2);
        assert_eq!(get(&f, "crate:app/app", "spend.reads"), 3);
        assert_eq!(get(&f, "crate:app/app", "spend.sessions"), 1);
        assert_eq!(get(&f, "crate:app/quiet", "spend.reads"), 0);
        assert_eq!(get(&f, "crate:app/quiet", "spend.sessions"), 0);
    }

    #[test]
    fn a_folder_with_a_crate_name_prefix_is_not_the_crate() {
        let touches = [touch("s1", "app", "crates/core-old/lib.rs", 5, 0)];
        let f = facts(&graph(), &touches, "t");
        assert_eq!(get(&f, "crate:app/core", "spend.reads"), 0);
        assert_eq!(get(&f, "crate:app/app", "spend.reads"), 5);
    }
}
