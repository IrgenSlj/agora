//! Reads the list of repositories to map.

use crate::formats::{self, Format};
use agora_model::agora_json::{self, FromJson, FromJsonError, Value, obj};
use agora_model::{Fact, Vocab, now_rfc3339};
use agora_source::RepoConfig;
use agora_source::sessions::Gate;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// What the configuration holds: the repositories and where crates sit.
#[derive(Debug, Default)]
pub struct Config {
    pub repos: Vec<RepoConfig>,
    pub plates: Vec<Plate>,
    /// Formats that cross a boundary, with their writers and readers.
    pub formats: Vec<Format>,
    pub font: Option<PathBuf>,
    pub private: BTreeMap<String, Vec<String>>,
    pub repositories: BTreeMap<String, String>,
    pub collection: Option<String>,
    pub unconfigured: bool,
    /// The names of the repositories marked public.
    pub public: Vec<String>,
    /// Folders of agent session records; read only once the user grants each.
    pub sessions: Vec<PathBuf>,
    /// The command that checks a repository, where the configuration names one.
    pub checks: Vec<Gate>,
}

/// A crate's place on the layers, given by the user.
#[derive(Debug, PartialEq)]
pub struct Plate {
    pub repo: String,
    pub name: String,
    pub layer: u8,
    pub kind: Option<String>,
}

impl Plate {
    /// The facts that state this plate, from the source `config`.
    pub fn facts(&self, at: &str) -> Vec<Fact> {
        let subject = format!("crate:{}/{}", self.repo, self.name);
        let mut v = vec![Fact::new(
            &subject,
            "plate.layer",
            Value::from(self.layer),
            "config",
            at,
        )];
        if let Some(k) = &self.kind {
            v.push(Fact::new(
                &subject,
                "plate.kind",
                Value::from(k.as_str()),
                "config",
                at,
            ));
        }
        v
    }
}

/// The facts for every plate.
pub fn plate_facts(plates: &[Plate]) -> Vec<Fact> {
    let at = now_rfc3339();
    plates.iter().flat_map(|p| p.facts(&at)).collect()
}

struct File {
    collection: Option<String>,
    repos: Vec<Entry>,
    plates: Vec<Plate>,
    formats: Vec<Format>,
    font: Option<String>,
    sessions: Vec<String>,
}

struct Entry {
    name: String,
    path: String,
    public: bool,
    repository: Option<String>,
    private: Vec<String>,
    check: Option<String>,
}

impl FromJson for File {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        let o = obj(v)?;
        if o.opt::<u32>("v")?.unwrap_or(1) != 1 {
            return Err(FromJsonError::new("unsupported configuration version").in_key("v"));
        }
        let repos: Vec<Entry> = o.req("repos")?;
        unique_names(&repos)?;
        let collection = o.opt::<String>("collection")?;
        if collection.as_ref().is_some_and(|id| {
            id.is_empty()
                || id.len() > 48
                || !id.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_')
                })
        }) {
            return Err(FromJsonError::new(
                "use 1 to 48 lowercase letters, digits, hyphens or underscores",
            )
            .in_key("collection"));
        }
        let plates = match o.opt::<Value>("plates")? {
            Some(p) => read_plates(&p, &repos).map_err(|e| e.in_key("plates"))?,
            None => Vec::new(),
        };
        let names: Vec<&str> = repos.iter().map(|r| r.name.as_str()).collect();
        let formats = match o.opt::<Value>("formats")? {
            Some(f) => formats::read(&f, &names).map_err(|e| e.in_key("formats"))?,
            None => Vec::new(),
        };
        let font = o.opt::<String>("font")?;
        let sessions = o.opt::<Vec<String>>("sessions")?.unwrap_or_default();
        Ok(File {
            collection,
            repos,
            plates,
            formats,
            font,
            sessions,
        })
    }
}

/// A name identifies a repository in every fact, so no two may share one.
fn unique_names(repos: &[Entry]) -> Result<(), FromJsonError> {
    for (i, r) in repos.iter().enumerate() {
        if let Some(first) = repos[..i].iter().position(|e| e.name == r.name) {
            let m = format!("repos[{first}] is already named {}", r.name);
            return Err(FromJsonError::new(m)
                .in_key("name")
                .in_index(i)
                .in_key("repos"));
        }
    }
    Ok(())
}

