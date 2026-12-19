//! Small, repeatable handoffs from a verified log. No scan or shared reader position.

use crate::{Failure, log_cmd, write_out};
use agora_check::{Floor, run_all};
use agora_graph::Graph;
use agora_log::Log;
use agora_model::{Level, NodeId};
use agora_source::RepoConfig;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::ExitCode;

const CAP: usize = 1500;

#[derive(Default)]
pub(crate) struct Options {
    pub since: Option<usize>,
    pub through: Option<usize>,
    pub full: bool,
}

// A fixed list of addresses. Never walk a lab, follow a link, or import text as instructions.
fn addresses(root: &Path) -> Vec<&'static str> {
    [
        "AGENTS.md",
        "PLAN.md",
        "lab/BOARD.md",
        "lab/research/INDEX.md",
        "lab/prompts/README.md",
        "lab/metrics/INDEX.md",
        "lab/modules/INDEX.md",
    ]
    .into_iter()
    .filter(|rel| {
        let mut path = root.to_path_buf();
        for part in rel.split('/') {
            path.push(part);
            let Ok(meta) = path.symlink_metadata() else {
                return false;
            };
            if meta.is_symlink() {
                return false;
            }
            if path == root.join(rel) {
                return meta.is_file();
            }
        }
        false
    })
    .collect()
}

fn providers(graph: &Graph, name: &str) -> BTreeSet<NodeId> {
    graph
        .crates_in(name)
        .into_iter()
        .flat_map(|n| graph.uses(&n.id))
        .filter(|id| id.repository() != Some(name))
        .cloned()
        .collect()
}

fn fit(header: String, rows: Vec<String>, since: usize, end: usize, full: bool) -> String {
    let mut out = header;
    for (i, row) in rows.iter().enumerate() {
        let rest = format!(
            "{} more · replay with --since {since} --through {end} --full\n",
            rows.len() - i
        );
        if !full && out.chars().count() + row.chars().count() + rest.chars().count() + 1 > CAP {
            out.push_str(&rest);
            break;
        }
        out.push_str(row);
        out.push('\n');
    }
    out
}

pub(crate) fn run(
    repos: &[RepoConfig],
    names: &[String],
    opt: &Options,
) -> Result<ExitCode, Failure> {
    let [name] = names else {
        return Err(Failure::Usage("brief needs one repository".into()));
    };
    let repo = repos
        .iter()
        .find(|r| r.name == *name)
        .ok_or_else(|| Failure::Usage("unknown brief repository".into()))?;
    let log = Log::open(&log_cmd::log_path(false).map_err(Failure::Error)?)
        .map_err(|e| Failure::Error(e.to_string()))?;
    let entries = log.entries();
    if entries.is_empty() {
        return Err(Failure::Error(
            "no private history yet. Run agora diff first".into(),
        ));
    }
    let end = opt.through.unwrap_or(entries.len());
    let since = opt.since.unwrap_or(end.saturating_sub(1));
    if since > end || end > entries.len() || end == 0 {
        return Err(Failure::Usage(
            "brief needs 0 <= since <= through and an existing end entry".into(),
        ));
    }
    let roots: Vec<_> = repos
        .iter()
        .map(|r| (r.name.clone(), r.path.clone()))
        .collect();
    let snapshot = |at| Graph::from_facts(&log.facts_at(at).expect("range checked"), &roots);
    let current = snapshot(end);
    if !current
        .repos()
        .iter()
        .any(|r| r.name == *name && r.attrs.contains_key("files.present"))
    {
        return Err(Failure::Error(
            "repository absent at that entry. Check the log or run agora diff".into(),
        ));
    }
    let mut upstream = providers(&current, name);
    if since > 0 && since < end {
        upstream.extend(providers(&snapshot(since), name));
    }
    let mut changes: BTreeMap<NodeId, BTreeSet<&str>> = BTreeMap::new();
    for entry in &entries[since..end] {
        for fact in entry.added.iter().chain(&entry.removed) {
            let id = NodeId(fact.subject.clone());
            if id.repository() == Some(name.as_str()) || upstream.contains(&id) {
                changes.entry(id).or_default().insert(&fact.key);
            }
        }
    }
    let findings = run_all(&current, &Floor::builtin());
    let mine: Vec<_> = findings
        .iter()
        .filter(|f| f.subject.repository() == Some(name.as_str()))
        .collect();
    let failures = mine.iter().filter(|f| f.level == Level::Fail).count();
    let mut rows = vec![format!(
        "packages {} · current rules on recorded facts · {} fail · {} warn",
        current.crates_in(name).len(),
        failures,
        mine.len() - failures
    )];
    let paths = addresses(&repo.path);
    if !paths.is_empty() {
        rows.push(format!("Local now  {}", paths.join("  ")));
    }
    if changes.is_empty() {
        rows.push("No recorded changes in scope.".into());
    }
    for (id, keys) in changes {
        let label = if upstream.contains(&id) {
            "Uses"
        } else {
            "Here"
        };
        rows.push(format!(
            "{label}  {id}  {}",
            keys.into_iter().collect::<Vec<_>>().join(" ")
        ));
    }
    let header = format!("PRIVATE · log ({since}, {end}]\n");
    rows.insert(0, format!("Repository  {name}"));
    write_out(&fit(header, rows, since, end, opt.full)).map_err(Failure::Error)?;
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipped_rows_can_be_replayed_in_full() {
        let rows = vec!["å".repeat(90); 100];
        let short = fit("header\n".into(), rows.clone(), 3, 7, false);
        assert!(short.chars().count() <= CAP && short.ends_with("--since 3 --through 7 --full\n"));
        assert_eq!(
            fit("header\n".into(), rows, 3, 7, true).lines().count(),
            101
        );
    }
}
