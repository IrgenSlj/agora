//! Reads the crates of a Cargo workspace with `cargo metadata`, offline and locked.

use crate::{RepoConfig, Source, SourceError, run};
use agora_model::{Fact, now_rfc3339};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The Cargo source.
pub struct Cargo;

/// Target kinds that say nothing about what a crate is.
const IGNORED_TARGETS: [&str; 4] = ["test", "example", "bench", "custom-build"];

impl Source for Cargo {
    fn name(&self) -> &'static str {
        "cargo"
    }

    fn scan(&self, repo: &RepoConfig) -> Result<Vec<Fact>, SourceError> {
        if !repo.path.join("Cargo.toml").is_file() {
            return Ok(Vec::new());
        }
        let at = now_rfc3339();
        let repo_subject = format!("repo:{}", repo.name);
        let ran = run(
            "cargo",
            &[
                "metadata",
                "--format-version",
                "1",
                "--no-deps",
                "--offline",
                "--locked",
            ],
            &repo.path,
        )?;
        if !ran.ok {
            let line = ran.stderr.lines().next().unwrap_or("cargo metadata failed");
            return Ok(vec![Fact::new(
                &repo_subject,
                "cargo.error",
                json!(line),
                "cargo",
                &at,
            )]);
        }
        let meta: Value =
            serde_json::from_str(&ran.stdout).map_err(|e| SourceError::Parse(e.to_string()))?;
        let packages = meta["packages"].as_array().map_or(&[][..], Vec::as_slice);
        let root = std::fs::canonicalize(&repo.path).unwrap_or_else(|_| repo.path.clone());

        // Directory of every workspace package, to tell in-workspace deps from others.
        let mut dirs: BTreeMap<PathBuf, String> = BTreeMap::new();
        for p in packages {
            if let (Some(name), Some(dir)) = (p["name"].as_str(), manifest_dir(p)) {
                dirs.insert(dir, name.to_string());
            }
        }

        let mut facts = vec![Fact::new(
            &repo_subject,
            "cargo.packages",
            json!(packages.len()),
            "cargo",
            &at,
        )];
        for p in packages {
            let Some(name) = p["name"].as_str() else {
                continue;
            };
            let subject = format!("crate:{}/{name}", repo.name);
            let mut put = |key: &str, value: Value| {
                facts.push(Fact::new(&subject, key, value, "cargo", &at));
            };
            put("cargo.version", p["version"].clone());
            put("cargo.description", p["description"].clone());
            put("cargo.license", p["license"].clone());
            let mut targets: Vec<&str> = p["targets"]
                .as_array()
                .into_iter()
                .flatten()
                .flat_map(|t| t["kind"].as_array().into_iter().flatten())
                .filter_map(Value::as_str)
                .filter(|k| !IGNORED_TARGETS.contains(k))
                .collect();
            targets.sort_unstable();
            targets.dedup();
            put("cargo.targets", json!(targets));
            let plate = &p["metadata"]["agora"];
            if plate["layer"].is_u64() {
                put("cargo.layer", plate["layer"].clone());
            }
            if plate["kind"].is_string() {
                put("cargo.kind", plate["kind"].clone());
            }
            let deps: Vec<&Value> = p["dependencies"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|d| d["kind"].is_null() || d["kind"] == "build")
                .collect();
            put(
                "cargo.third_party",
                json!(deps.iter().filter(|d| !d["source"].is_null()).count()),
            );
            let dir = manifest_dir(p).unwrap_or_default();
            let rel = dir.strip_prefix(&root).unwrap_or(Path::new("."));
            let rel = if rel.as_os_str().is_empty() {
                Path::new(".")
            } else {
                rel
            };
            put("cargo.manifest_dir", json!(rel.to_string_lossy()));
            for d in deps {
                let Some(path) = d["path"].as_str() else {
                    continue;
                };
                let path = std::fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path));
                match dirs.get(&path) {
                    Some(dep) => put("cargo.uses", json!(format!("crate:{}/{dep}", repo.name))),
                    None => put("cargo.uses_path", json!(path.to_string_lossy())),
                }
            }
        }
        Ok(facts)
    }
}

/// The canonical directory holding a package's manifest.
fn manifest_dir(package: &Value) -> Option<PathBuf> {
    let manifest = Path::new(package["manifest_path"].as_str()?);
    let dir = manifest.parent()?;
    Some(std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(facts: &[Fact], subject: &str, key: &str) -> Vec<Value> {
        facts
            .iter()
            .filter(|f| f.subject == subject && f.key == key)
            .map(|f| f.value.clone())
            .collect()
    }

    fn fixture() -> Vec<Fact> {
        let repo = RepoConfig {
            name: "fx".into(),
            path: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ws"),
        };
        Cargo.scan(&repo).expect("scans")
    }

    #[test]
    fn reads_the_fixture_workspace() {
        let f = fixture();
        assert_eq!(all(&f, "repo:fx", "cargo.packages"), [json!(2)]);
        let a = "crate:fx/alpha";
        let b = "crate:fx/beta";
        assert_eq!(all(&f, a, "cargo.version"), [json!("0.2.0")]);
        assert_eq!(
            all(&f, a, "cargo.description"),
            [json!("The lowest fixture crate")]
        );
        assert_eq!(all(&f, a, "cargo.layer"), [json!(0)]);
        assert_eq!(all(&f, a, "cargo.kind"), [json!("component")]);
        assert_eq!(all(&f, a, "cargo.targets"), [json!(["lib"])]);
        assert_eq!(all(&f, a, "cargo.manifest_dir"), [json!("alpha")]);
        assert_eq!(all(&f, b, "cargo.description"), [Value::Null]);
        assert_eq!(all(&f, b, "cargo.targets"), [json!(["bin", "lib"])]);
        assert!(all(&f, b, "cargo.layer").is_empty());
        assert_eq!(all(&f, b, "cargo.uses"), [json!("crate:fx/alpha")]);
        assert_eq!(all(&f, b, "cargo.third_party"), [json!(0)]);
    }

    #[test]
    fn no_manifest_means_no_facts() {
        let repo = RepoConfig {
            name: "x".into(),
            path: Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        };
        assert!(Cargo.scan(&repo).expect("scans").is_empty());
    }
}
