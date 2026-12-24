//! `agora impact REPO/CRATE`: who a change to one crate reaches, and why.
//!
//! A crate gone from the map is walked in the newest log entry that held it.

use crate::cli::Args;
use crate::{Failure, Outcome, Scanned, Setup, print};
use agora_graph::Graph;
use agora_graph::impact::{Impact, State, impact, short, target};
use agora_log::Log;
use agora_model::NodeId;
use agora_term::{render_impact, render_impact_json};

pub(crate) fn check(args: &Args) -> Result<(), Failure> {
    if args.names.len() != 1 {
        return Err(Failure::Usage("impact takes one crate, REPO/CRATE".into()));
    }
    Ok(())
}

/// Both spellings end with the crate. Only a missing crate needs private history.
pub(crate) fn run(args: &Args, s: &Setup, scan: Scanned) -> Outcome {
    let word = args.names.last().expect("impact arguments checked");
    let id = target(&scan.graph, word).map_err(Failure::Error)?;
    let log = if scan.graph.node(&id).is_some() {
        None
    } else {
        let path = s.history.path(false).map_err(Failure::Error)?;
        Some(Log::open(&path).map_err(|e| Failure::Error(e.to_string()))?)
    };
    let found = read(&scan, &id, log.as_ref()).map_err(Failure::Error)?;
    print(&if args.json {
        render_impact_json(&found)
    } else {
        render_impact(&found)
    })
}

/// The report for a crate on the map, or for one the log still holds.
fn read(scan: &Scanned, id: &NodeId, log: Option<&Log>) -> Result<Impact, String> {
    let unread = scan
        .problems
        .iter()
        .filter(|p| p.source.is_none_or(|s| s == "cargo" || s == "remote"))
        .map(|p| p.repo.clone())
        .collect();
    let roots = &scan.roots;
    let now = State {
        graph: &scan.graph,
        facts: &scan.facts,
        roots,
    };
    let Some(log) = log else {
        return Ok(impact(now, None, id, unread));
    };
    let entry = log
        .last_held(&id.0, "cargo.")
        .ok_or_else(|| format!("{} is not on the map or in the log", short(id)))?;
    let facts = log
        .facts_at(entry)
        .ok_or_else(|| format!("the log has no entry {entry}"))?;
    let older = State {
        graph: &Graph::from_facts(&facts, roots),
        facts: &facts,
        roots,
    };
    Ok(impact(now, Some((entry, older)), id, unread))
}
