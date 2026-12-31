//! Checks: rules that read the graph and emit findings.

#![cfg_attr(not(test), warn(clippy::unwrap_used))]
#![forbid(unsafe_code)]

mod description;
mod floor;
mod format;
mod layer_rule;
mod licence;
mod plate;

pub mod privacy;
pub mod stale;

pub use floor::{Floor, FloorError};

use agora_graph::Graph;
use agora_model::{Finding, Level, NodeId};

/// A rule over the graph.
pub trait Check {
    /// Short name, recorded on every finding.
    fn name(&self) -> &'static str;
    /// Reads the graph and says what is wrong. It never changes anything.
    fn run(&self, graph: &Graph, floor: &Floor) -> Vec<Finding>;
}

/// The one plain list of checks.
pub fn all() -> Vec<Box<dyn Check>> {
    vec![
        Box::new(layer_rule::LayerRule),
        Box::new(plate::Plate),
        Box::new(licence::Licence),
        Box::new(description::Description),
        Box::new(floor::FloorCheck),
        Box::new(format::Format),
    ]
}

fn evaluate(graph: &Graph, floor: &Floor) -> Vec<Finding> {
    all()
        .iter()
        .flat_map(|check| check.run(graph, floor))
        .collect()
}

fn sort_findings(findings: &mut [Finding]) {
    findings.sort_by(|a, b| {
        (&a.subject, &a.check, &a.message).cmp(&(&b.subject, &b.check, &b.message))
    });
}

/// How strictly to apply the house conventions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Policy {
    /// Apply every rule with its normal severity.
    #[default]
    House,
    /// Treat the repository floor and preferred licence as guidance.
    Home,
}

impl Policy {
    /// The stable profile name used by the CLI and reports.
    pub fn name(self) -> &'static str {
        match self {
            Self::House => "house",
            Self::Home => "home",
        }
    }

    fn apply(self, finding: &mut Finding) {
        if self == Self::Home && matches!(finding.check.as_str(), "floor" | "licence") {
            finding.level = Level::Warn;
        }
    }
}

impl std::str::FromStr for Policy {
    type Err = &'static str;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "house" => Ok(Self::House),
            "home" => Ok(Self::Home),
            _ => Err("choose --policy house or --policy home"),
        }
    }
}

/// The verdict and findings for one repository selection.
pub struct Report<'a> {
    /// Repository names in configured order.
    pub repos: Vec<&'a str>,
    /// Effective policy for this verdict.
    pub policy: Policy,
    /// Findings in deterministic order.
    pub findings: Vec<Finding>,
    /// Findings that make the check fail.
    pub fail: usize,
    /// Advisory findings.
    pub warn: usize,
}

impl<'a> Report<'a> {
    /// Apply the floor to the full graph, then filter the findings to the selected owners.
    /// Additional evidence supplies findings from checks that do not use the graph.
    pub fn evaluate(
        graph: &'a Graph,
        floor: &Floor,
        selection: &[String],
        extra: Vec<Finding>,
        policy: Policy,
    ) -> Self {
        let repos: Vec<_> = graph
            .repos()
            .into_iter()
            .map(|repo| repo.name.as_str())
            .filter(|repo| selection.is_empty() || selection.iter().any(|name| name == repo))
            .collect();
        let mut findings = evaluate(graph, floor);
        findings.extend(extra);
        findings.retain(|finding| match finding.subject.repository() {
            Some(repo) => repos.contains(&repo),
            None => format_in(graph, &finding.subject, &repos),
        });
        for finding in &mut findings {
            policy.apply(finding);
        }
        sort_findings(&mut findings);
        let fail = findings
            .iter()
            .filter(|finding| finding.level == Level::Fail)
            .count();
        let warn = findings.len() - fail;
        Self {
            repos,
            policy,
            findings,
            fail,
            warn,
        }
    }
}

/// A format belongs to every repository that holds one of its declared crates; one that
/// declares none belongs to every selection. Any other subject without a repository stays.
fn format_in(graph: &Graph, subject: &NodeId, repos: &[&str]) -> bool {
    let Some(node) = graph.node(subject).filter(|n| n.id.is_format()) else {
        return true;
    };
    let declared: Vec<NodeId> = [agora_model::EdgeKind::Writes, agora_model::EdgeKind::Reads]
        .into_iter()
        .flat_map(|role| agora_graph::formats::declared(node, role))
        .filter(NodeId::is_crate)
        .collect();
    declared.is_empty()
        || declared
            .iter()
            .any(|c| c.repository().is_some_and(|r| repos.contains(&r)))
}

/// Builds a finding.
pub(crate) fn finding(check: &str, level: Level, subject: &NodeId, message: String) -> Finding {
    Finding {
        check: check.to_string(),
        level,
        subject: subject.clone(),
        message,
    }
}

/// The crate or repository name inside an id, for messages.
pub(crate) fn short(id: &NodeId) -> &str {
    id.0.split_once(':').map_or(id.0.as_str(), |(_, rest)| rest)
}

