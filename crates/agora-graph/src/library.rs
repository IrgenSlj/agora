//! The code library: public items of every crate, searched by name.

use crate::Graph;
use agora_model::Value;

/// One public item that matched a search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    /// The repository.
    pub repo: String,
    /// The crate.
    pub krate: String,
    /// `fn`, `method`, `struct`, `enum`, `union`, `trait`, `type`, `const`, `static` or `mod`.
    pub kind: String,
    /// The item's name.
    pub name: String,
    /// The file, relative to the crate's folder.
    pub path: String,
    /// The line of the name, counted from 1.
    pub line: u32,
}

/// Every item whose name contains every word, ignoring case.
/// Sorted by repository, crate, path and line.
pub fn find(graph: &Graph, words: &[String]) -> Vec<Hit> {
    let words: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
    let mut hits = Vec::new();
    for repo in graph.repos() {
        for node in graph.crates_in(&repo.name) {
            let list = node
                .attrs
                .get("rust.items")
                .and_then(Value::as_array)
                .into_iter()
                .flatten();
            for item in list {
                let text = |key: &str| item.get(key).and_then(Value::as_str);
                let (Some(kind), Some(name), Some(path)) =
                    (text("kind"), text("name"), text("path"))
                else {
                    continue;
                };
                let lower = name.to_lowercase();
                if words.iter().all(|w| lower.contains(w.as_str())) {
                    hits.push(Hit {
                        repo: repo.name.clone(),
                        krate: node.name.clone(),
                        kind: kind.to_string(),
                        name: name.to_string(),
                        path: path.to_string(),
                        line: item
                            .get("line")
                            .and_then(Value::as_u64)
                            .and_then(|n| u32::try_from(n).ok())
                            .unwrap_or(0),
                    });
                }
            }
        }
    }
    hits.sort_by(|a, b| {
        (&a.repo, &a.krate, &a.path, a.line, &a.name)
            .cmp(&(&b.repo, &b.krate, &b.path, b.line, &b.name))
    });
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_model::{Fact, json};
    use std::path::PathBuf;

    fn item(kind: &str, name: &str, path: &str, line: u32) -> Value {
        let mut o = agora_model::agora_json::Object::new();
        o.insert("kind", kind);
        o.insert("name", name);
        o.insert("path", path);
        o.insert("line", line);
        Value::Object(o)
    }

    fn graph() -> Graph {
        let f = |subject: &str, items: Vec<Value>| {
            Fact::new(subject, "rust.items", Value::Array(items), "rust", "t")
        };
        let facts = vec![
            Fact::new("crate:b/zed", "cargo.version", json!("1"), "cargo", "t"),
            f(
                "crate:b/zed",
                vec![
                    item("fn", "parse_args", "src/b.rs", 9),
                    item("fn", "parse_all", "src/a.rs", 20),
                    item("struct", "Other", "src/a.rs", 1),
                ],
            ),
            f(
                "crate:a/abe",
                vec![item("method", "Parse", "src/lib.rs", 3)],
            ),
        ];
        let repos = [
            ("b".to_string(), PathBuf::from("/x/b")),
            ("a".to_string(), PathBuf::from("/x/a")),
        ];
        Graph::from_facts(&facts, &repos)
    }

    fn words(w: &[&str]) -> Vec<String> {
        w.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_name_must_contain_every_word_ignoring_case() {
        let hits = find(&graph(), &words(&["PARSE", "args"]));
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].name, "parse_args");
        assert_eq!(find(&graph(), &words(&["parse"])).len(), 3);
        assert!(find(&graph(), &words(&["nothing"])).is_empty());
    }

    #[test]
    fn hits_are_sorted_by_repo_crate_path_and_line() {
        let hits = find(&graph(), &words(&["parse"]));
        let order: Vec<(&str, &str, u32)> = hits
            .iter()
            .map(|h| (h.repo.as_str(), h.path.as_str(), h.line))
            .collect();
        assert_eq!(
            order,
            [
                ("a", "src/lib.rs", 3),
                ("b", "src/a.rs", 20),
                ("b", "src/b.rs", 9)
            ]
        );
    }

    #[test]
    fn a_crate_without_items_gives_no_hits() {
        let g = Graph::from_facts(&[], &[]);
        assert!(find(&g, &words(&["x"])).is_empty());
    }
}
