//! `agora speed` in rows: local checks and CI per UTC day. A push is green or red by its run
//! of the one test workflow; a day with neither a run nor a check has no row.

use agora_model::rfc3339;
use agora_source::ci::CiRun;
use std::collections::BTreeMap;

/// The days shown, today included.
pub const DAYS: u64 = 7;

/// One day of checks and CI in one repository.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Day {
    /// The UTC day, as `YYYY-MM-DD`.
    pub day: String,
    /// The middle local check, in seconds.
    pub check: Option<u64>,
    /// Pushes the test workflow passed.
    pub green: usize,
    /// Pushes the test workflow failed.
    pub red: usize,
    /// Wall seconds of every finished run.
    pub ci_seconds: u64,
    /// The middle wait from a push to its green test run, in seconds.
    pub to_green: Option<u64>,
    /// The middle wait from a push to its published site, in seconds.
    pub live: Option<u64>,
}

/// A day's row with the times that make its middles.
#[derive(Default)]
struct Building {
    row: Day,
    checks: Vec<u64>,
    greens: Vec<u64>,
    lives: Vec<u64>,
}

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
        Building {
            row,
            ..Building::default()
        }
    }))
}

/// The days of the window with a check or a run, newest first. `checks` holds each local
/// check's start and seconds. Without one test workflow no push is green or red. A push is live
/// when a workflow in `deploys` first ends green on its commit.
pub fn days(
    runs: &[CiRun],
    test: Option<&str>,
    deploys: &[String],
    checks: &[(u64, u64)],
    now: u64,
) -> Vec<Day> {
    let first = day(now.saturating_sub((DAYS - 1) * 86_400));
    let mut by_day = BTreeMap::new();
    for &(at, seconds) in checks {
        if let Some(b) = row_of(&mut by_day, &first, at) {
            b.checks.push(seconds);
        }
    }
    for (pushed, live) in published(runs, deploys) {
        if let Some(b) = row_of(&mut by_day, &first, pushed) {
            b.lives.push(live - pushed);
        }
    }
    for r in runs {
        let Some(Building { row, greens, .. }) = row_of(&mut by_day, &first, r.created) else {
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
                greens.push(r.updated.saturating_sub(r.created));
            }
            "failure" | "timed_out" | "startup_failure" => row.red += 1,
            _ => {}
        }
    }
    by_day
        .into_values()
        .rev()
        .map(|b| Day {
            check: middle(b.checks),
            to_green: middle(b.greens),
            live: middle(b.lives),
            ..b.row
        })
        .collect()
}

/// Each commit that a push brought and a deploy published: when it was pushed, and when the first
/// green deploy on it ended. A deploy may be started by the push or by the run it waited for.
fn published(runs: &[CiRun], deploys: &[String]) -> Vec<(u64, u64)> {
    let mut pushed: BTreeMap<&str, u64> = BTreeMap::new();
    let mut live: BTreeMap<&str, u64> = BTreeMap::new();
    for r in runs.iter().filter(|r| !r.commit.is_empty()) {
        let first = |map: &mut BTreeMap<_, _>, at: u64| {
            let known = map.entry(r.commit.as_str()).or_insert(at);
            *known = at.min(*known);
        };
        if r.event == "push" {
            first(&mut pushed, r.created);
        }
        let started = matches!(r.event.as_str(), "push" | "workflow_run");
        if started && r.conclusion == "success" && deploys.contains(&r.workflow) {
            first(&mut live, r.updated);
        }
    }
    live.into_iter()
        .filter_map(|(commit, end)| Some((*pushed.get(commit)?, end)))
        .filter(|(start, end)| start <= end)
        .collect()
}

/// The lower middle value.
fn middle(mut values: Vec<u64>) -> Option<u64> {
    values.sort_unstable();
    values.get(values.len().saturating_sub(1) / 2).copied()
}

/// The UTC day of a time, as `YYYY-MM-DD`.
pub fn day(secs: u64) -> String {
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
            ..CiRun::default()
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
            live: None,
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
        let found = days(&fixture(), Some("check"), &[], &checks(), now);
        assert_eq!(
            found,
            [today, checks_only, ci_only],
            "nothing before the 15th"
        );
        let none = days(&fixture(), None, &[], &[], now);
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
    fn a_push_is_live_when_the_first_green_deploy_on_its_commit_ends() {
        let on =
            |commit: &str, workflow: &str, event: &str, end: &str, at: &str, secs: u64| CiRun {
                commit: commit.into(),
                ..run(workflow, event, end, at, secs)
            };
        let runs = [
            // The site waits for the check, and is published once more by hand later.
            on("a", "check", "push", "success", "2026-12-21T10:00:00Z", 200),
            on(
                "a",
                "site",
                "workflow_run",
                "success",
                "2026-12-21T10:03:20Z",
                30,
            ),
            on(
                "a",
                "site",
                "workflow_run",
                "success",
                "2026-12-21T12:00:00Z",
                30,
            ),
            // Red, then a run by hand: never live by its push.
            on("b", "check", "push", "success", "2026-12-21T11:00:00Z", 100),
            on(
                "b",
                "site",
                "workflow_run",
                "failure",
                "2026-12-21T11:02:00Z",
                30,
            ),
            on(
                "b",
                "site",
                "workflow_dispatch",
                "success",
                "2026-12-21T11:09:00Z",
                30,
            ),
            // Pushed before midnight, live after it: it counts for the day of the push.
            on("c", "site", "push", "success", "2026-12-20T23:59:00Z", 400),
            on("", "site", "push", "success", "2026-12-20T09:00:00Z", 5),
        ];
        let now = seconds("2026-12-21T23:00:00Z").unwrap();
        let found = days(&runs, Some("check"), &["site".into()], &[], now);
        let live: Vec<_> = found.iter().map(|d| (d.day.as_str(), d.live)).collect();
        assert_eq!(live, [("2026-12-21", Some(230)), ("2026-12-20", Some(400))]);
    }
}
