//! The JSON of `agora status` and `agora map`: the graph as the pages in `docs/json.md` promise it.

use crate::scan::Problem;
use agora_graph::Graph;
use agora_model::agora_json::{self, Object, ToJson};
use agora_model::{Value, json};

/// Which sources of which repositories could not be read.
fn coverage(problems: &[Problem]) -> Value {
    let failures = problems
        .iter()
        .map(|p| {
            Value::Object(
                Object::new()
                    .with("repo", &p.repo)
                    .with("source", p.source.unwrap_or("root")),
            )
        })
        .collect::<Vec<_>>();
    Value::Object(
        Object::new()
            .with("complete", failures.is_empty())
            .with("failures", failures),
    )
}

/// The JSON of `agora status`.
pub(crate) fn status_json(graph: &Graph, problems: &[Problem]) -> Value {
    let repos: Vec<Value> = graph
        .repos()
        .iter()
        .map(|r| {
            let crates = graph.crates_in(&r.name);
            let get = |k: &str| r.attrs.get(k).cloned().unwrap_or(Value::Null);
            Value::Object(
                Object::new()
                    .with("name", &r.name)
                    .with(
                        "repository",
                        r.attrs
                            .get("config.repository")
                            .and_then(Value::as_str)
                            .unwrap_or(&r.name),
                    )
                    .with("revision", get("git.revision"))
                    .with("dirty", get("git.dirty"))
                    .with("branch", get("git.branch"))
                    .with("head", get("git.head"))
                    .with("changes", get("git.changes"))
                    .with("unpushed", get("git.unpushed"))
                    .with("last_commit", get("git.last_commit"))
                    .with("crates", crates.len())
                    .with(
                        "labelled",
                        crates.iter().filter(|c| c.layer.is_some()).count(),
                    )
                    .with(
                        "described",
                        crates.iter().filter(|c| c.description.is_some()).count(),
                    )
                    .with("missing", r.attrs.get("repo.missing") == Some(&json!(true))),
            )
        })
        .collect();
    Value::Object(
        Object::new()
            .with("v", 1u8)
            .with("repos", repos)
            .with("coverage", coverage(problems))
            .with("stray_plates", stray_json(graph))
            .with("plate_conflicts", conflicts_json(graph)),
    )
}

/// The JSON of `agora map`.
pub(crate) fn map_json(graph: &Graph, problems: &[Problem]) -> Value {
    let nodes: Vec<Value> = graph
        .nodes()
        .iter()
        .map(|n| {
            Value::Object(
                Object::new()
                    .with("id", &n.id)
                    .with("kind", &n.kind)
                    .with("name", &n.name)
                    .with("repo", &n.repo)
                    .with("layer", n.layer)
                    .with("description", &n.description)
                    .with("items", agora_graph::library::items(n)),
            )
        })
        .collect();
    let violations: Vec<Value> = graph
        .layer_violations()
        .into_iter()
        .map(|(a, b)| Value::Object(Object::new().with("from", a).with("to", b)))
        .collect();
    let edges: Vec<Value> = graph.edges().iter().map(ToJson::to_json).collect();
    let unresolved_git = graph
        .unresolved_git_uses()
        .iter()
        .map(|gap| {
            let reason = match gap.candidates.len() {
                0 => "unmapped",
                1 => "package_missing",
                _ => "ambiguous",
            };
            Value::Object(
                Object::new()
                    .with("from", &gap.from)
                    .with("package", &gap.package)
                    .with("reason", reason)
                    .with("candidates", &gap.candidates),
            )
        })
        .collect::<Vec<_>>();
    Value::Object(
        Object::new()
            .with("v", 1u8)
            .with("nodes", nodes)
            .with("edges", edges)
            .with("unresolved_git", unresolved_git)
            .with("violations", violations)
            .with("coverage", coverage(problems))
            .with("stray_plates", stray_json(graph))
            .with("plate_conflicts", conflicts_json(graph)),
    )
}

fn stray_json(graph: &Graph) -> Vec<Value> {
    graph
        .stray_plates()
        .iter()
        .map(|id| Value::from(id.0.as_str()))
        .collect()
}

fn conflicts_json(graph: &Graph) -> Vec<Value> {
    graph
        .plate_conflicts()
        .into_iter()
        .map(|(id, own, plate)| {
            Value::Object(
                Object::new()
                    .with("id", id)
                    .with("crate_layer", own)
                    .with("config_layer", plate),
            )
        })
        .collect()
}

/// JSON for a person or a program: members in name order, one per line.
pub(crate) fn pretty(v: &Value) -> String {
    let mut s = agora_json::to_string_pretty(&sorted(v));
    s.push('\n');
    s
}

/// The same value with the members of every object in name order.
fn sorted(v: &Value) -> Value {
    match v {
        Value::Array(items) => Value::Array(items.iter().map(sorted).collect()),
        Value::Object(o) => {
            let mut members: Vec<_> = o.iter().collect();
            members.sort_by(|a, b| a.0.cmp(b.0));
            let mut out = Object::new();
            for (k, v) in members {
                out.insert(k.as_str(), sorted(v));
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}
