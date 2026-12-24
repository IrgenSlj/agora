//! `agora sweep RULE [REPO...]`: one practice rule brought to every repository, as a plan
//! and one prompt per repository to fix.
//!
//! Agora writes no repository: the prompts go to agent sessions, which change, check, measure
//! and commit. The procedure behind them is in `docs/practice.md`, "Sweeps across repositories".

use crate::{Failure, Outcome, Scanned, Setup, cli::Args, practice, print};
use agora_term::render_sweep;
use agora_work::sweep::{Row, rule};

pub(crate) fn check(args: &Args) -> Result<(), Failure> {
    rule(&args.names[0]).map(drop).map_err(Failure::Usage)
}

pub(crate) fn run(args: &Args, _: &Setup, scan: Scanned) -> Outcome {
    let rule = rule(&args.names[0]).map_err(Failure::Usage)?;
    let rows: Vec<_> = practice::answers(&scan)
        .into_iter()
        .zip(&scan.repos)
        .map(|((repo, findings), config)| {
            let finding = findings
                .into_iter()
                .find(|f| f.rule == rule.id)
                .expect("one finding per rule");
            Row {
                repo,
                path: config.path.clone(),
                finding,
            }
        })
        .collect();
    if rows.iter().any(|r| {
        r.repo.chars().any(char::is_control)
            || r.path
                .to_str()
                .is_none_or(|p| p.chars().any(char::is_control))
    }) {
        return Err(Failure::Error(
            "sweep requires UTF-8 repository names and paths without control characters".into(),
        ));
    }
    let command = if args.command.as_deref() == Some("draft") {
        "agora draft practice"
    } else {
        "agora practice"
    };
    print(&render_sweep(rule, &rows, command))
}
