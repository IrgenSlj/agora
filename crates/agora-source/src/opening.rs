//! Reads how crates open now, and how each opened when its description was last written.

use crate::{SourceError, failed, present, run};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// The first paragraph of a crate's opening comment, at two moments.
#[derive(Debug, PartialEq, Eq)]
pub struct Opening {
    /// The crate's folder, as it was asked for.
    pub dir: String,
    /// At the last commit that wrote the crate's description.
    pub then: String,
    /// In the working tree.
    pub now: String,
}

/// Where a crate's opening comment stands: the first of these that is there.
const ROOTS: [&str; 2] = ["src/lib.rs", "src/main.rs"];

/// Reads the crates in `dirs`, folders below `root` in a repository that has a commit. Two Git
/// calls, however many crates. A crate with no opening comment at either moment is left out, as
/// is one whose description Git has not seen.
pub fn openings(root: &Path, dirs: &[&str]) -> Result<Vec<Opening>, SourceError> {
    let written = descriptions_written(root)?;
    let mut asked = Vec::new();
    for &dir in dirs {
        let folder = dir.replace('\\', "/");
        let at = |file: &str| match folder.as_str() {
            "" | "." => file.to_string(),
            folder => format!("{folder}/{file}"),
        };
        let Some(commit) = written.get(&at("Cargo.toml")) else {
            continue;
        };
        for file in ROOTS {
            let path = root.join(dir).join(file);
            if let Some(bytes) = present(&path, std::fs::read(&path))? {
                let now = paragraph(&bytes);
                if !now.is_empty() {
                    let old = ROOTS.map(|file| format!("{commit}:./{}", at(file)));
                    asked.push((dir, now, old));
                }
                break;
            }
        }
    }
    let names: Vec<&str> = asked
        .iter()
        .flat_map(|(_, _, old)| old.iter().map(String::as_str))
        .collect();
    let blobs = blobs(root, &names)?;
    let found = asked.iter().zip(blobs.chunks(ROOTS.len()));
    Ok(found
        .filter_map(|((dir, now, _), old)| {
            let then = paragraph(old.iter().flatten().next()?);
            (!then.is_empty()).then(|| Opening {
                dir: (*dir).to_string(),
                then,
                now: now.clone(),
            })
        })
        .collect())
}

/// For each manifest, the newest commit that changed a `description` line in it.
fn descriptions_written(root: &Path) -> Result<BTreeMap<String, String>, SourceError> {
    let args = [
        "--no-optional-locks",
        "-c",
        "core.quotePath=false",
        "log",
        "-G^description *=",
        // Without this, a description reworded while merging is not seen.
        "--cc",
        "--no-renames",
        "--no-ext-diff",
        "--no-textconv",
        "--no-show-signature",
        "--relative",
        "--name-only",
        "--format=%x00%H",
        "HEAD",
        "--",
        "*Cargo.toml",
    ];
    let ran = run("git", &args, root)?;
    if !ran.ok {
        return Err(failed("git log", &ran));
    }
    let (mut commit, mut written) = ("", BTreeMap::new());
    for line in ran.stdout.lines().filter(|line| !line.is_empty()) {
        match line.strip_prefix('\0') {
            Some(hash) => commit = hash,
            // Newest first, so the first commit that names a manifest is the one.
            None => {
                written
                    .entry(line.to_string())
                    .or_insert_with(|| commit.to_string());
            }
        }
    }
    Ok(written)
}

/// The contents of each `commit:path`, `None` where that commit has no such file.
fn blobs(root: &Path, names: &[&str]) -> Result<Vec<Option<Vec<u8>>>, SourceError> {
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let spawn = |e: std::io::Error| SourceError::Spawn {
        program: "git",
        message: e.to_string(),
    };
    let mut child = Command::new("git")
        .args(["--no-optional-locks", "cat-file", "--batch"])
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(spawn)?;
    let mut input = child.stdin.take().expect("piped input");
    // The writer runs beside the reader, so a long list cannot fill both pipes.
    let out = std::thread::scope(|scope| {
        scope.spawn(move || names.iter().try_for_each(|name| writeln!(input, "{name}")));
        child.wait_with_output()
    })
    .map_err(spawn)?;
    let short = || SourceError::Parse("git cat-file stopped early".into());
    let (mut rest, mut found) = (&out.stdout[..], Vec::new());
    for _ in names {
        let end = rest.iter().position(|&b| b == b'\n').ok_or_else(short)?;
        let head = String::from_utf8_lossy(&rest[..end]);
        rest = &rest[end + 1..];
        let size = head
            .rsplit_once(" blob ")
            .and_then(|(_, size)| size.parse::<usize>().ok());
        if let Some(size) = size {
            found.push(Some(rest.get(..size).ok_or_else(short)?.to_vec()));
            rest = rest.get(size + 1..).ok_or_else(short)?;
        } else {
            found.push(None);
        }
    }
    Ok(found)
}

