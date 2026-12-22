//! A repository's practice files, read for `agora practice`: the workspace manifest, the
//! toolchain file, the agent instructions, the CI workflows, each crate's Rust files and the
//! Markdown docs. Nothing is built or run, and nothing is followed through a link. The rules
//! over them are in `agora-work`.

use std::path::Path;

mod targets;
use targets::{may_test, targets};

/// Larger files are not read.
const MOST_BYTES: u64 = 1 << 20;
/// How deep the walk for source files goes below a crate or `docs/`.
const MOST_DEPTH: usize = 8;

/// What one repository holds, read at the edge.
#[derive(Default)]
pub struct Files {
    /// The root `Cargo.toml`.
    pub manifest: Option<String>,
    /// Whether a toolchain file pins the compiler.
    pub toolchain: bool,
    /// The root `AGENTS.md`.
    pub agents: Option<String>,
    /// CI workflows: file name and text.
    pub workflows: Vec<(String, String)>,
    /// Integration-test files per crate, as Cargo finds them: `tests/*.rs` and `tests/*/main.rs`.
    pub tests: Vec<(String, usize)>,
    /// Each crate's own manifest: crate name and text.
    pub members: Vec<(String, String)>,
    /// Each crate's library and programs, and whether a full test starts it for nothing.
    pub targets: Vec<(String, bool)>,
    /// Hand-written files: each crate's Rust files and the Markdown at the root and in `docs/`,
    /// with their lines and bytes.
    pub sizes: Vec<(String, usize, u64)>,
}

/// Reads what the rules need from one repository. Links, folders that cannot be listed and
/// files over 1 MiB count as absent.
pub fn read(root: &Path, crates: &[(String, String)]) -> Files {
    let workflows = workflows(root);
    let crates: Vec<_> = crates
        .iter()
        .filter_map(|(name, dir)| Some((name, directory(root, dir)?)))
        .collect();
    let tests = crates
        .iter()
        .map(|&(name, ref dir)| {
            let folder = dir.join("tests");
            let n = list(&folder)
                .iter()
                .filter(|e| {
                    let p = folder.join(e);
                    (e.ends_with(".rs") && plain(&p))
                        || (is_directory(&p) && plain(&p.join("main.rs")))
                })
                .count();
            (name.clone(), n)
        })
        .collect();
    let members: Vec<(String, String)> = crates
        .iter()
        .filter_map(|&(name, ref dir)| Some((name.clone(), text(&dir.join("Cargo.toml"))?)))
        .collect();
    let mut found = Vec::new();
    for &(name, ref dir) in &crates {
        let Some((_, manifest)) = members.iter().find(|(n, _)| n == name) else {
            continue;
        };
        for t in targets(name, dir, manifest) {
            found.push((format!("{name} {}", t.name), !t.off && !may_test(&t.root)));
        }
    }
    let mut sizes = std::collections::BTreeMap::new();
    for (_, dir) in crates {
        walk(root, &dir, "rs", 0, &mut sizes);
    }
    for name in list(root).iter().filter(|n| n.ends_with(".md")) {
        let path = root.join(name);
        if let Ok(meta) = std::fs::symlink_metadata(&path)
            && meta.is_file()
        {
            measure(root, &path, meta.len(), &mut sizes);
        }
    }
    walk(root, &root.join("docs"), "md", 0, &mut sizes);
    Files {
        manifest: text(&root.join("Cargo.toml")),
        toolchain: plain(&root.join("rust-toolchain.toml")) || plain(&root.join("rust-toolchain")),
        agents: text(&root.join("AGENTS.md")),
        workflows,
        tests,
        members,
        targets: found,
        sizes: sizes.into_iter().map(|(p, (l, b))| (p, l, b)).collect(),
    }
}

type Sizes = std::collections::BTreeMap<String, (usize, u64)>;

/// Adds the files with this extension below `folder`; hidden folders, `target`, `node_modules`
/// and links are skipped.
fn walk(root: &Path, folder: &Path, ext: &str, depth: usize, out: &mut Sizes) {
    if depth > MOST_DEPTH {
        return;
    }
    for name in list(folder) {
        if name.starts_with('.') || name == "target" || name == "node_modules" {
            continue;
        }
        let path = folder.join(&name);
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.is_dir() {
            walk(root, &path, ext, depth + 1, out);
        } else if meta.is_file() && path.extension().is_some_and(|e| e == ext) {
            measure(root, &path, meta.len(), out);
        }
    }
}

/// One file's lines and bytes, under its path from the repository root. Lines are counted
/// only up to 1 MiB; past that the bytes alone are over the limit.
fn measure(root: &Path, path: &Path, bytes: u64, out: &mut Sizes) {
    let lines = match bytes <= MOST_BYTES {
        true => std::fs::read(path).map_or(0, |b| {
            b.iter().filter(|&&c| c == b'\n').count()
                + usize::from(!b.is_empty() && !b.ends_with(b"\n"))
        }),
        false => 0,
    };
    let name = path.strip_prefix(root).unwrap_or(path);
    out.insert(name.to_string_lossy().into_owned(), (lines, bytes));
}

/// Check each component before descending. Checking just the last one would
/// still allow a linked parent to redirect the read outside the repository.
/// The workflow files, as (file name, text), sorted by name.
pub fn workflows(root: &Path) -> Vec<(String, String)> {
    directory(root, ".github/workflows").map_or_else(Vec::new, |folder| {
        list(&folder)
            .into_iter()
            .filter(|n| n.ends_with(".yml") || n.ends_with(".yaml"))
            .filter_map(|name| text(&folder.join(&name)).map(|body| (name, body)))
            .collect()
    })
}

fn directory(root: &Path, relative: &str) -> Option<std::path::PathBuf> {
    use std::path::Component;
    let mut path = root.to_path_buf();
    for component in Path::new(relative).components() {
        match component {
            Component::CurDir => continue,
            Component::Normal(name) => path.push(name),
            _ => return None,
        }
        if !is_directory(&path) {
            return None;
        }
    }
    Some(path)
}

fn is_directory(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

/// A regular file in a directory already checked above.
fn plain(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file())
}

fn text(path: &Path) -> Option<String> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    (meta.is_file() && meta.len() <= MOST_BYTES)
        .then(|| std::fs::read_to_string(path).ok())
        .flatten()
}

/// The names in a real folder, sorted; none when it is missing or a link.
fn list(folder: &Path) -> Vec<String> {
    if !is_directory(folder) {
        return Vec::new();
    }
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .collect();
    names.sort();
    names
}
