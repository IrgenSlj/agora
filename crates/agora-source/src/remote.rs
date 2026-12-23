//! Reads where a repository is published, so a Git dependency can be matched to it.

use crate::start::{ask, failed};
use crate::{RepoConfig, Source, SourceError};
use agora_model::{Fact, json, now_rfc3339};

/// The remote source: one fact, the address of the remote named `origin`.
pub struct Remote;

impl Source for Remote {
    fn name(&self) -> &'static str {
        "remote"
    }

    /// A folder that is not the top of a repository has no address of its own.
    fn scan(&self, repo: &RepoConfig) -> Result<Vec<Fact>, SourceError> {
        if !repo.path.join(".git").exists() {
            return Ok(Vec::new());
        }
        let ran = ask(&repo.path, &["config", "--get", "remote.origin.url"])?;
        // Git says nothing when the key is not set, and says why when it fails.
        if !ran.ok && !ran.stderr.trim().is_empty() {
            return Err(failed("git config", &ran));
        }
        let Some(value) = address(&ran.stdout) else {
            return Ok(Vec::new());
        };
        let subject = format!("repo:{}", repo.name);
        Ok(vec![Fact::new(
            &subject,
            "remote.address",
            json!(value),
            "remote",
            &now_rfc3339(),
        )])
    }
}

/// One spelling for the ways to write a Git address: host and path in lower case, with no
/// scheme, user, password, query or `.git`. `None` when nothing is left.
pub(crate) fn address(url: &str) -> Option<String> {
    let url = url.trim();
    let url = url.strip_prefix("git+").unwrap_or(url);
    let url = url.split(['?', '#']).next().unwrap_or(url);
    let (rest, short) = match url.split_once("://") {
        Some((_, rest)) => (rest, false),
        None => (url, true),
    };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
    // The short form `user@host:path` has a colon where a URL has its first slash.
    let host = match host.split_once(':') {
        Some((h, first)) if short => format!("{h}/{first}"),
        _ => host.to_string(),
    };
    let joined = format!("{}/{path}", host.trim_end_matches('/')).to_lowercase();
    let joined = joined.trim_end_matches('/');
    let joined = joined.strip_suffix(".git").unwrap_or(joined);
    (!joined.is_empty()).then(|| joined.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn every_spelling_of_an_address_is_one_address() {
        for url in [
            "https://example.com/Some/Parts.git",
            "https://example.com/some/parts/",
            "git+https://example.com/some/parts?tag=v1.0.0",
            "git+https://example.com/some/parts.git?rev=abc#abc",
            "https://person:secret@example.com/some/parts.git\n",
            "ssh://git@example.com/some/parts.git",
            "git@example.com:some/parts.git",
            "git@example.com:/some/parts.git",
        ] {
            let got = address(url);
            assert_eq!(got.as_deref(), Some("example.com/some/parts"), "{url}");
        }
        assert_eq!(
            address("file:///srv/parts.git").as_deref(),
            Some("/srv/parts")
        );
        assert_eq!(address("/srv/parts.git").as_deref(), Some("/srv/parts"));
        assert_eq!(address("\n"), None);
    }

    #[test]
    fn only_the_top_of_a_repository_has_an_address() {
        let dir = std::env::temp_dir().join(format!("agora-remote-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("inner")).expect("temp dir");
        let git = |args: &[&str]| {
            let done = Command::new("git").args(args).current_dir(&dir).status();
            assert!(done.expect("git runs").success(), "git {args:?}");
        };
        let scan = |path| {
            let name = "x".into();
            Remote.scan(&RepoConfig { name, path }).expect("scans")
        };
        git(&["init", "-q"]);
        assert!(scan(dir.clone()).is_empty(), "no remote yet");
        git(&["remote", "add", "origin", "git@example.com:o/parts.git"]);
        let facts = scan(dir.clone());
        assert_eq!(facts.len(), 1);
        assert_eq!(facts[0].subject, "repo:x");
        assert_eq!(facts[0].value, json!("example.com/o/parts"));
        assert!(scan(dir.join("inner")).is_empty());
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }
}