fn read_plates(v: &Value, repos: &[Entry]) -> Result<Vec<Plate>, FromJsonError> {
    let Value::Object(by_repo) = v else {
        return Err(FromJsonError::expected("an object", v));
    };
    let vocab = Vocab::builtin();
    let mut out = Vec::new();
    for (repo, crates) in by_repo.iter() {
        if !repos.iter().any(|r| &r.name == repo) {
            return Err(FromJsonError::new("not a repository in repos").in_key(repo));
        }
        let Value::Object(crates) = crates else {
            return Err(FromJsonError::expected("an object", crates).in_key(repo));
        };
        for (name, plate) in crates.iter() {
            if name.contains('/') {
                return Err(FromJsonError::new("a crate name has no slash")
                    .in_key(name)
                    .in_key(repo));
            }
            let (layer, kind) =
                read_plate(plate, &vocab).map_err(|e| e.in_key(name).in_key(repo))?;
            out.push(Plate {
                repo: repo.clone(),
                name: name.clone(),
                layer,
                kind,
            });
        }
    }
    Ok(out)
}

impl FromJson for Entry {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        let o = obj(v)?;
        let private = o.opt::<Vec<String>>("private_paths")?.unwrap_or_default();
        for (index, path) in private.iter().enumerate() {
            if path.split('/').any(|part| matches!(part, "" | "." | ".."))
                || path.contains(['\\', ':'])
                || path.chars().any(char::is_control)
            {
                return Err(FromJsonError::new(
                    "expected a repository-relative path using slashes",
                )
                .in_index(index)
                .in_key("private_paths"));
            }
        }
        let repository = o.opt::<String>("repository")?;
        if repository
            .as_ref()
            .is_some_and(|id| id.trim().is_empty() || id.chars().any(char::is_control))
        {
            return Err(
                FromJsonError::new("expected a nonempty logical repository name")
                    .in_key("repository"),
            );
        }
        let check = o.opt::<String>("check")?;
        if check.as_ref().is_some_and(|c| c.trim().is_empty()) {
            return Err(FromJsonError::new("expected a command's first words").in_key("check"));
        }
        Ok(Entry {
            private,
            repository,
            check,
            name: o.req("name")?,
            path: o.req("path")?,
            public: o.opt::<bool>("public")?.unwrap_or(false),
        })
    }
}

fn read_plate(plate: &Value, vocab: &Vocab) -> Result<(u8, Option<String>), FromJsonError> {
    let (layer, kind) = match plate {
        Value::Object(_) => {
            let o = obj(plate)?;
            (o.req::<Value>("layer")?, o.opt::<String>("kind")?)
        }
        other => (other.clone(), None),
    };
    let layer = vocab
        .package_layer(&layer)
        .ok_or_else(|| FromJsonError::new("layer must be 0 to 7"))?;
    if let Some(k) = &kind
        && !vocab.is_package_kind(k)
    {
        return Err(FromJsonError::new(format!("unknown kind {k}")).in_key("kind"));
    }
    Ok((layer, kind))
}

