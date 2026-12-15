//! Every crate carries the floor's licence.

use crate::{Check, Floor, finding, short};
use agora_graph::Graph;
use agora_model::{Finding, Level, Value};

pub(crate) struct Licence;

impl Check for Licence {
    fn name(&self) -> &'static str {
        "licence"
    }

    fn run(&self, graph: &Graph, floor: &Floor) -> Vec<Finding> {
        let mut out = Vec::new();
        for repo in graph.repos() {
            for c in graph.crates_in(&repo.name) {
                let have = c.attrs.get("cargo.license").and_then(Value::as_str);
                let message = match have {
                    Some(l) if l == floor.licence => continue,
                    Some(l) => format!(
                        "{} is licensed {l}. Change it to {}.",
                        short(&c.id),
                        floor.licence
                    ),
                    None => format!(
                        "{} has no licence. Set it to {}.",
                        short(&c.id),
                        floor.licence
                    ),
                };
                out.push(finding("licence", Level::Fail, &c.id, message));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use agora_model::json;

    #[test]
    fn the_floor_licence_passes() {
        assert!(
            Licence
                .run(&graph(&good_crate("a")), &Floor::builtin())
                .is_empty()
        );
    }

    #[test]
    fn a_missing_or_other_licence_fails() {
        let mut facts = good_crate("a");
        facts.push(fact("crate:r/a", "cargo.license", Value::Null));
        facts.extend(good_crate("b"));
        facts.push(fact("crate:r/b", "cargo.license", json!("MIT")));
        let m = messages(&Licence.run(&graph(&facts), &Floor::builtin()));
        assert_eq!(m.len(), 2, "{m:?}");
        assert!(
            m.iter()
                .any(|x| x.starts_with("fail crate:r/a") && x.contains("no licence"))
        );
        assert!(
            m.iter()
                .any(|x| x.starts_with("fail crate:r/b") && x.contains("licensed MIT"))
        );
    }
}
