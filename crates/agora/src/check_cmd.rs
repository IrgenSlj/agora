//! `agora check`: runs the checks and prints the findings.

use agora_check::Floor;
use agora_graph::Graph;
use agora_model::agora_json::{self, Object, ToJson};
use agora_model::{Finding, Level, Value};

/// The repository a finding is about, read from its subject.
fn repo_of(finding: &Finding) -> &str {
    let rest = finding
        .subject
        .0
        .split_once(':')
        .map_or(finding.subject.0.as_str(), |(_, r)| r);
    rest.split_once('/').map_or(rest, |(repo, _)| repo)
}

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
pub fn check(graph: &Graph, names: &[String], json: bool) -> (String, bool) {
    let all = agora_check::run_all(graph, &Floor::builtin());
    let repos: Vec<&str> = graph
        .repos()
        .iter()
        .map(|r| r.name.as_str())
        .filter(|r| names.is_empty() || names.iter().any(|n| n == r))
        .collect();
    let found: Vec<&Finding> = all.iter().filter(|f| repos.contains(&repo_of(f))).collect();
    let fail = found.iter().filter(|f| f.level == Level::Fail).count();
    let warn = found.len() - fail;
    let out = if json {
        render_json(&found, fail, warn)
    } else {
        render_text(&found, &repos, fail, warn)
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

fn render_text(found: &[&Finding], repos: &[&str], fail: usize, warn: usize) -> String {
    if found.is_empty() {
        return "all checks pass\n".to_string();
    }
    let mut out = String::new();
    for repo in repos {
        let mine: Vec<&&Finding> = found.iter().filter(|f| repo_of(f) == *repo).collect();
        if mine.is_empty() {
            continue;
        }
        out.push_str(repo);
        out.push('\n');
        let mut last: Option<&str> = None;
        for f in mine {
            let subject = f.subject.0.as_str();
            if !subject.starts_with("repo:") && last != Some(subject) {
                let name = subject.rsplit_once('/').map_or(subject, |(_, n)| n);
                out.push_str(&format!("  {name}\n"));
            }
            last = Some(subject);
            let pad = if subject.starts_with("repo:") {
                "  "
            } else {
                "    "
            };
            out.push_str(&format!("{pad}{}  {}  {}\n", f.level, f.check, f.message));
        }
    }
    out.push_str(&format!(
        "{fail} fail, {warn} warn in {} repos\n",
        repos.len()
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_model::{Fact, NodeId, json};
    use std::path::PathBuf;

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
        let (out, failed) = check(&graph(), &[], false);
        assert!(!failed);
        assert!(out.starts_with("a\n  x\n    warn  "), "{out}");
        assert!(out.contains("\nb\n  y\n    warn  description  "), "{out}");
        assert!(out.ends_with("0 fail, 2 warn in 2 repos\n"), "{out}");
    }

    #[test]
    fn names_keep_only_those_repositories() {
        let (out, _) = check(&graph(), &["b".to_string()], false);
        assert!(!out.contains("\na\n") && !out.starts_with("a\n"), "{out}");
        assert!(out.ends_with("0 fail, 1 warn in 1 repos\n"), "{out}");
    }

    #[test]
    fn json_keeps_member_order() {
        let (out, _) = check(&graph(), &["b".to_string()], true);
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

    #[test]
    fn repo_comes_from_the_subject() {
        let f = |s: &str| Finding {
            check: "c".into(),
            level: Level::Warn,
            subject: NodeId(s.into()),
            message: "m".into(),
        };
        assert_eq!(repo_of(&f("repo:a")), "a");
        assert_eq!(repo_of(&f("crate:a/x")), "a");
    }
}
