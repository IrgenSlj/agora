//! `agora speed`: local checks and CI per repository and day. CI is read through `gh` only
//! when asked; checks are timed from the session folders that hold a grant.
//!
//! A push is green or red by its run of the test workflow, the one workflow that runs the
//! tests on a push (`practice::test_workflows`). Days are UTC days; a day with neither a run
//! nor a check has no row.

use crate::cli::Args;
use crate::practice::{one_line, test_workflows, workflows};
use crate::{Failure, Outcome, Setup, check_cmd, now, sessions_cmd, write_out};
use agora_model::rfc3339;
use agora_source::ci::{CiRun, runs};
use agora_source::sessions::{self, Timed};
use std::collections::BTreeMap;
use std::process::ExitCode;

/// The days shown, today included.
const DAYS: u64 = 7;

/// One day of checks and CI in one repository.
#[derive(Debug, Default, PartialEq, Eq)]
struct Day {
    day: String,
    /// The middle local check, in seconds.
    check: Option<u64>,
    /// Pushes the test workflow passed, and failed.
    green: usize,
    red: usize,
    /// Wall seconds of every finished run.
    ci_seconds: u64,
    /// The middle wait from a push to its green test run, in seconds.
    to_green: Option<u64>,
}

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
    let plural = if chosen.len() == 1 { "y" } else { "ies" };
    let mut out = format!(
        "SPEED  {} repositor{plural}, the last {DAYS} days in UTC\n",
        chosen.len()
    );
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
        let tests = test_workflows(&workflows(&repo.path));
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
        let days = days(ci, test, &times, now);
        out.push_str(&render(&repo.name, &tests, error, &days));
    }
    out.push_str(LEGEND);
    write_out(&out).map_err(Failure::Error)?;
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// What the columns mean, once under the tables.
const LEGEND: &str = "check: the middle local check, from session records · CI min: wall \
minutes of every finished run\ngreen, red: pushes the test workflow passed or failed · to \
green: the middle wait from a push to green\n";

/// The local checks in every granted session folder, or `None` when no folder holds a grant.
fn local_checks(s: &Setup) -> Result<Option<Vec<Timed>>, String> {
    let folders = match sessions_cmd::granted(&s.config.sessions) {
        Ok(folders) => folders,
        Err(Failure::Usage(e) | Failure::Error(e)) => return Err(e),
    };
    if folders.is_empty() {
        return Ok(None);
    }
    sessions::scan_checks(&folders, &s.config.repos)
        .map(Some)
        .map_err(|e| e.to_string())
}

/// A day's row with the times that make its middles.
type Building = (Day, Vec<u64>, Vec<u64>);

/// The row for the day of `at`, when that day is in the window.
fn row_of<'a>(
    by_day: &'a mut BTreeMap<String, Building>,
    first: &str,
    at: u64,
) -> Option<&'a mut Building> {
    let d = day(at);
    if d.as_str() < first {
        return None;
    }
    Some(by_day.entry(d.clone()).or_insert_with(|| {
        let row = Day {
            day: d,
            ..Day::default()
        };
        (row, Vec::new(), Vec::new())
    }))
}

/// The days of the window with a check or a run, newest first. `checks` holds each local
/// check's start and seconds. Without one test workflow no push is green or red.
fn days(runs: &[CiRun], test: Option<&str>, checks: &[(u64, u64)], now: u64) -> Vec<Day> {
    let first = day(now.saturating_sub((DAYS - 1) * 86_400));
    let mut by_day = BTreeMap::new();
    for &(at, seconds) in checks {
        if let Some((_, _, times)) = row_of(&mut by_day, &first, at) {
            times.push(seconds);
        }
    }
    for r in runs {
        let Some((row, waits, _)) = row_of(&mut by_day, &first, r.created) else {
            continue;
        };
        if !r.conclusion.is_empty() {
            row.ci_seconds += r.updated.saturating_sub(r.started);
        }
        if r.event != "push" || test != Some(r.workflow.as_str()) {
            continue;
        }
        match r.conclusion.as_str() {
            "success" => {
                row.green += 1;
                waits.push(r.updated.saturating_sub(r.created));
            }
            "failure" | "timed_out" | "startup_failure" => row.red += 1,
            _ => {}
        }
    }
    by_day
        .into_values()
        .rev()
        .map(|(mut row, waits, times)| {
            row.to_green = middle(waits);
            row.check = middle(times);
            row
        })
        .collect()
}