/// Loads the configuration, or maps the current directory when there is none.
pub fn load(config_path: Option<&Path>, home: Option<&Path>, cwd: &Path) -> Result<Config, String> {
    let default = home.map(|h| h.join(".config/agora/config.json"));
    let exists = |p: &&Path| !matches!(std::fs::symlink_metadata(p), Err(e) if e.kind() == std::io::ErrorKind::NotFound);
    let Some(path) = config_path.or_else(|| default.as_deref().filter(exists)) else {
        let name = cwd
            .file_name()
            .map_or("repo".to_string(), |n| n.to_string_lossy().into_owned());
        return Ok(Config {
            repos: vec![repo(name, cwd.to_path_buf())],
            plates: Vec::new(),
            formats: Vec::new(),
            private: BTreeMap::new(),
            repositories: BTreeMap::new(),
            collection: None,
            unconfigured: true,
            font: None,
            public: Vec::new(),
            sessions: Vec::new(),
            checks: Vec::new(),
        });
    };
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let file = agora_json::parse(&text)
        .map_err(|e| e.to_string())
        .and_then(|v| File::from_json(&v).map_err(|e| e.to_string()))
        .map_err(|e| format!("bad configuration {}: {e}", path.display()))?;
    let public = file
        .repos
        .iter()
        .filter(|e| e.public)
        .map(|e| e.name.clone())
        .collect();
    let private = file
        .repos
        .iter()
        .filter(|e| !e.private.is_empty())
        .map(|e| {
            let paths = e
                .private
                .iter()
                .cloned()
                .collect::<std::collections::BTreeSet<_>>();
            (e.name.clone(), paths.into_iter().collect())
        })
        .collect();
    let checks = file
        .repos
        .iter()
        .filter_map(|e| {
            Some(Gate {
                repo: e.name.clone(),
                command: e.check.clone()?,
            })
        })
        .collect();
    let repositories = file
        .repos
        .iter()
        .filter_map(|entry| {
            entry
                .repository
                .as_ref()
                .map(|logical| (entry.name.clone(), logical.clone()))
        })
        .collect();
    Ok(Config {
        collection: file.collection,
        unconfigured: false,
        private,
        repositories,
        repos: file
            .repos
            .into_iter()
            .map(|e| repo(e.name, expand(&e.path, home)))
            .collect(),
        plates: file.plates,
        formats: file.formats,
        font: file.font.map(|f| expand(&f, home)),
        public,
        sessions: file.sessions.iter().map(|f| expand(f, home)).collect(),
        checks,
    })
}

