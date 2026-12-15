//! Reads the list of repositories to map.

use agora_model::agora_json::{self, FromJson, FromJsonError, Value, obj};
use agora_source::RepoConfig;
use std::path::{Path, PathBuf};

struct File {
    repos: Vec<Entry>,
}

struct Entry {
    name: String,
    path: String,
}

impl FromJson for File {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        Ok(File {
            repos: obj(v)?.req("repos")?,
        })
    }
}

impl FromJson for Entry {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        let o = obj(v)?;
        Ok(Entry {
            name: o.req("name")?,
            path: o.req("path")?,
        })
    }
}

/// Loads the configuration, or maps the current directory when there is none.
pub fn load(
    config_path: Option<&Path>,
    home: Option<&Path>,
    cwd: &Path,
) -> Result<Vec<RepoConfig>, String> {
    let Some(path) = config_path.filter(|p| p.is_file()) else {
        let name = cwd
            .file_name()
            .map_or("repo".to_string(), |n| n.to_string_lossy().into_owned());
        return Ok(vec![repo(name, cwd.to_path_buf())]);
    };
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let file = agora_json::parse(&text)
        .map_err(|e| e.to_string())
        .and_then(|v| File::from_json(&v).map_err(|e| e.to_string()))
        .map_err(|e| format!("bad configuration {}: {e}", path.display()))?;
    Ok(file
        .repos
        .into_iter()
        .map(|e| repo(e.name, expand(&e.path, home)))
        .collect())
}

/// Expands a leading `~/` from the home directory.
fn expand(path: &str, home: Option<&Path>) -> PathBuf {
    match (path.strip_prefix("~/"), home) {
        (Some(rest), Some(h)) => h.join(rest),
        _ => PathBuf::from(path),
    }
}

/// Uses the real path when it exists, so paths compare equal everywhere.
fn repo(name: String, path: PathBuf) -> RepoConfig {
    let path = std::fs::canonicalize(&path).unwrap_or(path);
    RepoConfig { name, path }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_home() {
        assert_eq!(expand("~/x", Some(Path::new("/h"))), PathBuf::from("/h/x"));
        assert_eq!(expand("/a", Some(Path::new("/h"))), PathBuf::from("/a"));
    }

    #[test]
    fn no_file_maps_the_current_folder() {
        let r = load(None, None, Path::new("/some/where")).expect("loads");
        assert_eq!(r[0].name, "where");
    }

    #[test]
    fn errors_name_the_path() {
        let dir = std::env::temp_dir().join(format!("agora-config-bad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let file = dir.join("c.json");
        let text = r#"{"v":1,"repos":[{"name":"a","path":"x"},{"name":"b","path":3}]}"#;
        std::fs::write(&file, text).expect("write");
        let err = load(Some(&file), None, &dir).expect_err("is bad");
        std::fs::remove_dir_all(&dir).expect("cleanup");
        assert!(err.contains("repos[1].path: expected a string"), "{err}");
    }

    #[test]
    fn reads_a_file() {
        let dir = std::env::temp_dir().join(format!("agora-config-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let file = dir.join("c.json");
        std::fs::write(&file, r#"{"v":1,"repos":[{"name":"a","path":"~/nope"}]}"#).expect("write");
        let r = load(Some(&file), Some(Path::new("/h")), &dir).expect("loads");
        std::fs::remove_dir_all(&dir).expect("cleanup");
        assert_eq!(
            (r[0].name.as_str(), r[0].path.as_path()),
            ("a", Path::new("/h/nope"))
        );
    }
}
