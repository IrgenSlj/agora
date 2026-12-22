//! `agora practice [--json] [REPO...]`: build, test and agent habits read from each repository's
//! own files. `agora-source` reads them, `agora-work` holds the rules, `agora-term` the text;
//! the reasons are in `docs/practice.md`.

use crate::{Outcome, Scanned, Setup, cli::Args, print};
use agora_model::{
    Value,
    agora_json::{self, Object},
};
use agora_source::practice::read;
use agora_term::render_practice;
use agora_work::practice::{Finding, assess};

pub(crate) fn run(args: &Args, _: &Setup, scan: Scanned) -> Outcome {
    let report = answers(&scan);
    print(&if args.json {
        render_json(&report)
    } else {
        render_practice(&report)
    })
}

/// All selected repositories, in configuration order.
pub(crate) fn answers(scan: &Scanned) -> Vec<(String, Vec<Finding>)> {
    scan.repos
        .iter()
        .map(|r| {
            let crates: Vec<(String, String)> = scan
                .graph
                .nodes()
                .iter()
                .filter(|n| n.id.is_crate() && n.id.repository() == Some(r.name.as_str()))
                .filter_map(|n| {
                    let dir = n.attrs.get("cargo.manifest_dir")?.as_str()?;
                    Some((n.name.clone(), dir.to_string()))
                })
                .collect();
            let files = read(&r.path, &crates);
            (r.name.clone(), assess(&files))
        })
        .collect()
}

/// Keep free-form notes and file paths out of the machine report.
fn render_json(all: &[(String, Vec<Finding>)]) -> String {
    let repos: Vec<Value> = all
        .iter()
        .map(|(name, findings)| {
            let findings: Vec<Value> = findings
                .iter()
                .map(|f| {
                    Value::Object(
                        Object::new()
                            .with("rule", f.rule)
                            .with("state", f.state.word())
                            .with("count", f.count),
                    )
                })
                .collect();
            Value::Object(Object::new().with("name", name).with("findings", findings))
        })
        .collect();
    let value = Value::Object(Object::new().with("v", 1u8).with("repos", repos));
    agora_json::to_string_pretty(&value) + "\n"
}