/// Expands a leading `~/` from the home directory.
pub fn expand(path: &str, home: Option<&Path>) -> PathBuf {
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
        let r = load(None, None, Path::new("/some/where"))
            .expect("loads")
            .repos;
        assert_eq!(r[0].name, "where");
    }

    /// Loads configuration text from a file of its own, with `home` for `~`.
    fn load_home(text: &str, home: Option<&Path>) -> Result<Config, String> {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("agora-config-p{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let file = dir.join("c.json");
        std::fs::write(&file, text).expect("write");
        let r = load(Some(&file), home, &dir);
        std::fs::remove_dir_all(&dir).expect("cleanup");
        r
    }

    fn load_text(text: &str) -> Result<Config, String> {
        load_home(text, None)
    }

    #[test]
    fn errors_name_the_path() {
        let text = r#"{"v":1,"repos":[{"name":"a","path":"x"},{"name":"b","path":3}]}"#;
        let err = load_text(text).expect_err("is bad");
        assert!(err.contains("repos[1].path: expected a string"), "{err}");
    }

    #[test]
    fn two_repositories_cannot_share_a_name() {
        let text = r#"{"v":1,"repos":[{"name":"a","path":"x"},{"name":"b","path":"y"},{"name":"a","path":"z"}]}"#;
        let err = load_text(text).expect_err("is bad");
        assert!(
            err.contains("repos[2].name: repos[0] is already named a"),
            "{err}"
        );
        let near = r#"{"v":1,"repos":[{"name":"a","path":"x"},{"name":"A","path":"x"},{"name":"a/b","path":"x"}]}"#;
        assert_eq!(load_text(near).expect("loads").repos.len(), 3);
    }

    #[test]
    fn reads_a_file() {
        let text = r#"{"v":1,"repos":[{"name":"a","path":"~/nope"}]}"#;
        let r = load_home(text, Some(Path::new("/h"))).expect("loads").repos;
        assert_eq!(
            (r[0].name.as_str(), r[0].path.as_path()),
            ("a", Path::new("/h/nope"))
        );
    }

    fn with_plates(plates: &str) -> String {
        format!(r#"{{"v":1,"repos":[{{"name":"a","path":"x"}}],"plates":{plates}}}"#)
    }

    #[test]
    fn plates_in_both_forms() {
        let c = load_text(&with_plates(
            r#"{"a":{"core":1,"daemon":{"layer":4,"kind":"machine"},"bare":{"layer":2}}}"#,
        ))
        .expect("loads");
        let get = |n: &str| c.plates.iter().find(|p| p.name == n).expect("plate");
        assert_eq!((get("core").layer, get("core").kind.clone()), (1, None));
        assert_eq!(get("daemon").layer, 4);
        assert_eq!(get("daemon").kind.as_deref(), Some("machine"));
        assert_eq!(get("bare").kind, None);
        let facts = plate_facts(&c.plates);
        assert_eq!(facts.len(), 4);
        assert!(facts.iter().all(|f| f.source == "config"));
        assert!(
            facts
                .iter()
                .any(|f| f.subject == "crate:a/daemon" && f.key == "plate.kind")
        );
    }

    #[test]
    fn the_font_is_an_optional_path_with_home_expanded() {
        let none = load_text(r#"{"v":1,"repos":[{"name":"a","path":"x"}]}"#).expect("loads");
        assert_eq!(none.font, None);
        let text = r#"{"v":1,"repos":[{"name":"a","path":"x"}],"font":"~/f/Face.woff2"}"#;
        let some = load_text(text).expect("loads");
        assert_eq!(some.font, Some(PathBuf::from("~/f/Face.woff2")));
        let c = load_home(text, Some(Path::new("/h"))).expect("loads");
        assert_eq!(c.font, Some(PathBuf::from("/h/f/Face.woff2")));
    }

    #[test]
    fn a_font_that_is_not_a_string_names_the_path() {
        let err =
            load_text(r#"{"v":1,"repos":[{"name":"a","path":"x"}],"font":3}"#).expect_err("is bad");
        assert!(err.contains("font: expected a string"), "{err}");
    }

    #[test]
    fn a_repository_can_name_its_check() {
        let text = r#"{"v":1,"repos":[{"name":"a","path":"x","check":"gate.sh a"},{"name":"b","path":"y"}]}"#;
        let gate = Gate {
            repo: "a".into(),
            command: "gate.sh a".into(),
        };
        assert_eq!(load_text(text).expect("loads").checks, [gate]);
        let text = r#"{"v":1,"repos":[{"name":"a","path":"x","check":" "}]}"#;
        let err = load_text(text).expect_err("is bad");
        assert!(err.contains("repos[0].check: expected a command"), "{err}");
    }

    #[test]
    fn a_repository_can_be_public() {
        let text = r#"{"v":1,"repos":[{"name":"a","path":"x","public":true},{"name":"b","path":"y"},{"name":"c","path":"z","public":false}]}"#;
        assert_eq!(load_text(text).expect("loads").public, ["a"]);
    }

    #[test]
    fn public_that_is_not_a_boolean_names_the_path() {
        let text = r#"{"v":1,"repos":[{"name":"a","path":"x","public":"yes"}]}"#;
        let err = load_text(text).expect_err("is bad");
        assert!(err.contains("repos[0].public: expected a boolean"), "{err}");
    }

    #[test]
    fn session_folders_expand_home() {
        let text = r#"{"v":1,"repos":[],"sessions":["~/records","/abs"]}"#;
        let c = load_home(text, Some(Path::new("/h"))).expect("loads");
        assert_eq!(
            c.sessions,
            vec![PathBuf::from("/h/records"), PathBuf::from("/abs")]
        );
    }

    #[test]
    fn no_plates_is_fine() {
        let c = load_text(r#"{"v":1,"repos":[{"name":"a","path":"x"}]}"#).expect("loads");
        assert!(c.plates.is_empty());
    }

    #[test]
    fn plate_errors_name_the_path() {
        let err = |p: &str| load_text(&with_plates(p)).expect_err("is bad");
        assert!(
            err(r#"{"a":{"core":8}}"#).contains("plates.a.core: layer must be 0 to 7"),
            "{}",
            err(r#"{"a":{"core":8}}"#)
        );
        assert!(err(r#"{"a":{"core":-1}}"#).contains("plates.a.core: layer must be 0 to 7"));
        assert!(
            err(r#"{"a":{"core":{"layer":9}}}"#).contains("plates.a.core: layer must be 0 to 7")
        );
        assert!(
            err(r#"{"a":{"core":{"layer":1,"kind":"nope"}}}"#)
                .contains("plates.a.core.kind: unknown kind nope")
        );
        assert!(
            err(r#"{"a":{"b/core":1}}"#).contains("plates.a.b/core: a crate name has no slash")
        );
        assert!(err(r#"{"zzz":{"core":1}}"#).contains("plates.zzz: not a repository in repos"));
        assert!(
            err(r#"{"a":{"core":{"kind":"tool"}}}"#).contains("plates.a.core.layer: missing field")
        );
    }
}
