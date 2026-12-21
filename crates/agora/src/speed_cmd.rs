//! `agora speed`: CI per repository and day, read through `gh` only when asked.
//!
//! A push is green or red by its run of the test workflow, the one workflow that runs the
//! tests on a push (`practice::test_workflows`). Days are UTC days; a day with no run has no
//! row.

use crate::cli::Args;
use crate::practice::{one_line, test_workflows, workflows};
use crate::{Failure, Outcome, Setup, check_cmd, now, write_out};
use agora_model::rfc3339;
use agora_source::ci::{CiRun, runs};
use std::process::ExitCode;

/// The days shown, today included.
const DAYS: u64 = 7;

/// One day of CI in one repository.
#[derive(Debug, PartialEq, Eq)]
struct Day {
    day: String,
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
    // Each read waits on the network for seconds, so the repositories are read at once.
    let read: Vec<_> = std::thread::scope(|scope| {
        let handles: Vec<_> = chosen
            .iter()
            .map(|repo| scope.spawn(|| runs(&repo.path, &since).map_err(|e| e.to_string())))
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_else(|_| Err("the read stopped".into())))
            .collect()
    });
    let mut failed = false;
    for (repo, found) in chosen.into_iter().zip(read) {
        let tests = test_workflows(&workflows(&repo.path));
        failed |= found.is_err();
        let test = match tests.as_slice() {
            [one] => Some(one.as_str()),
            _ => None,
        };
        let found = found.map(|runs| days(&runs, test, now));
        out.push_str(&render(&repo.name, &tests, found));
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
const LEGEND: &str = "green, red: pushes the test workflow passed or failed · CI min: wall \
minutes of every finished run · to green: the middle wait from a push to green\n";

/// The days of the window that had runs, newest first. Without one test workflow no push
/// is green or red.
fn days(runs: &[CiRun], test: Option<&str>, now: u64) -> Vec<Day> {
    let first = day(now.saturating_sub((DAYS - 1) * 86_400));
    let mut by_day: std::collections::BTreeMap<String, (Day, Vec<u64>)> = Default::default();
    for r in runs {
        let d = day(r.created);
        if d < first {
            continue;
        }
        let (row, waits) = by_day.entry(d.clone()).or_insert_with(|| {
            let row = Day {
                day: d,
                green: 0,
                red: 0,
                ci_seconds: 0,
                to_green: None,
            };
            (row, Vec::new())
        });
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
        .map(|(mut row, mut waits)| {
            waits.sort_unstable();
            row.to_green = waits.get(waits.len().saturating_sub(1) / 2).copied();
            row
        })
        .collect()
}

/// A repository's heading, then its table, or why it has none.
fn render(repo: &str, tests: &[String], found: Result<Vec<Day>, String>) -> String {
    let repo = one_line(repo);
    let days = match found {
        Ok(days) => days,
        Err(e) => return format!("{repo} · cannot read CI: {}\n", one_line(&e)),
    };
    let names: Vec<String> = tests.iter().map(|t| one_line(t)).collect();
    let counted = names.len() == 1;
    let mut out = match names.as_slice() {
        [one] => format!("{repo} · test workflow {one}\n"),
        [] => format!("{repo} · no test workflow: green and red not counted\n"),
        many => format!(
            "{repo} · {} test workflows ({}): green and red not counted\n",
            many.len(),
            many.join(", ")
        ),
    };
    if days.is_empty() {
        out.push_str(&format!("  no CI runs in the last {DAYS} days\n"));
        return out;
    }
    out.push_str("  DAY         GREEN  RED  CI MIN  TO GREEN\n");
    for d in days {
        let count = |n: usize| if counted { n.to_string() } else { "-".into() };
        let wait = d
            .to_green
            .map_or_else(|| "-".into(), |s| format!("{}m {:02}s", s / 60, s % 60));
        out.push_str(&format!(
            "  {}  {:>5}  {:>3}  {:>6}  {wait}\n",
            d.day,
            count(d.green),
            count(d.red),
            (d.ci_seconds + 30) / 60
        ));
    }
    out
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

    #[test]
    fn a_day_counts_pushes_by_the_test_workflow_and_a_day_with_no_ci_has_no_row() {
        let now = seconds("2026-12-21T23:00:00Z").unwrap();
        let today = Day {
            day: "2026-12-21".into(),
            green: 2,
            red: 1,
            // Every finished run: 95 + 60 + 90 + 180 + 30 + 60, not the one still running.
            ci_seconds: 515,
            // The lower middle of 100 and 185.
            to_green: Some(100),
        };
        let quiet = Day {
            day: "2026-12-19".into(),
            green: 0,
            red: 0,
            ci_seconds: 60,
            to_green: None,
        };
        let found = days(&fixture(), Some("check"), now);
        assert_eq!(
            found,
            [today, quiet],
            "no 2026-12-20, nothing before the 15th"
        );
        let none = days(&fixture(), None, now);
        assert_eq!(
            (none[0].green, none[0].red, none[0].ci_seconds),
            (0, 0, 515)
        );
    }

    #[test]
    fn a_table_per_repository_or_one_line_why_not() {
        let now = seconds("2026-12-21T23:00:00Z").unwrap();
        let found = Ok(days(&fixture(), Some("check"), now));
        assert_eq!(
            render("agora", &["check".into()], found),
            "agora · test workflow check\n\
             \x20 DAY         GREEN  RED  CI MIN  TO GREEN\n\
             \x20 2026-12-21      2    1       9  1m 40s\n\
             \x20 2026-12-19      0    0       1  -\n"
        );
        let two = ["CI".to_string(), "Rust".to_string()];
        let found = Ok(days(&fixture(), None, now));
        assert_eq!(
            render("x\u{1b}", &two, found),
            "x\\u{1b} · 2 test workflows (CI, Rust): green and red not counted\n\
             \x20 DAY         GREEN  RED  CI MIN  TO GREEN\n\
             \x20 2026-12-21      -    -       9  -\n\
             \x20 2026-12-19      -    -       1  -\n"
        );
        assert_eq!(
            render("font", &[], Ok(Vec::new())),
            "font · no test workflow: green and red not counted\n\
             \x20 no CI runs in the last 7 days\n"
        );
        assert_eq!(
            render("june", &["check".into()], Err("gh: not logged in".into())),
            "june · cannot read CI: gh: not logged in\n"
        );
    }
}
