//! Every crate has a plate: a layer, from its own manifest or from the configuration.

use crate::{Check, Floor, finding, short};
use agora_graph::Graph;
use agora_model::{Finding, Level};

pub(crate) struct Plate;

impl Check for Plate {
    fn name(&self) -> &'static str {
        "plate"
    }

    fn run(&self, graph: &Graph, _floor: &Floor) -> Vec<Finding> {
        let mut out = Vec::new();
        for repo in graph.repos() {
            for c in graph.crates_in(&repo.name) {
                if c.layer.is_none() {
                    out.push(finding(
                        "plate",
                        Level::Warn,
                        &c.id,
                        format!(
                            "{} needs a plate: add [package.metadata.agora] layer, or a plate in the configuration.",
                            short(&c.id)
                        ),
                    ));
                }
            }
        }
        for id in graph.stray_plates() {
            out.push(finding(
                "plate",
                Level::Warn,
                &id,
                format!(
                    "The configuration has a plate for {}, which is not a crate. Remove it.",
                    short(&id)
                ),
            ));
        }
        for (id, own, plated) in graph.plate_conflicts() {
            out.push(finding(
                "plate",
                Level::Warn,
                &id,
                format!(
                    "{} says layer {own} but the configuration says layer {plated}. Remove one.",
                    short(&id)
                ),
            ));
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
    fn a_plated_crate_passes() {
        assert!(
            Plate
                .run(&graph(&good_crate("a")), &Floor::builtin())
                .is_empty()
        );
        let facts = vec![
            fact("crate:r/a", "cargo.targets", json!(["lib"])),
            fact("crate:r/a", "plate.layer", json!(2)),
        ];
        assert!(Plate.run(&graph(&facts), &Floor::builtin()).is_empty());
    }

    #[test]
    fn a_crate_without_a_layer_warns() {
        let facts = vec![fact("crate:r/a", "cargo.targets", json!(["lib"]))];
        let m = messages(&Plate.run(&graph(&facts), &Floor::builtin()));
        assert_eq!(m.len(), 1);
        assert!(
            m[0].starts_with("warn crate:r/a r/a needs a plate"),
            "{m:?}"
        );
    }

    #[test]
    fn strays_and_conflicts_warn() {
        let mut facts = good_crate("a");
        facts.push(fact("crate:r/a", "plate.layer", json!(4)));
        facts.push(fact("crate:r/ghost", "plate.layer", json!(2)));
        let m = messages(&Plate.run(&graph(&facts), &Floor::builtin()));
        assert_eq!(m.len(), 2, "{m:?}");
        assert!(m.iter().any(|x| x.contains("plate for r/ghost")));
        assert!(
            m.iter()
                .any(|x| x.contains("layer 1 but the configuration says layer 4"))
        );
    }
}
