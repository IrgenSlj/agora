//! Reads a repository's CI runs through the `gh` program, only when a command asks: scans
//! and the log never read the network.

use crate::{SourceError, failed, run};
use agora_model::agora_json::{self, Value};
use std::path::Path;

/// One CI run, its times in seconds since 1970.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CiRun {
    /// The workflow's name, as its file gives it.
    pub workflow: String,
    /// What started it: `push`, `schedule`, `workflow_dispatch`…
    pub event: String,
    /// How it ended; empty while it runs.
    pub conclusion: String,
    /// When the push or the timer asked for it.
    pub created: u64,
    /// When it started running.
    pub started: u64,
    /// When it last changed: its end, once it has finished.
    pub updated: u64,
}

/// The most runs one read returns; more than a week of steady pushing.
const MOST: &str = "1000";

/// The runs created on `since_day` (`YYYY-MM-DD`, UTC) or later, newest first.
pub fn runs(dir: &Path, since_day: &str) -> Result<Vec<CiRun>, SourceError> {
    let created = format!(">={since_day}");
    let fields = "workflowName,event,status,conclusion,createdAt,startedAt,updatedAt";
    let args = [
        "run",
        "list",
        "--limit",
        MOST,
        "--created",
        &created,
        "--json",
        fields,
    ];
    let ran = run("gh", &args, dir)?;
    if !ran.ok {
        return Err(failed("gh", &ran));
    }
    parse(&ran.stdout).map_err(SourceError::Parse)
}

/// The runs in `gh run list --json` output.
pub fn parse(text: &str) -> Result<Vec<CiRun>, String> {
    let value = agora_json::parse(text).map_err(|e| format!("gh run list: {e}"))?;
    let list = value.as_array().ok_or("gh run list: not a list")?;
    list.iter().map(one).collect()
}

fn one(v: &Value) -> Result<CiRun, String> {
    let text = |key: &str| {
        v.get(key)
            .and_then(Value::as_str)
            .ok_or_else(|| format!("gh run list: a run without {key}"))
    };
    let time = |key: &str| {
        let stamp = text(key)?;
        seconds(stamp).ok_or_else(|| format!("gh run list: {key} {stamp:?} is not a time"))
    };
    let completed = text("status")? == "completed";
    let created = time("createdAt")?;
    Ok(CiRun {
        workflow: text("workflowName")?.into(),
        event: text("event")?.into(),
        conclusion: if completed { text("conclusion")? } else { "" }.into(),
        created,
        // A run still queued may carry no start time yet.
        started: time("startedAt").or_else(|e| if completed { Err(e) } else { Ok(created) })?,
        updated: time("updatedAt")?,
    })
}

/// Seconds since 1970 for a UTC time such as `2026-12-21T22:28:09Z`.
pub fn seconds(stamp: &str) -> Option<u64> {
    let b = stamp.as_bytes();
    let shape = b.len() == 20
        && [4, 7].iter().all(|&i| b[i] == b'-')
        && b[10] == b'T'
        && [13, 16].iter().all(|&i| b[i] == b':')
        && b[19] == b'Z';
    if !shape {
        return None;
    }
    let num = |from: usize, to: usize| stamp.get(from..to)?.parse::<u64>().ok();
    let (y, m, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (h, min, s) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    let month_ok = (1..=12).contains(&m) && (1..=days_in(y, m)).contains(&d);
    if y < 1970 || !month_ok || h > 23 || min > 59 || s > 60 {
        return None;
    }
    let days = (1970..y)
        .map(|y| if leap(y) { 366 } else { 365 })
        .sum::<u64>()
        + (1..m).map(|m| days_in(y, m)).sum::<u64>()
        + (d - 1);
    Some(days * 86_400 + h * 3_600 + min * 60 + s)
}

fn leap(y: u64) -> bool {
    y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400))
}

fn days_in(y: u64, m: u64) -> u64 {
    match m {
        2 if leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The UTC day of a time, as `YYYY-MM-DD`.
pub fn day(seconds: u64) -> String {
    let mut days = seconds / 86_400;
    let mut y = 1970;
    while days >= if leap(y) { 366 } else { 365 } {
        days -= if leap(y) { 366 } else { 365 };
        y += 1;
    }
    let mut m = 1;
    while days >= days_in(y, m) {
        days -= days_in(y, m);
        m += 1;
    }
    format!("{y:04}-{m:02}-{:02}", days + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_and_days_print_in_utc_across_a_leap_day() {
        assert_eq!(seconds("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(seconds("2026-12-21T22:28:09Z"), Some(1_797_892_089));
        assert_eq!(day(1_797_892_089), "2026-12-21");
        assert_eq!(day(0), "1970-01-01");
        let leap = seconds("2028-02-29T12:00:00Z").expect("a leap day");
        assert_eq!(day(leap), "2028-02-29");
        assert_eq!(day(leap + 86_400), "2028-03-01");
        assert_eq!(
            day(seconds("2026-12-31T23:59:59Z").unwrap() + 1),
            "2027-01-01"
        );
        for bad in [
            "",
            "2026-12-21",
            "2026-13-01T00:00:00Z",
            "2026-12-21T25:00:00Z",
            "x",
        ] {
            assert_eq!(seconds(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_run_list_reads_into_runs_and_a_running_one_has_no_conclusion() {
        let text = r#"[
          {"workflowName":"check","event":"push","status":"completed","conclusion":"success",
           "createdAt":"2026-12-21T22:28:09Z","startedAt":"2026-12-21T22:28:10Z",
           "updatedAt":"2026-12-21T22:29:49Z"},
          {"workflowName":"preview","event":"push","status":"in_progress","conclusion":"",
           "createdAt":"2026-12-21T22:28:09Z","startedAt":"2026-12-21T22:28:11Z",
           "updatedAt":"2026-12-21T22:28:30Z"}
        ]"#;
        let runs = parse(text).expect("parses");
        assert_eq!(
            runs[0],
            CiRun {
                workflow: "check".into(),
                event: "push".into(),
                conclusion: "success".into(),
                created: 1_797_892_089,
                started: 1_797_892_090,
                updated: 1_797_892_189,
            }
        );
        assert_eq!(runs[1].conclusion, "");
        let queued = text.replace("2026-12-21T22:28:11Z", "0001-01-01T00:00:00Z");
        assert_eq!(parse(&queued).expect("parses")[1].started, 1_797_892_089);
        assert_eq!(runs.len(), 2);
        assert!(parse("{}").is_err());
        assert!(parse(r#"[{"workflowName":"x"}]"#).is_err());
    }
}
