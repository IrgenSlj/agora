//! Reads which floor files a repository has, and a few settings from two small files.
//!
//! It lists names and reads at most `rust-toolchain.toml` and the root `Cargo.toml`.

use crate::{RepoConfig, Source, SourceError, present};
use agora_model::{Fact, Value, json, now_rfc3339};
use std::path::Path;

/// The files source.
pub struct Files;

/// The files looked for at the repository root.
const WATCHED: [&str; 8] = [
    "AGENTS.md",
    "CLAUDE.md",
    "SECURITY.md",
    "LICENSE-MIT",
    "LICENSE-APACHE",
    "deny.toml",
    "rust-toolchain.toml",
    "Cargo.toml",
];

impl Source for Files {
    fn name(&self) -> &'static str {
        "files"
    }

    fn scan(&self, repo: &RepoConfig) -> Result<Vec<Fact>, SourceError> {
        if !repo.path.is_dir() {
            return Ok(Vec::new());
        }
        let at = now_rfc3339();
        let subject = format!("repo:{}", repo.name);
        let mut facts = Vec::new();
        let mut put = |key: &str, value: Value| {
            facts.push(Fact::new(&subject, key, value, "files", &at));
        };
        let mut present: Vec<&str> = WATCHED
            .into_iter()
            .filter(|n| repo.path.join(n).is_file())
            .collect();
        present.sort_unstable();
        put("files.present", json!(present));
        put("files.workflows", json!(workflows(&repo.path)?));
        if let Some(channel) = read_value(
            &repo.path.join("rust-toolchain.toml"),
            "toolchain",
            "channel",
        )? {
            put("files.toolchain", json!(channel));
        }
        if let Some(resolver) = read_value(&repo.path.join("Cargo.toml"), "workspace", "resolver")?
        {
            put("files.resolver", json!(resolver));
        }
        Ok(facts)
    }
}

/// The sorted names of the workflow files in `.github/workflows`.
fn workflows(root: &Path) -> Result<Vec<String>, SourceError> {
    let dir = root.join(".github/workflows");
    let Some(entries) = present(&dir, std::fs::read_dir(&dir))? else {
        return Ok(Vec::new());
    };
    let entries: std::io::Result<Vec<_>> = entries.collect();
    let mut names: Vec<String> = present(&dir, entries)?
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e.path().is_file())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.ends_with(".yml") || n.ends_with(".yaml"))
        .collect();
    names.sort();
    Ok(names)
}

/// A string value from a TOML file, or `None` when the file or the key is missing.
fn read_value(path: &Path, table: &str, key: &str) -> Result<Option<String>, SourceError> {
    let text = present(path, std::fs::read_to_string(path))?;
    Ok(text.and_then(|t| table_value(&t, table, key)))
}

