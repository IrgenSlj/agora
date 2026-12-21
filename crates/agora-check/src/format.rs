//! Every format has a writer and a reader, and names only crates on the map.

use crate::{Check, Floor, finding, short};
use agora_graph::Graph;
use agora_model::{EdgeKind, Finding, Level};

pub(crate) struct Format;

impl Check for Format {
    fn name(&self) -> &'static str {
        "format"
    }

    fn run(&self, graph: &Graph, _floor: &Floor) -> Vec<Finding> {
        let mut out = Vec::new();
        let warn = |out: &mut Vec<Finding>, f: &agora_model::Node, m: String| {
            out.push(finding("format", Level::Warn, &f.id, m));
        };
        for f in graph.formats() {
            let declared = |role| agora_graph::formats::declared(f, role);
            if declared(EdgeKind::Writes).is_empty() {
                let m = format!(
                    "{} has no writer. Name the crate that writes it.",
                    short(&f.id)
                );
                warn(&mut out, f, m);
            }
            if declared(EdgeKind::Reads).is_empty() {
                let m = format!(
                    "{} has no reader. Name a crate that reads it.",
                    short(&f.id)
                );
                warn(&mut out, f, m);
            }
        }
        for gap in graph.format_gaps() {
            let role = if gap.role == EdgeKind::Writes {
                "writer"
            } else {
                "reader"
            };
            let m = format!(
                "{} names {} as a {role}, but the map has no such crate.",
                short(&gap.format),
                short(&gap.krate)
            );
            out.push(finding("format", Level::Warn, &gap.format, m));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use agora_model::{Fact, json};

    fn format(writers: &[&str], readers: &[&str]) -> Vec<Fact> {
        let s = "format:wire@1";
        let mut v = vec![
            fact(s, "format.name", json!("Wire")),
            fact(s, "format.v", json!(1)),
        ];
        v.extend(writers.iter().map(|w| fact(s, "format.writer", json!(*w))));
        v.extend(readers.iter().map(|r| fact(s, "format.reader", json!(*r))));
        v
    }

    fn run(facts: &[Fact]) -> Vec<String> {
        messages(&Format.run(&graph(facts), &Floor::builtin()))
    }

    #[test]
    fn a_format_with_a_writer_and_a_reader_passes() {
        let mut facts = good_crate("a");
        facts.extend(good_crate("b"));
        facts.extend(format(&["crate:r/a"], &["crate:r/b"]));
        assert!(run(&facts).is_empty());
    }

    #[test]
    fn a_format_with_no_writer_or_no_reader_warns() {
        let mut facts = good_crate("a");
        facts.extend(format(&[], &["crate:r/a"]));
        assert_eq!(
            run(&facts),
            ["warn format:wire@1 wire@1 has no writer. Name the crate that writes it."]
        );
        let mut facts = good_crate("a");
        facts.extend(format(&["crate:r/a"], &[]));
        assert_eq!(
            run(&facts),
            ["warn format:wire@1 wire@1 has no reader. Name a crate that reads it."]
        );
    }

    #[test]
    fn an_unknown_crate_warns_once_per_role() {
        let mut facts = good_crate("a");
        facts.extend(format(&["crate:r/a"], &["crate:r/ghost"]));
        assert_eq!(
            run(&facts),
            ["warn format:wire@1 wire@1 names r/ghost as a reader, but the map has no such crate."]
        );
    }
}
