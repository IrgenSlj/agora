//! A crate must not use a crate in a higher layer.

use crate::{Check, Floor, finding, short};
use agora_graph::Graph;
use agora_model::{Finding, Level};

pub(crate) struct LayerRule;

impl Check for LayerRule {
    fn name(&self) -> &'static str {
        "layer-rule"
    }

    fn run(&self, graph: &Graph, _floor: &Floor) -> Vec<Finding> {
        graph
            .layer_violations()
            .into_iter()
            .filter_map(|(from, to)| {
                let (a, b) = (graph.node(&from)?, graph.node(&to)?);
                let message = format!(
                    "{} (layer {}) uses {} (layer {}), which is higher. Move the use down or fix a layer.",
                    short(&from),
                    a.layer?,
                    short(&to),
                    b.layer?
                );
                Some(finding("layer-rule", Level::Fail, &from, message))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use agora_model::json;

    #[test]
    fn an_upward_use_fails() {
        let mut facts = good_crate("low");
        facts.extend(good_crate("high"));
        facts.push(fact("crate:r/low", "cargo.layer", json!(1)));
        facts.push(fact("crate:r/high", "cargo.layer", json!(3)));
        facts.push(fact("crate:r/low", "cargo.uses", json!("crate:r/high")));
        let found = LayerRule.run(&graph(&facts), &Floor::builtin());
        let m = messages(&found);
        assert_eq!(m.len(), 1, "{m:?}");
        assert!(m[0].starts_with("fail crate:r/low"));
        assert!(
            m[0].contains("r/low (layer 1) uses r/high (layer 3)"),
            "{m:?}"
        );
    }

    #[test]
    fn a_downward_use_passes() {
        let mut facts = good_crate("low");
        facts.extend(good_crate("high"));
        facts.push(fact("crate:r/low", "cargo.layer", json!(1)));
        facts.push(fact("crate:r/high", "cargo.layer", json!(3)));
        facts.push(fact("crate:r/high", "cargo.uses", json!("crate:r/low")));
        assert!(LayerRule.run(&graph(&facts), &Floor::builtin()).is_empty());
    }
}
