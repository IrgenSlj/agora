//! `agora health [--json] [--full] [REPO...]`: what a careful reviewer looks at first.
//! `agora-source` reads the tracked files, `agora-work` holds the rules, `agora-term` the text.

use crate::{Failure, Outcome, Setup, check_cmd, cli::Args, now, write_out};
use agora_model::{Fact, json};
use agora_source::{RepoConfig, SourceError, ci};
use agora_term::{Ci, HealthPage, render_health, render_health_json};
use agora_work::health::{Health, assess};
use agora_work::measured;
use agora_work::runs::{last_runs, unclear};
use std::path::Path;
use std::process::ExitCode;

pub(crate) fn run(args: &Args, s: &Setup) -> Outcome {
    let known: Vec<String> = s.config.repos.iter().map(|r| r.name.clone()).collect();
    if let Some(m) = check_cmd::unknown_repos(&args.names, &known) {
        return Err(Failure::Usage(m));
    }
    let asked = |r: &&RepoConfig| args.names.is_empty() || args.names.contains(&r.name);
    let repos: Vec<&RepoConfig> = s.config.repos.iter().filter(asked).collect();
    let now = now();
    let mut all = Vec::new();
    let mut failed = false;
    // The pages are read here and CI over the network, for a second or two, so at once.
    let (pages, runs) = std::thread::scope(|scope| {
        let runs = scope.spawn(|| last_ci(&repos, now));
        let pages = answers(&repos);
        (pages, runs.join().expect("a read does not panic"))
    });
    for (((repo, answer), ci), place) in pages.into_iter().zip(runs).zip(&repos) {
        let saved = agora_source::measured::read(&place.path);
        let measured = saved.map(|files| measured::last(&files));
        let measured = measured.map_err(|e| e.to_string());
        failed |= ci.is_err() || measured.is_err();
        match answer {
            Ok(health) => all.push(HealthPage {
                repo,
                health,
                ci,
                measured,
            }),
            Err(e) => {
                eprintln!("agora: {repo}: {e}");
                failed = true;
            }
        }
    }
    write_out(&if args.json {
        render_health_json(&all)
    } else {
        render_health(&all, args.brief.full, now)
    })
    .map_err(Failure::Error)?;
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// Each repository's page or why it has none, read side by side.
pub(crate) fn answers(repos: &[&RepoConfig]) -> Vec<(String, Result<Health, String>)> {
    std::thread::scope(|scope| {
        let read = |repo: &RepoConfig| {
            let tree = agora_source::health::read(&repo.path).map_err(|e| e.to_string())?;
            Ok(assess(&tree))
        };
        let running: Vec<_> = repos
            .iter()
            .map(|repo| (repo.name.clone(), scope.spawn(move || read(repo))))
            .collect();
        let done = running.into_iter();
        done.map(|(name, thread)| (name, thread.join().expect("the rules do not panic")))
            .collect()
    })
}

/// What the last CI runs of the repository at `path` said, and nothing when it has no address.
pub(crate) fn ci_of(path: &Path, now: u64) -> Ci {
    let read = || {
        let Some(runs) = ci::latest(path)? else {
            return Ok(None);
        };
        let jobs = ci::jobs(path, &unclear(&runs))?;
        Ok(Some(last_runs(&runs, &jobs, now)))
    };
    read().map_err(|e: SourceError| e.to_string())
}

/// What each repository's last CI runs said, read side by side.
pub(crate) fn last_ci(repos: &[&RepoConfig], now: u64) -> Vec<Ci> {
    std::thread::scope(|scope| {
        let asked: Vec<_> = repos
            .iter()
            .map(|repo| scope.spawn(move || ci_of(&repo.path, now)))
            .collect();
        let done = asked.into_iter();
        done.map(|thread| thread.join().expect("a read does not panic"))
            .collect()
    })
}

/// The counts as facts for a private log entry, `health.RULE` on the repository. One that cannot
/// be read says so in the scan already, and has none.
pub(crate) fn facts(repos: &[RepoConfig], at: &str) -> Vec<Fact> {
    let mut out = Vec::new();
    for (repo, answer) in answers(&repos.iter().collect::<Vec<_>>()) {
        for line in answer.iter().flat_map(|health| &health.lines) {
            let key = format!("health.{}", line.rule);
            let count = json!(line.places.len().to_string());
            out.push(Fact::new(
                &format!("repo:{repo}"),
                &key,
                count,
                "health",
                at,
            ));
        }
    }
    out
}
