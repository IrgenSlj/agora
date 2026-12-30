//! `agora speed`: local checks and CI per repository and day. CI is read through `gh` only
//! when asked; checks are timed from the session folders that hold a grant.
//!
//! A push is green or red by its run of the test workflow, the one workflow that runs the
//! tests on a push (`test_workflows` in `agora-work`). Days are UTC days; a day with neither a run
//! nor a check has no row.

use crate::cli::Args;
use crate::{Failure, Outcome, Setup, check_cmd, now, sessions_cmd, write_out};
use agora_source::ci::runs;
use agora_source::practice::workflows;
use agora_source::sessions::{self, Timed};
use agora_term::{SPEED_LEGEND, one_line, render_speed, render_speed_head};
use agora_work::practice::{deploy_workflows, test_workflows};
use agora_work::speed::{DAYS, day, days};
use std::process::ExitCode;

pub(crate) fn run(args: &Args, s: &Setup) -> Outcome {
    let known: Vec<String> = s.config.repos.iter().map(|r| r.name.clone()).collect();
    if let Some(m) = check_cmd::unknown_repos(&args.names, &known) {
        return Err(Failure::Usage(m));
    }
    let now = now();
    let since = day(now.saturating_sub((DAYS - 1) * 86_400));
    let chosen: Vec<_> = s
        .config
        .repos
        .iter()
        .filter(|r| args.names.is_empty() || args.names.contains(&r.name))
        .collect();
    let mut out = render_speed_head(chosen.len());
    // Each CI read waits on the network for seconds, so the repositories are read at once,
    // and the session records beside them.
    let (read, checks) = std::thread::scope(|scope| {
        let checks = scope.spawn(|| local_checks(s));
        let handles: Vec<_> = chosen
            .iter()
            .map(|repo| scope.spawn(|| runs(&repo.path, &since).map_err(|e| e.to_string())))
            .collect();
        let read: Vec<_> = handles
            .into_iter()
            .map(|h| h.join().unwrap_or_else(|_| Err("the read stopped".into())))
            .collect();
        let checks = checks
            .join()
            .unwrap_or_else(|_| Err("the read stopped".into()));
        (read, checks)
    });
    let mut failed = checks.is_err();
    let checks = match checks {
        Ok(Some(checks)) => checks,
        Ok(None) => {
            out.push_str("check: no granted session folder; `agora sessions` grants one\n");
            Vec::new()
        }
        Err(e) => {
            out.push_str(&format!(
                "check: cannot read session records: {}\n",
                one_line(&e)
            ));
            Vec::new()
        }
    };
    for (repo, found) in chosen.into_iter().zip(read) {
        let files = workflows(&repo.path);
        let tests = test_workflows(&files);
        failed |= found.is_err();
        let test = match tests.as_slice() {
            [one] => Some(one.as_str()),
            _ => None,
        };
        let times: Vec<(u64, u64)> = checks
            .iter()
            .filter(|c| c.repo == repo.name)
            .map(|c| (c.at, c.seconds))
            .collect();
        let (ci, error) = match &found {
            Ok(runs) => (runs.as_slice(), None),
            Err(e) => (&[][..], Some(e.as_str())),
        };
        let days = days(ci, test, &deploy_workflows(&files), &times, now);
        out.push_str(&render_speed(&repo.name, &tests, error, &days));
    }
    out.push_str(SPEED_LEGEND);
    write_out(&out).map_err(Failure::Error)?;
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// The local checks in every granted session folder, or `None` when no folder holds a grant.
fn local_checks(s: &Setup) -> Result<Option<Vec<Timed>>, String> {
    let folders = match sessions_cmd::granted(&s.config.sessions) {
        Ok(folders) => folders,
        Err(Failure::Usage(e) | Failure::Error(e)) => return Err(e),
    };
    if folders.is_empty() {
        return Ok(None);
    }
    sessions::scan_checks(&folders, &s.config.repos, &s.config.checks)
        .map(Some)
        .map_err(|e| e.to_string())
}
