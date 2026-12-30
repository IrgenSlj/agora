//! What the last CI runs say, for `agora health`: each workflow by what started it, since a
//! timed run on every system can be red while each push is green (June, 2026-12-23, eleven hours).

use agora_source::ci::{CiJobs, CiRun};
use std::cmp::Reverse;
use std::collections::BTreeMap;

/// A workflow that has not run for this long says nothing of today: it may be gone.
const OLD: u64 = 14 * 86_400;

/// How many runs of one workflow that did not pass are looked at more closely.
const LOOK: usize = 3;

/// A workflow and what starts it, by its last run that told something.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Last {
    /// The workflow's name.
    pub workflow: String,
    /// What started it: `push`, `schedule`, `workflow_dispatch`…
    pub event: String,
    /// The run's number on GitHub.
    pub id: u64,
    /// When it ended, in seconds since 1970.
    pub at: u64,
    /// What it said.
    pub said: Said,
    /// When the last green one ended, if one was read.
    pub green: Option<u64>,
}

/// What the last run of a workflow said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    /// It passed, or a later run of the same jobs did.
    Green,
    /// It failed, as so many runs in a row have.
    Red(usize),
    /// Nothing: it was cancelled and no newer run took its place, so someone stopped it or it
    /// reached its time limit, as a run that hangs does.
    Cancelled,
    /// Nothing: GitHub had no computer free for it.
    NoMachine,
}

/// The runs of each workflow and start, newest first, without those that never say anything.
fn groups(runs: &[CiRun]) -> BTreeMap<(&str, &str), Vec<&CiRun>> {
    let mut groups: BTreeMap<(&str, &str), Vec<&CiRun>> = BTreeMap::new();
    for run in runs {
        if !matches!(&*run.conclusion, "skipped" | "neutral") {
            let key = (&*run.workflow, &*run.event);
            groups.entry(key).or_default().push(run);
        }
    }
    for runs in groups.values_mut() {
        runs.sort_by_key(|run| Reverse((run.created, run.id)));
        // One with a newer run beside it was cancelled for that one.
        let newest = runs[0].id;
        runs.retain(|run| match &*run.conclusion {
            "" => false,
            "cancelled" => run.id == newest,
            _ => true,
        });
    }
    groups.retain(|_, runs| !runs.is_empty());
    groups
}

fn is_green(run: &CiRun) -> bool {
    run.conclusion == "success"
}

/// The newest green run of a workflow, whatever started it, when it began after `run`.
fn later<'a>(runs: &'a [CiRun], run: &CiRun) -> Option<&'a CiRun> {
    let same = |r: &&CiRun| r.workflow == run.workflow && r.created > run.created;
    let green = runs.iter().filter(same).filter(|r| is_green(r));
    green.max_by_key(|r| (r.created, r.id))
}

