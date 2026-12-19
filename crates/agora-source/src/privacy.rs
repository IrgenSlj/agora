//! Git path evidence for the privacy check. Never opens tracked contents.
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

/// An ephemeral inventory of a Git root.
pub struct Inventory {
    /// NUL-delimited names from the index. Names need not be UTF-8.
    pub tracked: Vec<u8>,
    /// Number of required private roots that Git does not ignore.
    pub unignored: usize,
}

fn git(root: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.current_dir(root).arg("--no-optional-locks");
    for key in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
    ] {
        cmd.env_remove(key);
    }
    cmd
}

/// Read paths and check ignore coverage at a mapped Git root. Other folders have no index.
pub fn inventory(root: &Path, private: &[String]) -> Result<Option<Inventory>, &'static str> {
    match root.join(".git").symlink_metadata() {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("cannot inspect Git root for privacy"),
    }
    let output = |args: &[&str]| -> Result<Output, &'static str> {
        git(root)
            .args(args)
            .output()
            .map_err(|_| "cannot run Git privacy inventory")
    };
    let scope = output(&["rev-parse", "--show-prefix"])?;
    if !scope.status.success() || !matches!(scope.stdout.as_slice(), b"\n" | b"\r\n") {
        return Err("cannot verify Git root for privacy");
    }
    let paths = output(&["ls-files", "--cached", "-z"])?;
    if !paths.status.success() {
        return Err("cannot inventory tracked paths for privacy");
    }
    let mut probes = private.to_vec();
    match root.join("lab").symlink_metadata() {
        Ok(_) if !probes.iter().any(|path| path == "lab") => probes.push("lab".into()),
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err("cannot inspect local lab for privacy"),
    }
    if probes.is_empty() {
        return Ok(Some(Inventory {
            tracked: paths.stdout,
            unignored: 0,
        }));
    }
    let mut child = git(root)
        .args(["check-ignore", "--no-index", "--stdin", "-z"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "cannot start Git ignore check")?;
    let count = probes.len();
    let mut input = child.stdin.take().expect("piped input");
    // Run the writer concurrently so a long ignore list cannot fill both pipes.
    let result = std::thread::scope(|scope| {
        let write = scope.spawn(move || {
            for path in probes {
                input.write_all(path.as_bytes())?;
                input.write_all(b"\0")?;
            }
            Ok::<_, std::io::Error>(())
        });
        let result = child.wait_with_output();
        let written = write.join().expect("writer thread");
        written.and(result)
    })
    .map_err(|_| "cannot verify private path ignores")?;
    if !matches!(result.status.code(), Some(0 | 1)) {
        return Err("cannot verify private path ignores");
    }
    let ignored = result.stdout.iter().filter(|&&b| b == 0).count();
    let unignored = count
        .checked_sub(ignored)
        .ok_or("unexpected Git ignore result")?;
    Ok(Some(Inventory {
        tracked: paths.stdout,
        unignored,
    }))
}

const PER_FILE: u64 = 512 * 1024;
const PER_ROOT: u64 = 32 * 1024 * 1024;

/// Coverage of a bounded inspection of tracked working-tree files.
#[derive(Default)]
pub struct TextCoverage {
    /// UTF-8 regular files delivered to the rule engine.
    pub inspected: usize,
    /// Non-text files.
    pub binary: usize,
    /// Paths absent from disk or present as symlinks, gitlinks, or special files.
    pub skipped: usize,
    /// Files exceeding a byte limit.
    pub limited: usize,
}

fn git_contact(root: &Path) -> Result<Option<String>, &'static str> {
    let output = git(root)
        .args(["config", "--get", "user.email"])
        .output()
        .map_err(|_| "cannot read Git contact for privacy checks")?;
    match output.status.code() {
        Some(0) => {
            let contact = String::from_utf8(output.stdout)
                .map_err(|_| "cannot read Git contact for privacy checks")?;
            Ok(Some(contact.trim().to_owned()))
        }
        Some(1) if output.stderr.is_empty() => Ok(None),
        _ => Err("cannot read Git contact for privacy checks"),
    }
}

fn file_path(root: &Path, path: &[u8]) -> Result<Option<std::path::PathBuf>, &'static str> {
    #[cfg(unix)]
    let path = Path::new(<std::ffi::OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(path));
    #[cfg(not(unix))]
    let path = Path::new(
        std::str::from_utf8(path).map_err(|_| "cannot read tracked path for privacy checks")?,
    );
    let mut current = root.to_path_buf();
    let mut parts = path.components().peekable();
    while let Some(part) = parts.next() {
        let std::path::Component::Normal(part) = part else {
            return Err("invalid tracked path in privacy inventory");
        };
        current.push(part);
        let meta = match current.symlink_metadata() {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err("cannot inspect tracked file for privacy checks"),
        };
        if parts.peek().is_some() && !meta.is_dir() {
            return Ok(None);
        }
        if parts.peek().is_none() {
            return Ok(meta.is_file().then_some(current));
        }
    }
    Ok(None)
}

/// Give the visitor one bounded text at a time, optionally with the local Git email.
pub fn inspect_text<'a>(
    root: &Path,
    paths: impl IntoIterator<Item = &'a [u8]>,
    mut visit: impl FnMut(&str, Option<&str>),
) -> Result<TextCoverage, &'static str> {
    use std::io::Read;
    let contact = git_contact(root)?;
    let mut coverage = TextCoverage::default();
    let mut remaining = PER_ROOT;
    let mut bytes = Vec::new();
    for path in paths {
        let Some(file) = file_path(root, path)? else {
            coverage.skipped += 1;
            continue;
        };
        let file =
            std::fs::File::open(file).map_err(|_| "cannot read tracked file for privacy checks")?;
        let limit = remaining.min(PER_FILE);
        let size = file
            .metadata()
            .map_err(|_| "cannot measure tracked file for privacy checks")?
            .len();
        let oversized = size > limit;
        if remaining == 0 {
            coverage.limited += 1;
            continue;
        }
        // A short probe classifies large binary assets without reading them in full.
        let read_limit = if oversized {
            limit.min(4096)
        } else {
            limit + 1
        };
        bytes.clear();
        file.take(read_limit)
            .read_to_end(&mut bytes)
            .map_err(|_| "cannot read tracked file for privacy checks")?;
        let read = bytes.len() as u64;
        remaining = remaining.saturating_sub(read);
        let utf8 = std::str::from_utf8(&bytes);
        let invalid = utf8
            .as_ref()
            .is_err_and(|e| !oversized || e.error_len().is_some());
        if bytes.contains(&0) || invalid {
            coverage.binary += 1;
        } else if oversized || read > limit {
            coverage.limited += 1;
        } else if let Ok(text) = utf8 {
            coverage.inspected += 1;
            visit(text, contact.as_deref());
        }
    }
    Ok(coverage)
}
