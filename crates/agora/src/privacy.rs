//! Run the privacy check only for checks and public exports.
use agora_model::{Finding, Level, NodeId};
use agora_source::{RepoConfig, Source, SourceError};
use std::collections::BTreeMap;

pub(crate) fn inspect(
    repos: &[RepoConfig],
    selection: &[String],
    private: &BTreeMap<String, Vec<String>>,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    for repo in repos {
        if !selection.is_empty() && !selection.contains(&repo.name) {
            continue;
        }
        let roots = private.get(&repo.name).map_or(&[][..], Vec::as_slice);
        match agora_source::privacy::inventory(&repo.path, roots) {
            Ok(Some(evidence)) => findings.extend(agora_check::privacy::findings(
                &repo.name,
                &evidence.tracked,
                evidence.unignored,
                roots,
            )),
            Ok(None) => {}
            Err(message) => findings.push(Finding {
                check: "privacy.coverage".into(),
                subject: NodeId(format!("repo:{}", repo.name)),
                level: Level::Fail,
                message: message.into(),
            }),
        }
    }
    findings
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