/// The lower middle value.
fn middle(mut values: Vec<u64>) -> Option<u64> {
    values.sort_unstable();
    values.get(values.len().saturating_sub(1) / 2).copied()
}

/// A repository's heading, then its table. When CI could not be read, its columns show `-`.
fn render(repo: &str, tests: &[String], ci_error: Option<&str>, days: &[Day]) -> String {
    let repo = one_line(repo);
    let names: Vec<String> = tests.iter().map(|t| one_line(t)).collect();
    let mut out = match (ci_error, names.as_slice()) {
        (Some(e), _) => format!("{repo} · cannot read CI: {}\n", one_line(e)),
        (None, [one]) => format!("{repo} · test workflow {one}\n"),
        (None, []) => format!("{repo} · no test workflow: green and red not counted\n"),
        (None, many) => format!(
            "{repo} · {} test workflows ({}): green and red not counted\n",
            many.len(),
            many.join(", ")
        ),
    };
    if days.is_empty() {
        if ci_error.is_none() {
            out.push_str(&format!("  no CI runs or checks in the last {DAYS} days\n"));
        }
        return out;
    }
    let cells = |day: &str, check: &str, green: &str, red: &str, ci: &str, wait: &str| {
        format!("  {day:<10}  {check:>7}  {green:>5}  {red:>3}  {ci:>6}  {wait}\n")
    };
    out.push_str(&cells("DAY", "CHECK", "GREEN", "RED", "CI MIN", "TO GREEN"));
    let counted = ci_error.is_none() && names.len() == 1;
    for d in days {
        let count = |n: usize| if counted { n.to_string() } else { "-".into() };
        let ci = match ci_error {
            None => ((d.ci_seconds + 30) / 60).to_string(),
            Some(_) => "-".into(),
        };
        out.push_str(&cells(
            &d.day,
            &minutes(d.check),
            &count(d.green),
            &count(d.red),
            &ci,
            &minutes(d.to_green),
        ));
    }
    out
}

/// Seconds as `3m 07s`, or `-`.
fn minutes(seconds: Option<u64>) -> String {
    seconds.map_or_else(|| "-".into(), |s| format!("{}m {:02}s", s / 60, s % 60))
}

