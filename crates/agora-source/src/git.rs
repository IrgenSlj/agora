//! Reads branch, head, changes and unpushed commits with read-only git calls.

use crate::start::{ask, ask_of_files, failed};
use crate::{RepoConfig, Source, SourceError};
use agora_model::{Fact, now_rfc3339};
use agora_model::{Value, json};
use std::path::Path;

/// The git source.
pub struct Git;

/// The answer to a question git may have no answer to: no commit yet, no upstream.
fn git(dir: &Path, args: &[&str]) -> Result<Option<String>, SourceError> {
    let ran = ask(dir, args)?;
    Ok(ran.ok.then(|| ran.stdout.trim().to_string()))
}

impl Source for Git {
    fn name(&self) -> &'static str {
        "git"
    }

    fn scan(&self, repo: &RepoConfig) -> Result<Vec<Fact>, SourceError> {
        let at = now_rfc3339();
        let subject = format!("repo:{}", repo.name);
        let mut facts = Vec::new();
        let mut put = |key: &str, value: Value| {
            facts.push(Fact::new(&subject, key, value, "git", &at));
        };
        if !repo.path.exists() {
            put("repo.missing", json!(true));
            return Ok(facts);
        }
        let dir = &repo.path;
        // One call, three lines: in a work tree or not, the way down from its top, the branch.
        // Before the first commit only the last one fails.
        let asked = [
            "--is-inside-work-tree",
            "--show-prefix",
            "--abbrev-ref",
            "HEAD",
        ];
        let place = ask(dir, &[&["rev-parse"][..], &asked].concat())?;
        let mut lines = place.stdout.lines();
        let (inside, below) = (lines.next() == Some("true"), lines.next().unwrap_or(""));
        if dir.join(".git").symlink_metadata().is_ok() && !(inside && below.is_empty()) {
            // Without this, Git's answer is about the repository around this folder.
            let why = "it has .git, but Git does not take it for the top of a work tree";
            let said = place.stderr.lines().next().filter(|_| !inside);
            return Err(SourceError::Failed(match said {
                Some(said) => format!("{why}: {said}"),
                None => why.into(),
            }));
        }
        if !inside {
            return Ok(facts);
        }
        if let Some(branch) = lines.next().filter(|_| place.ok) {
            put("git.branch", json!(branch));
        }
        let status = ask_of_files(dir, "status", &["--porcelain"])?;
        if !status.ok {
            return Err(failed("git status", &status));
        }
        put("git.changes", json!(status.stdout.lines().count()));
        put("git.dirty", json!(!status.stdout.is_empty()));
        let unpushed =
            git(dir, &["rev-list", "--count", "@{u}..HEAD"])?.and_then(|n| n.parse::<u64>().ok());
        put("git.unpushed", unpushed.map_or(Value::Null, |n| json!(n)));
        if let Some(commit) = git(
            dir,
            &[
                "log",
                "-1",
                "--no-show-signature",
                "--format=%H%n%h%n%ct",
                "HEAD",
                "--",
            ],
        )? {
            let mut fields = commit.lines();
            if let (Some(revision), Some(short), Some(timestamp)) =
                (fields.next(), fields.next(), fields.next())
            {
                put("git.revision", json!(revision));
                put("git.head", json!(short));
                if let Ok(timestamp) = timestamp.parse::<u64>() {
                    put("git.last_commit", json!(timestamp));
                }
            }
        }
        Ok(facts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::process::Command;

    fn sh(dir: &Path, args: &[&str]) {
        let ok = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(dir)
            .status()
            .expect("git runs")
            .success();
        assert!(ok, "git {args:?} failed");
    }

    fn value(facts: &[Fact], key: &str) -> Value {
        facts
            .iter()
            .find(|f| f.key == key)
            .unwrap_or_else(|| panic!("no fact {key}"))
            .value
            .clone()
    }

    #[test]
    fn reads_a_fresh_repository() {
        let dir = std::env::temp_dir().join(format!("agora-git-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        sh(&dir, &["init", "-q", "-b", "main"]);
        fs::write(dir.join("a.txt"), "a").expect("write");
        sh(&dir, &["add", "a.txt"]);
        sh(&dir, &["commit", "-q", "-m", "one"]);
        fs::write(dir.join("b.txt"), "b").expect("write");
        let repo = RepoConfig {
            name: "t".into(),
            path: dir.clone(),
        };
        let facts = Git.scan(&repo).expect("scans");
        assert_eq!(value(&facts, "git.branch"), json!("main"));
        assert_eq!(value(&facts, "git.changes"), json!(1));
        assert_eq!(value(&facts, "git.unpushed"), Value::Null);
        assert!(
            value(&facts, "git.head")
                .as_str()
                .is_some_and(|h| h.len() >= 7)
        );
        assert!(value(&facts, "git.last_commit").as_u64().is_some());
        assert!(facts.iter().all(|f| f.subject == "repo:t"));
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// A scan starts the same few git calls however many files and commits a repository
    /// holds: one call per file or per commit would make a scan of five repositories slow.
    #[test]
    fn a_scan_starts_five_git_calls_however_big_the_repository() {
        let dir = std::env::temp_dir().join(format!("agora-git-count-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        let repo = RepoConfig {
            name: "c".into(),
            path: dir.clone(),
        };
        let started = || {
            let before = crate::start::STARTED.with(std::cell::Cell::get);
            Git.scan(&repo).expect("scans");
            crate::start::STARTED.with(std::cell::Cell::get) - before
        };
        sh(&dir, &["init", "-q", "-b", "main"]);
        fs::write(dir.join("a.txt"), "a").expect("write");
        sh(&dir, &["add", "a.txt"]);
        sh(&dir, &["commit", "-q", "-m", "one"]);
        fs::write(dir.join("b.txt"), "b").expect("write");
        let small = started();
        for i in 0..10 {
            let name = format!("c{i}.txt");
            fs::write(dir.join(&name), "c").expect("write");
            sh(&dir, &["add", &name]);
            sh(&dir, &["commit", "-q", "-m", &name]);
        }
        for i in 0..30 {
            fs::write(dir.join(format!("u{i}.txt")), "u").expect("write");
        }
        let big = started();
        fs::remove_dir_all(&dir).expect("cleanup");
        assert_eq!(
            (small, big),
            (5, 5),
            "git calls for 2 files and 1 commit, then 42 and 11"
        );
    }

    #[test]
    fn missing_path_and_plain_folder() {
        let gone = std::env::temp_dir().join("agora-git-test-gone-dir");
        let facts = Git
            .scan(&RepoConfig {
                name: "g".into(),
                path: gone,
            })
            .expect("scans");
        assert_eq!(facts.len(), 1);
        assert_eq!(facts[0].key, "repo.missing");

        let plain = std::env::temp_dir().join(format!("agora-git-plain-{}", std::process::id()));
        fs::create_dir_all(&plain).expect("temp dir");
        let facts = Git
            .scan(&RepoConfig {
                name: "p".into(),
                path: plain.clone(),
            })
            .expect("scans");
        assert!(facts.is_empty());

        fs::write(plain.join(".git"), "gitdir: nowhere\n").expect("write");
        let broken = Git.scan(&RepoConfig {
            name: "p".into(),
            path: plain.clone(),
        });
        fs::remove_dir_all(&plain).expect("cleanup");
        assert!(matches!(broken, Err(SourceError::Failed(_))), "{broken:?}");
    }
}
