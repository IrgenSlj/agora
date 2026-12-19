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

/// Read paths and check ignore coverage at a mapped Git root. Other folders have no index.
pub fn inventory(root: &Path, private: &[String]) -> Result<Option<Inventory>, &'static str> {
    match root.join(".git").symlink_metadata() {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("cannot inspect Git root for privacy"),
    }
    let git = || {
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
    };
    let output = |args: &[&str]| -> Result<Output, &'static str> {
        git()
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
    let mut child = git()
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