/// The UTC day of a time, as `YYYY-MM-DD`.
fn day(secs: u64) -> String {
    let mut stamp = rfc3339(secs);
    stamp.truncate(10);
    stamp
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_model::seconds;

    fn run(workflow: &str, event: &str, conclusion: &str, at: &str, secs: u64) -> CiRun {
        let created = seconds(at).expect("a time");
        CiRun {
            workflow: workflow.into(),
            event: event.into(),
            conclusion: conclusion.into(),
            created,
            started: created + 5,
            updated: created + secs,
        }
    }

    fn fixture() -> Vec<CiRun> {
        vec![
            run("check", "push", "success", "2026-12-21T22:00:00Z", 100),
            run("preview", "push", "success", "2026-12-21T22:00:00Z", 65),
            run("check", "push", "failure", "2026-12-21T21:30:00Z", 95),
            run("check", "push", "success", "2026-12-21T21:00:00Z", 185),
            run("check", "push", "cancelled", "2026-12-21T20:00:00Z", 35),
            run("check", "schedule", "success", "2026-12-21T06:00:00Z", 65),
            run("check", "push", "", "2026-12-21T22:59:00Z", 20),
            run("preview", "schedule", "success", "2026-12-19T06:00:00Z", 65),
            run("check", "push", "success", "2026-12-14T23:59:59Z", 65),
        ]
    }

    /// Three checks on the 21st, one on the 20th, which had no CI, and one too old.
    fn checks() -> Vec<(u64, u64)> {
        [
            ("2026-12-21T10:00:00Z", 200),
            ("2026-12-21T11:00:00Z", 180),
            ("2026-12-21T12:00:00Z", 190),
            ("2026-12-20T09:00:00Z", 41),
            ("2026-12-14T09:00:00Z", 999),
        ]
        .iter()
        .map(|&(at, secs)| (seconds(at).expect("a time"), secs))
        .collect()
    }

    #[test]
    fn a_day_counts_pushes_by_the_test_workflow_and_a_day_with_neither_has_no_row() {
        let now = seconds("2026-12-21T23:00:00Z").unwrap();
        let today = Day {
            day: "2026-12-21".into(),
            // The middle of 180, 190 and 200.
            check: Some(190),
            green: 2,
            red: 1,
            // Every finished run: 95 + 60 + 90 + 180 + 30 + 60, not the one still running.
            ci_seconds: 515,
            // The lower middle of 100 and 185.
            to_green: Some(100),
        };
        let checks_only = Day {
            day: "2026-12-20".into(),
            check: Some(41),
            ..Day::default()
        };
        let ci_only = Day {
            day: "2026-12-19".into(),
            ci_seconds: 60,
            ..Day::default()
        };
        let found = days(&fixture(), Some("check"), &checks(), now);
        assert_eq!(
            found,
            [today, checks_only, ci_only],
            "nothing before the 15th"
        );
        let none = days(&fixture(), None, &[], now);
        assert_eq!(
            (
                none[0].green,
                none[0].red,
                none[0].ci_seconds,
                none[0].check
            ),
            (0, 0, 515, None)
        );
        assert_eq!(none.len(), 2, "without checks the 20th has no row");
    }

    #[test]
    fn a_table_per_repository_and_dashes_for_what_was_not_read() {
        let now = seconds("2026-12-21T23:00:00Z").unwrap();
        let header = "  DAY           CHECK  GREEN  RED  CI MIN  TO GREEN\n";
        let all = days(&fixture(), Some("check"), &checks(), now);
        assert_eq!(
            render("agora", &["check".into()], None, &all),
            format!(
                "agora · test workflow check\n{header}\
                 \x20 2026-12-21   3m 10s      2    1       9  1m 40s\n\
                 \x20 2026-12-20   0m 41s      0    0       0  -\n\
                 \x20 2026-12-19        -      0    0       1  -\n"
            )
        );
        let two = ["CI".to_string(), "Rust".to_string()];
        let found = days(&fixture(), None, &checks(), now);
        let text = render("x\u{1b}", &two, None, &found);
        assert!(
            text.starts_with(&format!(
                "x\\u{{1b}} · 2 test workflows (CI, Rust): green and red not counted\n{header}\
                 \x20 2026-12-21   3m 10s      -    -       9  -\n"
            )),
            "{text}"
        );
        let local = days(&[], Some("check"), &checks(), now);
        assert_eq!(
            render("june", &["check".into()], Some("gh: not logged in"), &local),
            format!(
                "june · cannot read CI: gh: not logged in\n{header}\
                 \x20 2026-12-21   3m 10s      -    -       -  -\n\
                 \x20 2026-12-20   0m 41s      -    -       -  -\n"
            )
        );
        assert_eq!(
            render("june", &[], Some("gh: not logged in"), &[]),
            "june · cannot read CI: gh: not logged in\n"
        );
        assert_eq!(
            render("font", &[], None, &[]),
            "font · no test workflow: green and red not counted\n\
             \x20 no CI runs or checks in the last 7 days\n"
        );
    }
}
