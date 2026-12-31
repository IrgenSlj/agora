//! Reads the crates of a Cargo workspace with `cargo metadata`, offline and locked.

use crate::start::{failed, run};
use crate::{RepoConfig, Source, SourceError, present, remote, rust, source_text};
use agora_model::agora_json::{self, Object};
use agora_model::{Fact, Value, Vocab, json, now_rfc3339};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The Cargo source.
pub struct Cargo;

/// What a missing member reads as.
static NULL: Value = Value::Null;

/// A member of an object, or `null` when there is none.
fn field<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or(&NULL)
}

/// Target kinds that say nothing about what a crate is.
const IGNORED_TARGETS: [&str; 4] = ["test", "example", "bench", "custom-build"];

impl Source for Cargo {
    fn name(&self) -> &'static str {
        "cargo"
    }

    fn scan(&self, repo: &RepoConfig) -> Result<Vec<Fact>, SourceError> {
        self.scan_paths(repo, &|_| true)
    }
}

impl Cargo {
    /// Read the workspace with a predicate on repository-relative source paths.
    /// Callers may exclude files from the item and module inventory. A manifest or
    /// target excluded by the predicate invalidates the package scope.
    pub fn scan_paths(
        &self,
        repo: &RepoConfig,
        allow: &dyn Fn(&Path) -> bool,
    ) -> Result<Vec<Fact>, SourceError> {
        let manifest = repo.path.join("Cargo.toml");
        if present(&manifest, std::fs::symlink_metadata(&manifest))?.is_none() {
            return Ok(Vec::new());
        }
        let root = canonical(&repo.path)?;
        verify_path(&root, &manifest, allow)?;
        let at = now_rfc3339();
        let repo_subject = format!("repo:{}", repo.name);
        let meta = metadata(&manifest)?;
        let packages = field(&meta, "packages")
            .as_array()
            .ok_or_else(|| missing("packages"))?;
        let workspace = field(&meta, "workspace_root")
            .as_str()
            .ok_or_else(|| missing("workspace root"))?;
        if canonical(Path::new(workspace))? != root {
            return Err(SourceError::Parse(
                "configure the workspace root instead of a member directory".into(),
            ));
        }
        // Every package is checked here, before any module name or source text is read.
        let workspace = Workspace {
            repo: &repo.name,
            dirs: members(packages, &root, allow)?,
            root,
            allow,
            vocab: Vocab::builtin(),
        };

        let count = json!(packages.len());
        let mut facts = vec![Fact::new(
            &repo_subject,
            "cargo.packages",
            count,
            "cargo",
            &at,
        )];
        for p in packages {
            let Some(name) = field(p, "name").as_str() else {
                continue;
            };
            let subject = format!("crate:{}/{name}", repo.name);
            for (key, value) in workspace.package(p, name)? {
                let source = if key.starts_with("rust.") {
                    "rust"
                } else {
                    "cargo"
                };
                facts.push(Fact::new(&subject, key, value, source, &at));
            }
        }
        Ok(facts)
    }
}

fn missing(what: &str) -> SourceError {
    SourceError::Parse(format!("cargo metadata has no {what}"))
}

/// What `cargo metadata` says of the workspace at `manifest`, without its dependencies.
fn metadata(manifest: &Path) -> Result<Value, SourceError> {
    let absolute = std::path::absolute(manifest).map_err(|e| SourceError::Read {
        path: manifest.to_path_buf(),
        message: e.to_string(),
    })?;
    // From the top of the disk, not from the folder: a toolchain file there may name a
    // program to start in place of `cargo`.
    let top = absolute.ancestors().last().unwrap_or(&absolute);
    let of = absolute.to_string_lossy();
    let ran = run(
        "cargo",
        &[
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--offline",
            "--locked",
            "--manifest-path",
            &of,
        ],
        top,
    )?;
    if !ran.ok {
        return Err(failed("cargo metadata", &ran));
    }
    agora_json::parse(&ran.stdout).map_err(|e| SourceError::Parse(e.to_string()))
}

