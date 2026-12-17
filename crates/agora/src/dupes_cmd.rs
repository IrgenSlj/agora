//! `agora dupes`: code that appears in more than one crate.

use agora_dupe::{Options, Place, SourceFile, Twin, find};
use agora_graph::Graph;
use agora_model::Value;
use agora_model::agora_json::{self, Object};
use std::path::PathBuf;

/// The sources of every crate in the graph. `roots` lists each repository's name and path.
fn read_sources(graph: &Graph, roots: &[(String, PathBuf)]) -> Vec<SourceFile> {
    let mut files = Vec::new();
    for (repo, root) in roots {
        for node in graph.crates_in(repo) {
            let Some(dir) = node.attrs.get("cargo.manifest_dir").and_then(Value::as_str) else {
                continue;
            };
            let base = root.join(dir);
            let found = agora_source::rust::files(&base).unwrap_or_else(|e| {
                eprintln!("agora: warning: {e}");
                Vec::new()
            });
            for rel in found {
                let Ok(text) = std::fs::read_to_string(base.join(&rel)) else {
                    continue;
                };
                files.push(SourceFile {
                    repo: repo.clone(),
                    krate: node.name.clone(),
                    path: rel.to_string_lossy().replace('\\', "/"),
                    text,
                });
            }
        }
    }
    files
}

/// Finds the twins; with `names`, at least one side of each is in those repositories.
pub fn twins(
    graph: &Graph,
    roots: &[(String, PathBuf)],
    names: &[String],
    min: Option<usize>,
) -> Vec<Twin> {
    let mut opts = Options::default();
    if let Some(m) = min {
        opts.min = m;
    }
    let mut found = find(&read_sources(graph, roots), &opts);
    if !names.is_empty() {
        found.retain(|t| names.contains(&t.a.repo) || names.contains(&t.b.repo));
    }
    found
}

fn place_json(p: &Place) -> Value {
    Value::Object(
        Object::new()
            .with("repo", &p.repo)
            .with("crate", &p.krate)
            .with("path", &p.path)
            .with("first_line", u64::from(p.first_line))
            .with("last_line", u64::from(p.last_line)),
    )
}

/// The report as JSON.
pub fn render_json(found: &[Twin]) -> String {
    let items: Vec<Value> = found
        .iter()
        .map(|t| {
            Value::Object(
                Object::new()
                    .with("tokens", t.tokens)
                    .with("a", place_json(&t.a))
                    .with("b", place_json(&t.b)),
            )
        })
        .collect();
    let v = Value::Object(Object::new().with("v", 1u8).with("twins", items));
    let mut s = agora_json::to_string_pretty(&v);
    s.push('\n');
    s
}
