//! Repository scanning, diagnostics and completeness policy.

use crate::Failure;
use agora_model::{Fact, json, now_rfc3339};
use agora_source::{RepoConfig, Source};

/// Something a scan could not read. The facts it would have given are missing.
pub(crate) struct Problem {
    pub repo: String,
    /// The source that failed, or `None` when the repository's folder cannot be read.
    pub source: Option<&'static str>,
    /// What to tell the person.
    pub line: String,
}

/// What a scan found, and what it could not read.
#[derive(Default)]
pub(crate) struct Scan {
    pub facts: Vec<Fact>,
    pub problems: Vec<Problem>,
}

/// Bound concurrent processes while preserving configuration order.
pub(crate) fn scan(repos: &[RepoConfig], sources: &[Box<dyn Source + Send + Sync>]) -> Scan {
    let mut all = Scan::default();
    let limit = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    for batch in repos.chunks(limit) {
        std::thread::scope(|s| {
            let handles: Vec<_> = batch
                .iter()
                .map(|repo| s.spawn(move || scan_repo(sources, repo)))
                .collect();
            for handle in handles {
                let one = handle.join().expect("a scan thread does not panic");
                all.facts.extend(one.facts);
                all.problems.extend(one.problems);
            }
        });
    }
    all
}

fn scan_repo(sources: &[Box<dyn Source + Send + Sync>], repo: &RepoConfig) -> Scan {
    let mut out = Scan::default();
    if let Err(e) = std::fs::read_dir(&repo.path) {
        out.problems.push(Problem {
            repo: repo.name.clone(),
            source: None,
            line: format!("cannot read {}: {}: {e}", repo.name, repo.path.display()),
        });
    }
    for source in sources {
        match source.scan(repo) {
            Ok(f) => out.facts.extend(f),
            Err(e) => {
                out.facts.push(Fact::new(
                    &format!("repo:{}", repo.name),
                    &format!("{}.error", source.name()),
                    json!(e.to_string()),
                    source.name(),
                    &now_rfc3339(),
                ));
                out.problems.push(Problem {
                    repo: repo.name.clone(),
                    source: Some(source.name()),
                    line: format!("{} could not read {}: {e}", source.name(), repo.name),
                });
            }
        }
    }
    out
}

/// Refuses a scan with a problem in a source the command needs. A published page, a log entry
/// or a verdict made from part of the facts would be wrong without saying so.
pub(crate) fn require_complete(problems: &[Problem], needs: &[&str]) -> Result<(), Failure> {
    let lines: Vec<&str> = problems
        .iter()
        .filter(|p| p.source.is_none_or(|s| needs.contains(&s)))
        .map(|p| p.line.as_str())
        .collect();
    if lines.is_empty() {
        return Ok(());
    }
    Err(Failure::Error(format!(
        "the scan is not complete, so there is no result\n  {}",
        lines.join("\n  ")
    )))
}

/// Keep only a source name and configured repository name for public diagnostics.
pub(crate) fn redact(problems: &mut [Problem]) {
    for problem in problems {
        problem.line = match problem.source {
            Some(source) => format!("{source} could not read {}", problem.repo),
            None => format!("cannot read {}", problem.repo),
        };
    }
}