/// The directory of every workspace package with its name, to tell dependencies inside the
/// workspace from others. A package that reaches outside `root` or that `allow` excludes is
/// an error.
fn members(
    packages: &[Value],
    root: &Path,
    allow: &dyn Fn(&Path) -> bool,
) -> Result<BTreeMap<PathBuf, String>, SourceError> {
    let mut dirs = BTreeMap::new();
    for p in packages {
        let name = field(p, "name")
            .as_str()
            .ok_or_else(|| missing("package name"))?;
        let dir = manifest_dir(p).ok_or_else(|| missing("manifest path"))?;
        verify_path(root, &dir.join("Cargo.toml"), allow)?;
        let src = dir.join("src");
        if present(&src, std::fs::symlink_metadata(&src))?.is_some() {
            inside(root, &src)?;
        }
        for target in field(p, "targets").as_array().into_iter().flatten() {
            let path = field(target, "src_path")
                .as_str()
                .ok_or_else(|| missing("target path"))?;
            verify_path(root, Path::new(path), allow)?;
        }
        dirs.insert(dir, name.to_string());
    }
    Ok(dirs)
}

/// What is told of one package: a key and its value.
type Told = (&'static str, Value);

/// A workspace whose packages are all checked.
struct Workspace<'a> {
    repo: &'a str,
    root: PathBuf,
    /// Each package's directory and name.
    dirs: BTreeMap<PathBuf, String>,
    allow: &'a dyn Fn(&Path) -> bool,
    vocab: Vocab,
}

impl Workspace<'_> {
    /// All that is told of the package `p`, called `name`.
    fn package(&self, p: &Value, name: &str) -> Result<Vec<Told>, SourceError> {
        let mut told = vec![
            ("cargo.version", field(p, "version").clone()),
            ("cargo.description", field(p, "description").clone()),
            ("cargo.license", field(p, "license").clone()),
            ("cargo.edition", field(p, "edition").clone()),
        ];
        if field(p, "rust_version").as_str().is_some() {
            told.push(("cargo.rust_version", field(p, "rust_version").clone()));
        }
        told.push(("cargo.targets", json!(targets(p))));
        if let Some(modules) = modules(p, &self.root, self.allow)? {
            told.push(("cargo.modules", json!(modules)));
        }
        self.plate(p, name, &mut told)?;
        // A development dependency can affect this package's tests. Keep its
        // declaration without adding a use to the map or the outside count.
        let mut mapped = Vec::new();
        for d in field(p, "dependencies").as_array().into_iter().flatten() {
            if let Some(value) = evidence(d, &self.root) {
                told.push(("cargo.dep", value));
            }
            if field(d, "kind").is_null() || field(d, "kind").as_str() == Some("build") {
                mapped.push(d);
            }
        }
        let third_party = mapped.iter().filter(|d| !field(d, "source").is_null());
        told.push(("cargo.third_party", json!(third_party.count())));
        let dir = manifest_dir(p).unwrap_or_default();
        let rel = dir.strip_prefix(&self.root).map_err(|_| outside())?;
        let rel = if rel.as_os_str().is_empty() {
            Path::new(".")
        } else {
            rel
        };
        let rel = rel.to_string_lossy().into_owned();
        told.push(("cargo.manifest_dir", json!(rel)));
        if let Some((items, lines)) = read_items(&dir, &self.root, self.allow)? {
            told.push(("rust.items", items));
            told.push(("rust.lines", json!(lines)));
        }
        for d in mapped {
            self.uses(d, &mut told);
        }
        Ok(told)
    }

    /// The layer and the kind that the package says it has.
    fn plate(&self, p: &Value, name: &str, told: &mut Vec<Told>) -> Result<(), SourceError> {
        let plate = field(field(p, "metadata"), "agora");
        let invalid =
            |what: &str| SourceError::Parse(format!("{name} has an invalid Agora {what}"));
        if let Some(value) = plate.get("layer") {
            if self.vocab.package_layer(value).is_none() {
                return Err(invalid("layer"));
            }
            told.push(("cargo.layer", value.clone()));
        }
        if let Some(value) = plate.get("kind") {
            if value
                .as_str()
                .is_none_or(|k| !self.vocab.is_package_kind(k))
            {
                return Err(invalid("kind"));
            }
            told.push(("cargo.kind", value.clone()));
        }
        Ok(())
    }

    /// What the dependency `d` adds to the map: a Git address, a package of this workspace
    /// or a folder outside it.
    fn uses(&self, d: &Value, told: &mut Vec<Told>) {
        let from = field(d, "source").as_str().unwrap_or_default();
        if let (true, Some(address), Some(dep)) = (
            from.starts_with("git+"),
            remote::address(from),
            field(d, "name").as_str(),
        ) {
            told.push(("cargo.uses_git", json!(format!("{address}#{dep}"))));
        }
        let Some(path) = field(d, "path").as_str() else {
            return;
        };
        let path = std::fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path));
        told.push(match self.dirs.get(&path) {
            Some(dep) => ("cargo.uses", json!(format!("crate:{}/{dep}", self.repo))),
            None => (
                "cargo.uses_path",
                json!(path.to_string_lossy().into_owned()),
            ),
        });
    }
}

