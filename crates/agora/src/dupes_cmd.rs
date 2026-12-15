//! `agora dupes`: code that appears in more than one crate.

use agora_dupe::{Options, Place, SourceFile, Twin, find};
use agora_graph::Graph;
use agora_model::Value;
use agora_model::agora_json::{self, Object};
use std::path::{Path, PathBuf};

/// Every `.rs` file under the crate's folder, as paths relative to it, in name order.
/// Skips `target` folders, hidden folders and folders of other crates.
fn rust_files(dir: &Path) -> Vec<PathBuf> {
    fn walk(root: &Path, rel: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(root.join(rel)) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = rel.join(&name);
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                let own = root.join(&path).join("Cargo.toml").exists();
                if name != "target" && !name.starts_with('.') && !own {
                    walk(root, &path, out);
                }
            } else if kind.is_file() && name.ends_with(".rs") {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, Path::new(""), &mut out);
    out.sort();
    out
}

/// The sources of every crate in the graph. `roots` lists each repository's name and path.
fn read_sources(graph: &Graph, roots: &[(String, PathBuf)]) -> Vec<SourceFile> {
    let mut files = Vec::new();
    for (repo, root) in roots {
        for node in graph.crates_in(repo) {
            let Some(dir) = node.attrs.get("cargo.manifest_dir").and_then(Value::as_str) else {
                continue;
            };
            let base = root.join(dir);
            for rel in rust_files(&base) {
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

fn place_text(p: &Place) -> String {
    format!(
        "{}/{} {}:{}-{}",
        p.repo, p.krate, p.path, p.first_line, p.last_line
    )
}

/// The report as text, one line per pair and a count.
pub fn render_text(found: &[Twin], ascii: bool) -> String {
    let arrow = if ascii { "<->" } else { "\u{2194}" };
    let mut out = String::new();
    for t in found {
        out.push_str(&format!(
            "{}  {arrow}  {}  ({} tokens)\n",
            place_text(&t.a),
            place_text(&t.b),
            t.tokens
        ));
    }
    let n = found.len();
    out.push_str(&format!("{n} {}\n", if n == 1 { "twin" } else { "twins" }));
    out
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
