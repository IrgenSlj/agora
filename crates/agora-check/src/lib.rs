//! Checks: rules that read the graph and emit findings.
#![forbid(unsafe_code)]

mod description;
mod floor;
mod layer_rule;
mod licence;
mod plate;

pub mod privacy;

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
    ]
}

/// Runs every check. Findings are sorted by subject, then check, then message.
pub fn run_all(graph: &Graph, floor: &Floor) -> Vec<Finding> {
    let mut found: Vec<Finding> = all().iter().flat_map(|c| c.run(graph, floor)).collect();
    found.sort_by(|a, b| {
        (&a.subject, &a.check, &a.message).cmp(&(&b.subject, &b.check, &b.message))
    });
    found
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
