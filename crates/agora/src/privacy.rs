//! Run the privacy check only for checks and public exports.
use agora_model::{Finding, Level, NodeId};
use agora_source::{RepoConfig, Source, SourceError};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(crate) fn inspect(
    repos: &[RepoConfig],
    selection: &[String],
    private: &BTreeMap<String, Vec<String>>,
    home: Option<&Path>,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    for repo in repos {
        if !selection.is_empty() && !selection.contains(&repo.name) {
            continue;
        }
        let roots = private.get(&repo.name).map_or(&[][..], Vec::as_slice);
        match agora_source::privacy::inventory(&repo.path, roots) {
            Ok(Some(evidence)) => {
                findings.extend(agora_check::privacy::findings(
                    &repo.name,
                    &evidence.tracked,
                    evidence.unignored,
                    roots,
                ));
                let paths: BTreeSet<_> = evidence
                    .tracked
                    .split(|&b| b == 0)
                    .filter(|path| {
                        !path.is_empty() && agora_check::privacy::permits_inspection(path, roots)
                    })
                    .collect();
                let mut rules = agora_check::privacy::TextRules::default();
                let home = home.and_then(Path::to_str);
                match agora_source::privacy::inspect_text(&repo.path, paths, |text, email| {
                    rules.observe(text, home, email)
                }) {
                    Ok(coverage) if coverage.limited > 0 => findings.push(Finding {
                        check: "privacy.content-limit".into(),
                        subject: NodeId(format!("repo:{}", repo.name)),
                        level: Level::Warn,
                        message: format!(
                            "{} text files inspected. {} files exceeded the privacy byte limits.",
                            coverage.inspected, coverage.limited
                        ),
                    }),
                    Ok(_) => {}
                    Err(message) => findings.push(coverage_error(repo, message)),
                }
                findings.extend(rules.findings(&repo.name));
            }
            Ok(None) => {}
            Err(message) => findings.push(coverage_error(repo, message)),
        }
    }
    findings
}

fn coverage_error(repo: &RepoConfig, message: &str) -> Finding {
    Finding {
        check: "privacy.coverage".into(),
        subject: NodeId(format!("repo:{}", repo.name)),
        level: Level::Fail,
        message: message.into(),
    }
}

/// The same Cargo adapter with public source scope applied before indexing.
pub(crate) struct PublicCargo {
    pub private: BTreeMap<String, Vec<String>>,
}

impl Source for PublicCargo {
    fn name(&self) -> &'static str {
        "cargo"
    }

    fn scan(&self, repo: &RepoConfig) -> Result<Vec<agora_model::Fact>, SourceError> {
        let roots = self.private.get(&repo.name).map_or(&[][..], Vec::as_slice);
        agora_source::cargo::Cargo.scan_paths(repo, &|path| {
            let slashed = path.to_string_lossy();
            #[cfg(windows)]
            let slashed = slashed.replace('\\', "/");
            !agora_check::privacy::private_path(slashed.as_bytes(), roots)
        })
    }
}