/// Finds `key = "value"` under `[table]` in TOML text.
///
/// This is a line reader, not a TOML parser. It understands `[table]` headers,
/// `key = "value"` and `key = 'value'` with any spaces, and `#` comments. It does
/// not understand dotted keys, inline tables, arrays of tables, multi-line values
/// or escapes in strings. A key in any other table is ignored. The first match wins.
fn table_value(text: &str, table: &str, key: &str) -> Option<String> {
    let mut current = String::new();
    for raw in text.lines() {
        let line = strip_comment(raw).trim();
        if let Some(inner) = line.strip_prefix('[') {
            if inner.starts_with('[') {
                current = "[".to_string();
            } else {
                current = inner.trim_end_matches(']').trim().to_string();
            }
            continue;
        }
        if current != table {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        if k.trim() != key {
            continue;
        }
        let v = v.trim();
        for quote in ['"', '\''] {
            if let Some(rest) = v.strip_prefix(quote)
                && let Some(end) = rest.find(quote)
            {
                return Some(rest[..end].to_string());
            }
        }
    }
    None
}

/// The line without a trailing `#` comment. A `#` inside quotes stays.
fn strip_comment(line: &str) -> &str {
    let mut quote: Option<char> = None;
    for (i, c) in line.char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, '#') => return &line[..i],
            _ => {}
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(facts: &[Fact], key: &str) -> Vec<Value> {
        facts
            .iter()
            .filter(|f| f.key == key)
            .map(|f| f.value.clone())
            .collect()
    }

    #[test]
    fn reads_plain_and_spaced_values() {
        let t = "[toolchain]\nchannel = \"1.95.0\"\n";
        assert_eq!(
            table_value(t, "toolchain", "channel").as_deref(),
            Some("1.95.0")
        );
        let t = "[toolchain]\n  channel=\t'stable'  \n";
        assert_eq!(
            table_value(t, "toolchain", "channel").as_deref(),
            Some("stable")
        );
    }

    #[test]
    fn ignores_comments() {
        let t = "# channel = \"x\"\n[toolchain] # head\nchannel = \"1.95.0\" # pinned\n";
        assert_eq!(
            table_value(t, "toolchain", "channel").as_deref(),
            Some("1.95.0")
        );
        let t = "[toolchain]\n# channel = \"old\"\n";
        assert_eq!(table_value(t, "toolchain", "channel"), None);
        let t = "[a]\nk = \"x#y\"\n";
        assert_eq!(table_value(t, "a", "k").as_deref(), Some("x#y"));
    }

    #[test]
    fn a_key_in_the_wrong_table_does_not_count() {
        let t = "[package]\nresolver = \"2\"\n[workspace.package]\nresolver = \"1\"\n[workspace]\nmembers = [\"a\"]\nresolver = \"3\"\n";
        assert_eq!(
            table_value(t, "workspace", "resolver").as_deref(),
            Some("3")
        );
        let t = "[package]\nresolver = \"2\"\n";
        assert_eq!(table_value(t, "workspace", "resolver"), None);
        let t = "channel = \"top\"\n[toolchain]\ncomponents = [\"x\"]\n";
        assert_eq!(table_value(t, "toolchain", "channel"), None);
    }

    #[test]
    fn reads_the_fixture() {
        let repo = RepoConfig {
            name: "fx".into(),
            path: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ws"),
        };
        let f = Files.scan(&repo).expect("scans");
        assert!(
            f.iter()
                .all(|x| x.subject == "repo:fx" && x.source == "files")
        );
        assert_eq!(
            all(&f, "files.present"),
            [json!(["Cargo.toml", "rust-toolchain.toml"])]
        );
        assert_eq!(all(&f, "files.workflows"), [json!(["ci.yml"])]);
        assert_eq!(all(&f, "files.toolchain"), [json!("1.95.0")]);
        assert_eq!(all(&f, "files.resolver"), [json!("3")]);
    }

    #[test]
    fn a_bare_folder_has_empty_lists_and_no_settings() {
        let dir = std::env::temp_dir().join(format!("agora-files-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(".github/workflows")).expect("temp dir");
        std::fs::write(dir.join("AGENTS.md"), "").expect("write");
        std::fs::write(dir.join(".github/workflows/b.yaml"), "").expect("write");
        std::fs::write(dir.join(".github/workflows/a.yml"), "").expect("write");
        std::fs::write(dir.join(".github/workflows/notes.md"), "").expect("write");
        let repo = RepoConfig {
            name: "t".into(),
            path: dir.clone(),
        };
        let f = Files.scan(&repo).expect("scans");
        std::fs::remove_dir_all(&dir).expect("cleanup");
        assert_eq!(all(&f, "files.present"), [json!(["AGENTS.md"])]);
        assert_eq!(all(&f, "files.workflows"), [json!(["a.yml", "b.yaml"])]);
        assert!(all(&f, "files.toolchain").is_empty());
        assert!(all(&f, "files.resolver").is_empty());
    }

    #[test]
    fn a_missing_folder_gives_no_facts() {
        let repo = RepoConfig {
            name: "t".into(),
            path: "/nonexistent-agora-test".into(),
        };
        assert!(Files.scan(&repo).expect("scans").is_empty());
    }
}