/// The kinds of target that `p` builds, each once and in order.
fn targets(p: &Value) -> Vec<&str> {
    let targets = field(p, "targets").as_array().into_iter().flatten();
    let mut targets: Vec<&str> = targets
        .flat_map(|t| field(t, "kind").as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .filter(|k| !IGNORED_TARGETS.contains(k))
        .collect();
    targets.sort_unstable();
    targets.dedup();
    targets
}

/// How a path or Git dependency was declared, kept apart from the edge it makes: the
/// package asked for, the local name, `normal`, `build` or `dev`, the optional flag, the
/// platform condition and where it comes from: a folder written from the repository's
/// root, or a Git address and its pin (`rev=…`, `tag=…` or `branch=…`). `None` for a
/// registry dependency.
fn evidence(d: &Value, root: &Path) -> Option<Value> {
    let package = field(d, "name").as_str()?;
    let from = match (field(d, "path").as_str(), field(d, "source").as_str()) {
        (Some(path), _) => {
            let path = std::fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path));
            ("path", relative(root, &path))
        }
        (None, Some(source)) if source.starts_with("git+") => ("git", remote::address(source)?),
        _ => return None,
    };
    let text = |key| field(d, key).as_str();
    let mut evidence = Object::new()
        .with("package", package)
        .with("name", text("rename").unwrap_or(package))
        .with("kind", text("kind").unwrap_or("normal"))
        .with("optional", field(d, "optional").as_bool() == Some(true))
        .with("when", text("target"))
        .with(from.0, from.1);
    if from.0 == "git" {
        let pin = text("source")
            .and_then(|s| s.split_once('?'))
            .map(|(_, q)| q);
        evidence = evidence.with("pin", pin.map(|q| q.split('#').next().unwrap_or(q)));
    }
    Some(Value::Object(evidence))
}

/// `path` written from `root`, both absolute, with `/` between parts: `alpha`, or
/// `../kit/core` for a folder beside the repository. The log then holds no machine's folders.
fn relative(root: &Path, path: &Path) -> String {
    let (a, b): (Vec<_>, Vec<_>) = (root.components().collect(), path.components().collect());
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let up = std::iter::repeat_n("..".to_string(), a.len() - same);
    let down = b[same..]
        .iter()
        .map(|c| c.as_os_str().to_string_lossy().into_owned());
    let parts: Vec<String> = up.chain(down).collect();
    if parts.is_empty() {
        ".".into()
    } else {
        parts.join("/")
    }
}

