//! `agora check`: runs the checks and prints the findings.

use agora_check::Floor;
use agora_graph::Graph;
use agora_model::agora_json::{self, Object, ToJson};
use agora_model::{Finding, Level, Value};
use agora_term::Style;

/// The names that are not known repositories, as one message that lists the known ones.
pub fn unknown_repos(names: &[String], known: &[String]) -> Option<String> {
    let bad: Vec<&str> = names
        .iter()
        .filter(|n| !known.contains(n))
        .map(String::as_str)
        .collect();
    if bad.is_empty() {
        return None;
    }
    Some(format!(
        "no repository named {}. Known repositories: {}",
        bad.join(", "),
        known.join(", ")
    ))
}

/// Runs every check. Returns the text to print and whether any finding fails.
pub fn check(
    graph: &Graph,
    names: &[String],
    json: bool,
    style: &Style,
    extra: Vec<Finding>,
) -> (String, bool) {
    let mut all = agora_check::run_all(graph, &Floor::builtin());
    all.extend(extra);
    let repos: Vec<&str> = graph
        .repos()
        .iter()
        .map(|r| r.name.as_str())
        .filter(|r| names.is_empty() || names.iter().any(|n| n == r))
        .collect();
    let found: Vec<&Finding> = all
        .iter()
        .filter(|f| {
            f.subject
                .repository()
                .is_none_or(|repo| repos.contains(&repo))
        })
        .collect();
    let fail = found.iter().filter(|f| f.level == Level::Fail).count();
    let warn = found.len() - fail;
    let out = if json {
        render_json(&found, fail, warn)
    } else {
        agora_term::render_check(&found, &repos, style)
    };
    (out, fail > 0)
}

fn render_json(found: &[&Finding], fail: usize, warn: usize) -> String {
    let findings: Vec<Value> = found.iter().map(|f| f.to_json()).collect();
    let v = Value::Object(
        Object::new()
            .with("v", 1u8)
            .with("findings", findings)
            .with("fail", fail)
            .with("warn", warn),
    );
    let mut s = agora_json::to_string_pretty(&v);
    s.push('\n');
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_model::{Fact, json};
    use std::path::PathBuf;

    fn style() -> Style {
        Style {
            colour: false,
            ascii: false,
            width: 100,
        }
    }

    fn graph() -> Graph {
        let f = |s: &str, k: &str, v: Value| Fact::new(s, k, v, "t", "t");
        let facts = vec![
            f("crate:a/x", "cargo.targets", json!(["lib"])),
            f("crate:a/x", "cargo.license", json!("MIT OR Apache-2.0")),
            f("crate:a/x", "cargo.description", json!("d")),
            f("crate:b/y", "cargo.targets", json!(["lib"])),
            f("crate:b/y", "cargo.layer", json!(1)),
            f("crate:b/y", "cargo.license", json!("MIT OR Apache-2.0")),
        ];
        let repos = [
            ("a".to_string(), PathBuf::from("/a")),
            ("b".to_string(), PathBuf::from("/b")),
        ];
        Graph::from_facts(&facts, &repos)
    }

    #[test]
    fn text_groups_by_repository() {
        let (out, failed) = check(&graph(), &[], false, &style(), vec![]);
        assert!(!failed);
        assert!(out.contains("\na\n  x\n    warn  "), "{out}");
        assert!(out.contains("\nb\n  y\n    warn  description  "), "{out}");
        assert!(out.contains("CHECK 0 fail  2 warn"), "{out}");
    }

    #[test]
    fn names_keep_only_those_repositories() {
        let (out, _) = check(&graph(), &["b".to_string()], false, &style(), vec![]);
        assert!(!out.contains("\na\n"), "{out}");
        assert!(out.contains("CHECK 0 fail  1 warn"), "{out}");
    }

    #[test]
    fn json_keeps_member_order() {
        let (out, _) = check(&graph(), &["b".to_string()], true, &style(), vec![]);
        assert!(
            out.starts_with("{\n  \"v\": 1,\n  \"findings\": ["),
            "{out}"
        );
        assert!(out.contains("\"check\": \"description\",\n"), "{out}");
        assert!(out.ends_with("\"fail\": 0,\n  \"warn\": 1\n}\n"), "{out}");
    }

    #[test]
    fn unknown_names_list_the_known() {
        let known = ["a".to_string(), "b".to_string()];
        assert_eq!(unknown_repos(&["a".to_string()], &known), None);
        let m = unknown_repos(&["z".to_string()], &known).expect("unknown");
        assert!(m.contains("z") && m.contains("a, b"));
    }
}