/// The first paragraph of the `//!` comment that opens a file, on one line.
fn paragraph(source: &[u8]) -> String {
    let text = String::from_utf8_lossy(source);
    let lines: Vec<&str> = text
        .lines()
        .skip_while(|line| line.trim().is_empty())
        .map_while(|line| line.strip_prefix("//!"))
        .map(str::trim)
        .take_while(|line| !line.is_empty())
        .collect();
    lines.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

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

    fn write(dir: &Path, file: &str, text: &str) {
        let path = dir.join(file);
        fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        fs::write(path, text).expect("write");
    }

    fn commit(dir: &Path) {
        sh(dir, &["add", "."]);
        sh(dir, &["commit", "-q", "-m", "step"]);
    }

    #[test]
    fn the_older_comment_is_the_one_beside_the_last_change_of_the_description() {
        let dir = std::env::temp_dir().join(format!("agora-opening-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        sh(&dir, &["init", "-q", "-b", "main"]);
        write(&dir, "a/Cargo.toml", "[package]\ndescription = \"One\"\n");
        write(&dir, "a/src/lib.rs", "//! One.\n\nfn f() {}\n");
        write(&dir, "b/Cargo.toml", "[package]\ndescription = \"B\"\n");
        write(&dir, "b/src/main.rs", "fn main() {}\n");
        commit(&dir);
        write(&dir, "a/Cargo.toml", "[package]\ndescription = \"Two\"\n");
        write(
            &dir,
            "a/src/lib.rs",
            "//! Two\n//! lines.\n//!\n//! More.\n",
        );
        commit(&dir);
        // A later change to the manifest that leaves the description alone does not count.
        write(
            &dir,
            "a/Cargo.toml",
            "[package]\ndescription = \"Two\"\nedition = \"2024\"\n",
        );
        write(&dir, "a/src/lib.rs", "//! Three.\n");
        commit(&dir);
        write(&dir, "a/src/lib.rs", "//! Four, not committed.\n");
        let found = openings(&dir, &["a", "b", "gone"]).expect("reads");
        // From a folder inside the repository the same crate has another path.
        let inside = openings(&dir.join("a"), &[""]).expect("reads");
        fs::remove_dir_all(&dir).expect("cleanup");
        let a = |dir: &str| Opening {
            dir: dir.into(),
            then: "Two lines.".into(),
            now: "Four, not committed.".into(),
        };
        assert_eq!(found, [a("a")]);
        assert_eq!(inside, [a("")]);
    }

    #[test]
    fn a_description_reworded_while_merging_counts() {
        let dir = std::env::temp_dir().join(format!("agora-opening-merge-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        sh(&dir, &["init", "-q", "-b", "main"]);
        write(&dir, "Cargo.toml", "[package]\ndescription = \"One\"\n");
        write(&dir, "src/lib.rs", "//! One.\n");
        commit(&dir);
        sh(&dir, &["checkout", "-q", "-b", "side"]);
        write(&dir, "note", "x\n");
        commit(&dir);
        sh(&dir, &["checkout", "-q", "main"]);
        write(&dir, "src/lib.rs", "//! Two.\n");
        commit(&dir);
        sh(&dir, &["merge", "-q", "--no-commit", "side"]);
        write(&dir, "Cargo.toml", "[package]\ndescription = \"Two\"\n");
        commit(&dir);
        let found = openings(&dir, &["."]).expect("reads");
        fs::remove_dir_all(&dir).expect("cleanup");
        assert_eq!(found[0].then, "Two.");
    }

    #[test]
    fn a_paragraph_ends_at_a_blank_comment_line_or_at_code() {
        assert_eq!(
            paragraph(b"\r\n//! One\r\n//! two.\r\n//!\r\n//! x\r\n"),
            "One two."
        );
        assert_eq!(paragraph(b"//! One.\nfn f() {}\n//! x\n"), "One.");
        assert_eq!(paragraph(b"// Not a doc comment.\n"), "");
    }
}