/// The public items of every file under a crate's `src/` folder, and the lines in those files.
/// `None` when the crate has no `src/` folder.
fn read_items(
    dir: &Path,
    root: &Path,
    allow: &dyn Fn(&Path) -> bool,
) -> Result<Option<(Value, usize)>, SourceError> {
    let src = dir.join("src");
    if !src.is_dir() {
        return Ok(None);
    }
    let approved_src = canonical(&src)?;
    if !allowed(root, &src, allow) || !allowed(root, &approved_src, allow) {
        return Ok(None);
    }
    let mut found: Vec<(String, u32, String, &'static str)> = Vec::new();
    let mut lines = 0;
    let include = |rel: &Path| {
        allowed(root, &src.join(rel), allow) && allowed(root, &approved_src.join(rel), allow)
    };
    for rel in rust::files_matching(&src, &include)? {
        let Some(text) = source_text(&src.join(&rel))? else {
            continue;
        };
        lines += text.lines().count();
        let path = format!("src/{}", rel.to_string_lossy().replace('\\', "/"));
        for item in rust::items(&text) {
            found.push((path.clone(), item.line, item.name, item.kind));
        }
    }
    found.sort();
    let list = found
        .into_iter()
        .map(|(path, line, name, kind)| {
            let mut o = Object::new();
            o.insert("kind", kind);
            o.insert("name", name);
            o.insert("path", path);
            o.insert("line", line);
            Value::Object(o)
        })
        .collect::<Vec<_>>();
    Ok(Some((Value::Array(list), lines)))
}

fn canonical(path: &Path) -> Result<PathBuf, SourceError> {
    std::fs::canonicalize(path).map_err(|e| SourceError::Read {
        path: path.into(),
        message: e.to_string(),
    })
}

fn outside() -> SourceError {
    SourceError::Parse("workspace file outside configured repository".into())
}

fn inside(root: &Path, path: &Path) -> Result<(), SourceError> {
    if !canonical(path)?.starts_with(root) {
        return Err(outside());
    }
    Ok(())
}

fn allowed(root: &Path, path: &Path, allow: &dyn Fn(&Path) -> bool) -> bool {
    path.strip_prefix(root).is_ok_and(allow)
}

fn verify_path(root: &Path, path: &Path, allow: &dyn Fn(&Path) -> bool) -> Result<(), SourceError> {
    let path_on_disk = canonical(path)?;
    if !path_on_disk.starts_with(root) {
        return Err(outside());
    }
    if (path.starts_with(root) && !allowed(root, path, allow))
        || !allowed(root, &path_on_disk, allow)
    {
        return Err(SourceError::Parse(
            "workspace manifest or target outside the selected source scope".into(),
        ));
    }
    Ok(())
}

/// The canonical directory holding a package's manifest.
fn manifest_dir(package: &Value) -> Option<PathBuf> {
    let manifest = Path::new(field(package, "manifest_path").as_str()?);
    std::fs::canonicalize(manifest.parent()?).ok()
}

/// Target kinds that make a library.
const LIB_KINDS: [&str; 6] = ["lib", "rlib", "dylib", "cdylib", "staticlib", "proc-macro"];

/// The module names beside the root of a package's library, or of its first
/// binary when it has no library. `None` when it has neither.
fn modules(
    package: &Value,
    scope: &Path,
    allow: &dyn Fn(&Path) -> bool,
) -> Result<Option<Vec<String>>, SourceError> {
    let Some(targets) = field(package, "targets").as_array() else {
        return Ok(None);
    };
    let has = |wanted: &dyn Fn(&str) -> bool| {
        targets.iter().find(|t| {
            field(t, "kind")
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .any(wanted)
        })
    };
    let root = has(&|k| LIB_KINDS.contains(&k))
        .or_else(|| has(&|k| k == "bin"))
        .and_then(|t| field(t, "src_path").as_str())
        .map(Path::new);
    match root.and_then(|r| Some((r.parent()?, r.file_name()?))) {
        Some((dir, file)) => list_modules(dir, file, scope, allow).map(Some),
        None => Ok(None),
    }
}

/// File names that start a crate, never a module.
const ROOTS: [&str; 2] = ["lib.rs", "main.rs"];

/// The top-level modules in a source directory: `x.rs` files and folders holding
/// at least one `.rs` file. Crate roots (`lib.rs`, `main.rs`, the target's own
/// file) and the `bin` folder hold programs, not modules. Reads names only.
fn list_modules(
    dir: &Path,
    root: &std::ffi::OsStr,
    scope: &Path,
    allow: &dyn Fn(&Path) -> bool,
) -> Result<Vec<String>, SourceError> {
    let mut names = Vec::new();
    let on_disk = canonical(dir)?;
    for path in paths_in(dir)? {
        let rel = path.strip_prefix(dir).expect("directory entry");
        if (path.starts_with(scope) && !allowed(scope, &path, allow))
            || !allowed(scope, &on_disk.join(rel), allow)
        {
            continue;
        }
        let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            continue;
        };
        if path.is_symlink() {
            continue;
        }
        if ROOTS.contains(&name.as_str()) || (name == "bin" && path.is_dir()) {
            continue;
        }
        if path.is_dir() {
            let is_rs = |p: &PathBuf| p.extension().is_some_and(|x| x == "rs");
            if paths_in(&path)?.iter().any(|entry| {
                is_rs(entry)
                    && !entry.is_symlink()
                    && (!entry.starts_with(scope) || allowed(scope, entry, allow))
                    && allowed(
                        scope,
                        &on_disk.join(entry.strip_prefix(dir).expect("module entry")),
                        allow,
                    )
            }) {
                names.push(name);
            }
        } else if path.file_name() != Some(root)
            && let Some(stem) = name.strip_suffix(".rs")
        {
            names.push(stem.to_string());
        }
    }
    names.sort();
    names.dedup();
    Ok(names)
}

