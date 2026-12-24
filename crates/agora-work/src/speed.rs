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
pub fn days(runs: &[CiRun], test: Option<&str>, checks: &[(u64, u64)], now: u64) -> Vec<Day> {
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
}
