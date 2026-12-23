//! Reads a repository's CI runs through the `gh` program, only when a command asks: scans
//! and the log never read the network.

use crate::SourceError;
use crate::start::{failed, run};
use agora_model::agora_json::{self, Value};
use agora_model::seconds;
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

#[cfg(test)]
mod tests {
    use super::*;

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
