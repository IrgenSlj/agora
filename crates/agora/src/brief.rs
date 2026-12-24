//! A short private brief: what changed between two verified points of the log.
//!
//! It compares the facts at the start with the facts at the end, so a change that came and
//! went inside the interval does not show. It never scans and never reads a lab file.

use crate::{Failure, health_cmd::ci_of, now};
use agora_check::{Floor, Policy, Report};
use agora_graph::Graph;
use agora_graph::changes::{changes, format_moves, providers};
use agora_log::Log;
use agora_source::RepoConfig;
use agora_term::{Brief, BriefHead, not_green, one_line};
use std::path::Path;
use std::process::ExitCode;

#[derive(Default)]
pub(crate) struct Options {
    pub since: Option<usize>,
    pub through: Option<usize>,
    pub full: bool,
    pub advance: bool,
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

pub(crate) fn run(
    path: &Path,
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
    let log = Log::open(path).map_err(|e| Failure::Error(e.to_string()))?;
    let entries = log.entries();
    if entries.is_empty() {
        return Err(Failure::Error(
            "no private history yet. Run agora diff first".into(),
        ));
    }
    let end = opt.through.unwrap_or(entries.len());
    let saved = match (opt.since, opt.through) {
        (None, None) => log.position(name).map_err(|e| {
            Failure::Error(format!(
                "{e}; `agora brief {name} --since N --advance` saves a new one"
            ))
        })?,
        _ => None,
    };
    let since = opt
        .since
        .or(saved.map(|p| p.seq))
        .unwrap_or(end.saturating_sub(1));
    if since > end || end > entries.len() || end == 0 {
        return Err(Failure::Usage(
            "brief needs 0 <= since <= through and an existing end entry".into(),
        ));
    }
    let roots: Vec<_> = repos
        .iter()
        .map(|r| (r.name.clone(), r.path.clone()))
        .collect();
    let (old, new) = (log.facts_at(since), log.facts_at(end));
    let (Some(old), Some(new)) = (old, new) else {
        unreachable!("both points were checked against the log");
    };
    let (before, current) = (
        Graph::from_facts(&old, &roots),
        Graph::from_facts(&new, &roots),
    );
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
    upstream.extend(providers(&before, name));
    let all = changes(&old, &new);
    let report = Report::evaluate(&current, &Floor::builtin(), names, vec![], Policy::House);
    let mut footer = vec![format!(
        "Checks  {} fail · {} warn under house rules",
        report.fail, report.warn
    )];
    let paths = addresses(&repo.path);
    if !paths.is_empty() {
        footer.push(format!("Local  {}", paths.join("  ")));
    }
    // A session starts with `--advance`: only then is CI worth the wait of a second or two.
    let mut ci = Vec::new();
    if opt.advance {
        let now = now();
        match ci_of(&repo.path, now) {
            Ok(last) => {
                let last = last.unwrap_or_default();
                let lines = last.iter().filter_map(|run| not_green(run, now));
                ci = lines
                    .map(|(word, line)| format!("{word}  {line}"))
                    .collect();
            }
            Err(e) => ci.push(format!("cannot be read: {}", one_line(&e))),
        }
    }
    let at = &entries[end - 1].at;
    let head = BriefHead {
        header: format!(
            "PRIVATE BRIEF {name} · entries {since}→{end} · {}",
            at.get(..16).unwrap_or(at).replace('T', " ")
        ),
        ci,
        footer,
        replay: format!("agora brief {name} --since {since} --through {end} --full"),
    };
    let moves = format_moves(&before, &current, &all, name);
    let brief = Brief::new(head, name, all, &upstream, &moves);
    let text = if brief.is_empty() {
        String::new()
    } else {
        brief.fit(opt.full)
    };
    if deliver(&text)? && opt.advance {
        log.save_position(name, end)
            .map_err(|e| Failure::Error(e.to_string()))?;
    }
    Ok(ExitCode::SUCCESS)
}

/// Write the brief; false when the reader went away, so no position moves past unread text.
fn deliver(text: &str) -> Result<bool, Failure> {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Ok(false),
        Err(e) => Err(Failure::Error(format!(
            "cannot write to standard output: {e}"
        ))),
    }
}
