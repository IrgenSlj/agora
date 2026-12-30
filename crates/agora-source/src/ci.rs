//! Reads a repository's CI runs through the `gh` program, only when a command asks: scans
//! and the log never read the network.

use crate::SourceError;
use crate::remote::address;
use crate::start::{Ran, ask, failed, run, run_within};
use agora_model::agora_json::{self, Value};
use agora_model::seconds;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

/// One CI run, its times in seconds since 1970.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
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
    /// The commit it ran on; empty when a read did not say.
    pub commit: String,
    /// Its number on GitHub, for `gh run view`; 0 when a read did not ask for it.
    pub id: u64,
}

/// One job of a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CiJob {
    /// Its name, with the system it ran on when there are several.
    pub name: String,
    /// How it ended; empty while it runs.
    pub conclusion: String,
    /// It got a computer and took a step. GitHub cancels one that waited too long for a computer.
    pub began: bool,
}

/// The jobs of some runs, by the run's number.
pub type CiJobs = BTreeMap<u64, Vec<CiJob>>;

/// What each run says of itself.
const FIELDS: &str = "workflowName,event,status,conclusion,createdAt,startedAt,updatedAt,headSha";

/// The most runs one read returns; more than a week of steady pushing.
const MOST: &str = "1000";

/// The runs created on `since_day` (`YYYY-MM-DD`, UTC) or later, newest first.
pub fn runs(dir: &Path, since_day: &str) -> Result<Vec<CiRun>, SourceError> {
    let created = format!(">={since_day}");
    let list = ["run", "list", "--limit", MOST, "--created", &created];
    let ran = run("gh", &[&list[..], &["--json", FIELDS]].concat(), dir)?;
    parse(told(&ran)?).map_err(SourceError::Parse)
}

/// What starts a run on the main branch, each asked for on its own: a busy day of pushes would
/// push the nightly runs off one shared list, and one long list takes many seconds.
const STARTS: [&str; 4] = ["push", "schedule", "workflow_dispatch", "workflow_run"];

/// How long the newest runs may take; they come in about two seconds.
const LIMIT: Duration = Duration::from_secs(8);

/// The repository's address on GitHub, for `--repo`: in a copy of another's repository `gh` would
/// answer for the other's. `None` when it has none.
fn origin(dir: &Path) -> Result<Option<String>, SourceError> {
    if !dir.join(".git").exists() {
        return Ok(None);
    }
    let origin = ask(dir, &["config", "--get", "remote.origin.url"])?;
    Ok(address(&origin.stdout).filter(|a| a.starts_with("github.com/")))
}

/// The newest runs on the main branch, up to a hundred for each thing that starts one. `None`
/// when the repository has no address on GitHub, and nothing is asked then.
pub fn latest(dir: &Path) -> Result<Option<Vec<CiRun>>, SourceError> {
    let Some(origin) = origin(dir)? else {
        return Ok(None);
    };
    let head = ask(dir, &["symbolic-ref", "refs/remotes/origin/HEAD"])?;
    let branch = head.stdout.trim().strip_prefix("refs/remotes/origin/");
    let branch = branch.unwrap_or("main");
    let fields = format!("{FIELDS},databaseId");
    let lists = side_by_side(&STARTS, |start| {
        let list = [
            "run", "list", "--limit", "100", "--branch", branch, "--event", start,
        ];
        let args = [&list[..], &["--json", &fields, "--repo", &origin]].concat();
        let ran = run_within("gh", &args, dir, LIMIT)?;
        parse(told(&ran)?).map_err(SourceError::Parse)
    })?;
    Ok(Some(lists.concat()))
}

/// The jobs of the runs `ids`, for the few whose own word is not enough.
pub fn jobs(dir: &Path, ids: &[u64]) -> Result<CiJobs, SourceError> {
    let Some(origin) = origin(dir)?.filter(|_| !ids.is_empty()) else {
        return Ok(CiJobs::new());
    };
    let read = side_by_side(ids, |id| {
        let id = id.to_string();
        let args = ["run", "view", &id, "--json", "jobs", "--repo", &origin];
        let ran = run_within("gh", &args, dir, LIMIT)?;
        parse_jobs(told(&ran)?).map_err(SourceError::Parse)
    })?;
    Ok(ids.iter().copied().zip(read).collect())
}

/// The answer to each question, all asked at once, or the first error.
fn side_by_side<Q: Sync, A: Send>(
    questions: &[Q],
    ask: impl Fn(&Q) -> Result<A, SourceError> + Sync,
) -> Result<Vec<A>, SourceError> {
    std::thread::scope(|scope| {
        let ask = &ask;
        let asked = questions.iter().map(|q| scope.spawn(move || ask(q)));
        let asked: Vec<_> = asked.collect();
        let done = asked.into_iter();
        done.map(|thread| thread.join().expect("a read does not panic"))
            .collect()
    })
}

/// What a program printed, or the error it ended with.
fn told(ran: &Ran) -> Result<&str, SourceError> {
    if !ran.ok {
        return Err(failed("gh", ran));
    }
    Ok(&ran.stdout)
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
        commit: text("headSha").unwrap_or("").into(),
        id: v.get("databaseId").and_then(Value::as_u64).unwrap_or(0),
    })
}

/// The jobs in `gh run view --json jobs` output.
pub fn parse_jobs(text: &str) -> Result<Vec<CiJob>, String> {
    let value = agora_json::parse(text).map_err(|e| format!("gh run view: {e}"))?;
    let jobs = value.get("jobs").and_then(Value::as_array);
    let one = |job: &Value| {
        let text = |key| job.get(key).and_then(Value::as_str);
        let steps = job.get("steps").and_then(Value::as_array);
        Some(CiJob {
            name: text("name")?.into(),
            conclusion: text("conclusion")?.into(),
            began: !steps?.is_empty(),
        })
    };
    let jobs = jobs.and_then(|jobs| jobs.iter().map(one).collect());
    jobs.ok_or("gh run view: a job without a name, an end or steps".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_list_reads_into_runs_and_a_running_one_has_no_conclusion() {
        let text = r#"[
          {"workflowName":"check","event":"push","status":"completed","conclusion":"success","databaseId":7,"headSha":"c0de",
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
                commit: "c0de".into(),
                id: 7,
            }
        );
        assert_eq!(runs[1].conclusion, "");
        let queued = text.replace("2026-12-21T22:28:11Z", "0001-01-01T00:00:00Z");
        assert_eq!(parse(&queued).expect("parses")[1].started, 1_797_892_089);
        assert_eq!(runs.len(), 2);
        assert!(parse("{}").is_err());
        assert!(parse(r#"[{"workflowName":"x"}]"#).is_err());
    }

    #[test]
    fn a_job_that_got_no_computer_has_no_steps() {
        let text = r#"{"jobs":[
          {"name":"rust (ubuntu)","conclusion":"success","steps":[{"name":"Set up job"}]},
          {"name":"rust (macos)","conclusion":"cancelled","steps":[]}]}"#;
        let jobs = parse_jobs(text).expect("parses");
        let said: Vec<_> = jobs.iter().map(|j| (&*j.conclusion, j.began)).collect();
        assert_eq!(said, [("success", true), ("cancelled", false)]);
        assert_eq!(jobs[1].name, "rust (macos)");
        assert!(parse_jobs("{}").is_err());
        assert!(parse_jobs(r#"{"jobs":[{"name":"x"}]}"#).is_err());
    }
}
