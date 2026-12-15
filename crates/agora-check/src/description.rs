//! Every crate says in one line what it is.

use crate::{Check, Floor, finding, short};
use agora_graph::Graph;
use agora_model::{Finding, Level};

pub(crate) struct Description;

impl Check for Description {
    fn name(&self) -> &'static str {
        "description"
    }

    fn run(&self, graph: &Graph, _floor: &Floor) -> Vec<Finding> {
        let mut out = Vec::new();
        for repo in graph.repos() {
            for c in graph.crates_in(&repo.name) {
                if c.description.is_none() {
                    out.push(finding(
                        "description",
                        Level::Warn,
                        &c.id,
                        format!(
                            "{} has no description. Add one to Cargo.toml.",
                            short(&c.id)
                        ),
                    ));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use agora_model::Value;

    #[test]
    fn a_described_crate_passes() {
        assert!(
            Description
                .run(&graph(&good_crate("a")), &Floor::builtin())
                .is_empty()
        );
    }

    #[test]
    fn a_crate_without_a_description_warns() {
        let mut facts = good_crate("a");
        facts.push(fact("crate:r/a", "cargo.description", Value::Null));
        let m = messages(&Description.run(&graph(&facts), &Floor::builtin()));
        assert_eq!(m.len(), 1);
        assert!(
            m[0].starts_with("warn crate:r/a r/a has no description"),
            "{m:?}"
        );
    }
}