/// Everything in a folder; nothing when it is not there.
fn paths_in(dir: &Path) -> Result<Vec<PathBuf>, SourceError> {
    let Some(entries) = present(dir, std::fs::read_dir(dir))? else {
        return Ok(Vec::new());
    };
    let paths: std::io::Result<Vec<PathBuf>> = entries.map(|e| Ok(e?.path())).collect();
    Ok(present(dir, paths)?.unwrap_or_default())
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
        assert_eq!(all(&f, a, "cargo.edition"), [json!("2024")]);
        assert_eq!(all(&f, a, "cargo.rust_version"), [json!("1.95")]);
        assert_eq!(all(&f, b, "cargo.edition"), [json!("2024")]);
        assert!(all(&f, b, "cargo.rust_version").is_empty());
        assert_eq!(all(&f, a, "cargo.layer"), [json!(0)]);
        assert_eq!(all(&f, a, "cargo.kind"), [json!("component")]);
        assert_eq!(all(&f, a, "cargo.targets"), [json!(["lib"])]);
        assert_eq!(all(&f, a, "cargo.manifest_dir"), [json!("alpha")]);
        assert_eq!(all(&f, b, "cargo.description"), [Value::Null]);
        assert_eq!(all(&f, b, "cargo.targets"), [json!(["bin", "lib"])]);
        assert!(all(&f, b, "cargo.layer").is_empty());
        assert_eq!(all(&f, b, "cargo.uses"), [json!("crate:fx/alpha")]);
        assert_eq!(all(&f, b, "cargo.third_party"), [json!(0)]);
        let [dep] = &all(&f, b, "cargo.dep")[..] else {
            panic!("one declaration");
        };
        let text = |key| dep.get(key).and_then(Value::as_str);
        assert_eq!(
            (text("package"), text("name")),
            (Some("alpha"), Some("alpha"))
        );
        assert_eq!((text("kind"), text("when")), (Some("normal"), None));
        assert_eq!(dep.get("optional"), Some(&json!(false)));
        assert!(
            text("path").is_some_and(|p| p.ends_with("alpha")),
            "{dep:?}"
        );
        assert!(all(&f, a, "cargo.dep").is_empty());
    }

    #[test]
    fn a_folder_is_written_from_the_repository_root() {
        let root = Path::new("/w/kit");
        assert_eq!(relative(root, Path::new("/w/kit/core")), "core");
        assert_eq!(relative(root, Path::new("/w/app/one")), "../app/one");
        assert_eq!(relative(root, root), ".");
    }

    #[test]
    fn reads_the_public_items() {
        let f = fixture();
        let items = all(&f, "crate:fx/alpha", "rust.items");
        assert_eq!(items.len(), 1);
        let list = items[0].as_array().expect("an array");
        assert!(!list.is_empty());
        let first = &list[0];
        for key in ["kind", "name", "path", "line"] {
            assert!(first.get(key).is_some(), "{key}");
        }
        assert!(
            first
                .get("path")
                .and_then(Value::as_str)
                .is_some_and(|p| p.starts_with("src/"))
        );
        let lines = all(&f, "crate:fx/alpha", "rust.lines");
        assert!(lines[0].as_u64().is_some_and(|n| n > 0));
        assert!(
            f.iter()
                .filter(|f| f.key.starts_with("rust."))
                .all(|f| f.source == "rust")
        );
    }

    #[test]
    fn lists_the_modules() {
        let f = fixture();
        assert_eq!(
            all(&f, "crate:fx/alpha", "cargo.modules"),
            [json!(["extra", "util"])]
        );
        assert_eq!(
            all(&f, "crate:fx/beta", "cargo.modules"),
            [json!(Vec::<String>::new())]
        );
    }

    #[test]
    fn folders_without_rust_files_are_not_modules() {
        let dir = std::env::temp_dir().join(format!("agora-modules-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("bare")).expect("temp dir");
        std::fs::create_dir_all(dir.join("full")).expect("temp dir");
        std::fs::write(dir.join("full/mod.rs"), "").expect("write");
        std::fs::write(dir.join("lib.rs"), "").expect("write");
        std::fs::write(dir.join("a.rs"), "").expect("write");
        std::fs::write(dir.join("notes.txt"), "").expect("write");
        let got = list_modules(
            &dir,
            std::ffi::OsStr::new("lib.rs"),
            &canonical(&dir).unwrap(),
            &|_| true,
        )
        .expect("reads");
        std::fs::remove_dir_all(&dir).expect("cleanup");
        assert_eq!(got, ["a", "full"]);
    }

    #[test]
    fn a_broken_manifest_is_an_error() {
        let dir = std::env::temp_dir().join(format!("agora-cargo-bad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        std::fs::write(dir.join("Cargo.toml"), "[package\n").expect("write");
        let got = Cargo.scan(&RepoConfig {
            name: "x".into(),
            path: dir.clone(),
        });
        std::fs::remove_dir_all(&dir).expect("cleanup");
        assert!(matches!(got, Err(SourceError::Failed(_))), "{got:?}");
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