#[cfg(test)]
pub(crate) mod testing {
    use agora_graph::Graph;
    use agora_model::{Fact, Value, json};
    use std::path::PathBuf;

    pub fn fact(subject: &str, key: &str, value: Value) -> Fact {
        Fact::new(subject, key, value, "test", "t")
    }

    pub fn graph(facts: &[Fact]) -> Graph {
        Graph::from_facts(facts, &[("r".to_string(), PathBuf::from("/r"))])
    }

    /// A crate with every fact the floor wants.
    pub fn good_crate(name: &str) -> Vec<Fact> {
        let s = format!("crate:r/{name}");
        vec![
            fact(&s, "cargo.layer", json!(1)),
            fact(&s, "cargo.license", json!("MIT OR Apache-2.0")),
            fact(&s, "cargo.description", json!("A crate")),
            fact(&s, "cargo.edition", json!("2024")),
            fact(&s, "cargo.rust_version", json!("1.95")),
            fact(&s, "cargo.targets", json!(["lib"])),
        ]
    }

    pub fn messages(found: &[agora_model::Finding]) -> Vec<String> {
        found
            .iter()
            .map(|f| format!("{} {} {}", f.level, f.subject, f.message))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;
    use agora_model::json;

    #[test]
    fn a_format_finding_follows_the_repositories_of_its_crates() {
        let s = "format:wire@1";
        let facts = [
            fact("crate:one/a", "cargo.layer", json!(1)),
            fact("crate:two/b", "cargo.layer", json!(1)),
            fact(s, "format.writer", json!("crate:one/a")),
            fact("format:lone@1", "format.name", json!("Lone")),
        ];
        let graph = Graph::from_facts(
            &facts,
            &[("one".into(), "/one".into()), ("two".into(), "/two".into())],
        );
        let formats = |selection: &[&str]| -> Vec<String> {
            let selection: Vec<String> = selection.iter().map(|s| s.to_string()).collect();
            Report::evaluate(&graph, &Floor::builtin(), &selection, vec![], Policy::House)
                .findings
                .into_iter()
                .filter(|f| f.check == "format")
                .map(|f| f.subject.0)
                .collect()
        };
        // wire has no reader; lone has neither end and belongs to every selection.
        assert_eq!(formats(&["one"]), ["format:lone@1", "format:lone@1", s]);
        assert_eq!(formats(&["two"]), ["format:lone@1", "format:lone@1"]);
    }

    #[test]
    fn report_filters_findings_after_cross_repository_evaluation() {
        let facts = [
            fact("crate:team/app/use", "cargo.layer", json!(1)),
            fact("crate:team/app/use", "cargo.uses", json!("crate:parts/lib")),
            fact("crate:parts/lib", "cargo.layer", json!(2)),
        ];
        let graph = Graph::from_facts(
            &facts,
            &[
                ("team/app".into(), "/app".into()),
                ("parts".into(), "/parts".into()),
            ],
        );
        let extra = vec![finding(
            "privacy.fixture",
            Level::Fail,
            &NodeId("repo:parts".into()),
            "path count".into(),
        )];
        let report = Report::evaluate(
            &graph,
            &Floor::builtin(),
            &["team/app".into()],
            extra,
            Policy::House,
        );
        assert_eq!(report.repos, ["team/app"]);
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.check == "layer-rule")
        );
        assert!(
            report
                .findings
                .iter()
                .all(|finding| finding.subject.repository() == Some("team/app"))
        );
        assert_eq!(report.fail + report.warn, report.findings.len());
        let personal = Report::evaluate(
            &graph,
            &Floor::builtin(),
            &["team/app".into()],
            vec![],
            Policy::Home,
        );
        assert_eq!(personal.fail, 1);
        assert_eq!(personal.policy, Policy::Home);
    }

    fn run_all(graph: &Graph, floor: &Floor) -> Vec<Finding> {
        let mut findings = evaluate(graph, floor);
        sort_findings(&mut findings);
        findings
    }

    #[test]
    fn run_all_is_sorted_and_clean_input_is_quiet() {
        let floor = Floor::builtin();
        let clean = graph(&good_crate("a"));
        assert!(run_all(&clean, &floor).is_empty());

        let mut facts = good_crate("zed");
        facts.push(fact("crate:r/zed", "cargo.license", json!("GPL-3.0")));
        facts.extend(good_crate("abe"));
        facts.push(fact("crate:r/abe", "cargo.description", Value::Null));
        facts.push(fact("crate:r/abe", "cargo.license", Value::Null));
        let found = run_all(&graph(&facts), &floor);
        let keys: Vec<(String, String)> = found
            .iter()
            .map(|f| (f.subject.0.clone(), f.check.clone()))
            .collect();
        let mut sorted = keys.clone();
        sorted.sort();
        assert_eq!(keys, sorted);
        assert!(keys.len() >= 2);
    }

    use agora_model::Value;
}