/// The runs whose jobs [`last_runs`] asks for: of each workflow and start, the first few that did
/// not pass since the last green one, and a later green run that something else started.
pub fn unclear(runs: &[CiRun]) -> Vec<u64> {
    let mut out = Vec::new();
    for group in groups(runs).values() {
        let bad = group.iter().take_while(|run| !is_green(run)).take(LOOK);
        out.extend(bad.map(|run| run.id));
        if !is_green(group[0]) {
            out.extend(later(runs, group[0]).map(|run| run.id));
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// The last finished run of each workflow and start: red ones first, then those that said
/// nothing, then the newest. One that said nothing stands for its workflow only when the run
/// before it was green: a red one stays red until a run says otherwise.
pub fn last_runs(runs: &[CiRun], jobs: &CiJobs, now: u64) -> Vec<Last> {
    let bad = |run: &CiRun| {
        let jobs = jobs.get(&run.id).map_or(&[][..], Vec::as_slice);
        let good = |end: &str| matches!(end, "success" | "skipped" | "neutral");
        jobs.iter().filter(move |job| !good(&job.conclusion))
    };
    // The jobs that ended it badly waited for a computer until GitHub gave up.
    let no_machine = |run: &CiRun| {
        bad(run).next().is_some() && bad(run).all(|job| job.conclusion == "cancelled" && !job.began)
    };
    // A later run passed each job that this one did not.
    let settled = |run: &CiRun| {
        let green = later(runs, run)?;
        let passed = jobs.get(&green.id)?;
        let mut names = bad(run).map(|job| &job.name).peekable();
        names.peek()?;
        let passes = |name: &String| {
            passed
                .iter()
                .any(|p| p.name == *name && p.conclusion == "success")
        };
        names.all(passes).then_some(green)
    };
    let mut out = Vec::new();
    for ((workflow, event), runs) in groups(runs) {
        if runs[0].updated + OLD < now {
            continue;
        }
        let told = || {
            let told = |run: &&CiRun| run.conclusion != "cancelled" && !no_machine(run);
            runs.iter().copied().filter(told)
        };
        let red = told().take_while(|run| !is_green(run)).count();
        let (last, said) = match told().next() {
            Some(last) if red > 0 => (last, Said::Red(red)),
            _ if runs[0].conclusion == "cancelled" => (runs[0], Said::Cancelled),
            _ if no_machine(runs[0]) => (runs[0], Said::NoMachine),
            _ => (runs[0], Said::Green),
        };
        let (last, said, green) = match settled(last) {
            Some(green) => (green, Said::Green, Some(green)),
            None => (last, said, runs.iter().copied().find(|run| is_green(run))),
        };
        out.push(Last {
            workflow: workflow.into(),
            event: event.into(),
            id: last.id,
            at: last.updated,
            said,
            green: green.map(|run| run.updated),
        });
    }
    out.sort_by_key(|last| {
        let place = match last.said {
            Said::Red(_) => 0,
            Said::Cancelled | Said::NoMachine => 1,
            Said::Green => 2,
        };
        (place, Reverse(last.at))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_source::ci::CiJob;

    fn run(workflow: &str, event: &str, conclusion: &str, hour: u64) -> CiRun {
        CiRun {
            workflow: workflow.into(),
            event: event.into(),
            conclusion: conclusion.into(),
            created: hour * 3600,
            started: hour * 3600,
            updated: hour * 3600 + 60,
            id: hour,
            ..CiRun::default()
        }
    }

    #[test]
    fn a_red_run_on_every_system_stands_first_though_later_pushes_are_green() {
        let runs = [
            run("check", "push", "success", 20),
            run("check", "workflow_dispatch", "", 19),
            run("check", "workflow_dispatch", "cancelled", 18),
            run("check", "workflow_dispatch", "failure", 12),
            run("check", "push", "failure", 11),
            run("check", "workflow_dispatch", "timed_out", 9),
            run("check", "workflow_dispatch", "success", 5),
            run("check", "workflow_dispatch", "failure", 4),
        ];
        let last = last_runs(&runs, &CiJobs::new(), 21 * 3600);
        assert_eq!(last.len(), 2);
        assert_eq!(last[0].event, "workflow_dispatch");
        assert_eq!((last[0].id, last[0].said), (12, Said::Red(2)));
        assert_eq!(last[0].green, Some(5 * 3600 + 60));
        assert_eq!(last[1].event, "push");
        assert_eq!((last[1].id, last[1].said), (20, Said::Green));
    }

    /// A job that hangs is stopped at its time limit, and GitHub calls the run cancelled.
    #[test]
    fn a_cancelled_run_counts_when_no_newer_one_took_its_place() {
        let mut runs = vec![
            run("check", "push", "cancelled", 9),
            run("check", "push", "success", 5),
        ];
        let said = |runs: &[CiRun]| {
            let last = last_runs(runs, &CiJobs::new(), 21 * 3600);
            assert_eq!(last.len(), 1);
            (last[0].id, last[0].said, last[0].green.is_some())
        };
        assert_eq!(said(&runs), (9, Said::Cancelled, true));
        runs.push(run("check", "push", "", 10));
        assert_eq!(said(&runs), (5, Said::Green, true), "a newer run goes on");
        runs[1].conclusion = "failure".into();
        runs.pop();
        assert_eq!(said(&runs), (5, Said::Red(1), false), "still red");
    }

    fn job(name: &str, conclusion: &str, began: bool) -> CiJob {
        CiJob {
            name: name.into(),
            conclusion: conclusion.into(),
            began,
        }
    }

    /// The phone's night run of 2026-12-24 was called a failure, and so was June's check of that
    /// morning: GitHub had no Mac free, and gave up after fifteen minutes.
    #[test]
    fn a_run_without_a_computer_is_neither_red_nor_green() {
        let waited = || {
            vec![
                job("linux", "success", true),
                job("mac", "cancelled", false),
            ]
        };
        let runs = [
            run("phone", "schedule", "failure", 20),
            run("phone", "schedule", "success", 9),
            run("night", "schedule", "failure", 7),
            run("day", "push", "success", 21),
        ];
        let jobs = CiJobs::from([
            (20, waited()),
            (
                7,
                vec![job("mac", "cancelled", true), job("web", "failure", true)],
            ),
        ]);
        assert_eq!(unclear(&runs), [7, 20]);
        let last = last_runs(&runs, &jobs, 22 * 3600);
        let said: Vec<_> = last.iter().map(|l| (&*l.workflow, l.said)).collect();
        assert_eq!(
            said,
            [
                ("night", Said::Red(1)),
                ("phone", Said::NoMachine),
                ("day", Said::Green)
            ]
        );
        let runs = [20, 9, 8, 7].map(|hour| run("phone", "schedule", "failure", hour));
        assert_eq!(unclear(&runs), [8, 9, 20], "the first three");
        let jobs = CiJobs::from([(20, waited()), (8, waited())]);
        let last = last_runs(&runs, &jobs, 21 * 3600);
        assert_eq!((last[0].id, last[0].said), (9, Said::Red(2)));
    }

    /// Agora's preview of 2026-12-24 was red on its timer, and green by hand three hours later.
    #[test]
    fn a_red_run_is_settled_by_a_later_one_that_passed_the_same_jobs() {
        let runs = [
            run("check", "schedule", "failure", 7),
            run("check", "push", "success", 9),
            run("check", "push", "success", 5),
        ];
        assert_eq!(unclear(&runs), [7, 9]);
        let red = vec![job("linux", "success", true), job("mac", "failure", true)];
        let said = |jobs: CiJobs| {
            let last = last_runs(&runs, &jobs, 21 * 3600);
            let timed = last.into_iter().find(|l| l.event == "schedule");
            timed.map(|l| (l.id, l.said)).expect("a timed run")
        };
        let linux = vec![job("linux", "success", true)];
        let both = vec![job("mac", "success", true), job("linux", "success", true)];
        let jobs = |green: &Vec<CiJob>| CiJobs::from([(7, red.clone()), (9, green.clone())]);
        assert_eq!(said(jobs(&both)), (9, Said::Green));
        assert_eq!(
            said(jobs(&linux)),
            (7, Said::Red(1)),
            "no push runs the Mac"
        );
        let no_jobs = CiJobs::from([(7, Vec::new()), (9, both)]);
        assert_eq!(
            said(no_jobs),
            (7, Said::Red(1)),
            "a fault in the workflow file"
        );
    }

    #[test]
    fn a_workflow_that_has_not_run_for_two_weeks_is_left_out() {
        let runs = [
            run("gone", "push", "failure", 1),
            run("new", "push", "failure", 400),
        ];
        let last = last_runs(&runs, &CiJobs::new(), 401 * 3600);
        assert_eq!(last.len(), 1);
        assert_eq!((&*last[0].workflow, last[0].green), ("new", None));
    }
}
