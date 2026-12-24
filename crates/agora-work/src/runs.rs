//! What the last CI runs say, for `agora health`: each workflow by what started it, since a
//! timed run on every system can be red while each push is green (June, 2026-12-23, eleven hours).

use agora_source::ci::CiRun;
use std::collections::BTreeMap;

/// A workflow that has not run for this long says nothing of today: it may be gone.
const OLD: u64 = 14 * 86_400;

/// A workflow and what starts it, by its last finished run.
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
    /// How many of its runs in a row are red, up to this one; 0 when it is green.
    pub red: usize,
    /// When the last green one ended, if one was read.
    pub green: Option<u64>,
}

/// The last finished run of each workflow and start, red ones first, then the newest. A run that
/// was cancelled or skipped says nothing, and one still going has not said it yet.
pub fn last_runs(runs: &[CiRun], now: u64) -> Vec<Last> {
    let mut groups: BTreeMap<(&str, &str), Vec<&CiRun>> = BTreeMap::new();
    for run in runs {
        if !matches!(&*run.conclusion, "" | "cancelled" | "skipped" | "neutral") {
            let key = (&*run.workflow, &*run.event);
            groups.entry(key).or_default().push(run);
        }
    }
    let mut out = Vec::new();
    for ((workflow, event), mut runs) in groups {
        runs.sort_by_key(|run| std::cmp::Reverse((run.created, run.id)));
        if runs[0].updated + OLD < now {
            continue;
        }
        let green = |run: &&CiRun| run.conclusion == "success";
        out.push(Last {
            workflow: workflow.into(),
            event: event.into(),
            id: runs[0].id,
            at: runs[0].updated,
            red: runs.iter().take_while(|run| !green(run)).count(),
            green: runs.iter().copied().find(green).map(|run| run.updated),
        });
    }
    out.sort_by_key(|last| (last.red == 0, std::cmp::Reverse(last.at)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(workflow: &str, event: &str, conclusion: &str, hour: u64) -> CiRun {
        CiRun {
            workflow: workflow.into(),
            event: event.into(),
            conclusion: conclusion.into(),
            created: hour * 3600,
            started: hour * 3600,
            updated: hour * 3600 + 60,
            id: hour,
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
        let last = last_runs(&runs, 21 * 3600);
        assert_eq!(last.len(), 2);
        assert_eq!(last[0].event, "workflow_dispatch");
        assert_eq!((last[0].id, last[0].red), (12, 2));
        assert_eq!(last[0].green, Some(5 * 3600 + 60));
        assert_eq!((&*last[1].event, last[1].id, last[1].red), ("push", 20, 0));
    }

    #[test]
    fn a_workflow_that_has_not_run_for_two_weeks_is_left_out() {
        let runs = [
            run("gone", "push", "failure", 1),
            run("new", "push", "failure", 400),
        ];
        let last = last_runs(&runs, 401 * 3600);
        assert_eq!(last.len(), 1);
        assert_eq!((&*last[0].workflow, last[0].green), ("new", None));
    }
}
