//! Sources that read a repository without changing it and emit facts.
#![forbid(unsafe_code)]

pub mod cargo;
pub mod ci;
pub mod files;
pub mod git;
pub mod opening;
pub mod practice;
pub mod privacy;
pub mod remote;
pub mod rust;
pub mod sessions;
pub mod touched;

use agora_model::Fact;
use std::fmt;
use std::path::PathBuf;
use std::process::Command;

/// A repository to scan.
#[derive(Clone, Debug)]
pub struct RepoConfig {
    /// Short name, used in subjects.
    pub name: String,
    /// Where it lives on disk.
    pub path: PathBuf,
}

/// Why a source could not run.
#[derive(Debug)]
pub enum SourceError {
    /// A program could not be started.
    Spawn {
        /// The program.
        program: &'static str,
        /// What the system said.
        message: String,
    },
    /// Output was not what was expected.
    Parse(String),
    /// A program ran and failed; the first line of what it said.
    Failed(String),
    /// A file or folder that is there could not be read.
    Read {
        /// The path involved.
        path: PathBuf,
        /// What the system said.
        message: String,
    },
}

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SourceError::Spawn { program, message } => {
                write!(f, "could not run {program}: {message}")
            }
            SourceError::Parse(m) => write!(f, "unexpected output: {m}"),
            SourceError::Failed(m) => f.write_str(m),
            SourceError::Read { path, message } => {
                write!(f, "cannot read {}: {message}", path.display())
            }
        }
    }
}

impl std::error::Error for SourceError {}

/// Something that reads a repository and emits facts.
pub trait Source {
    /// Short name, recorded on every fact.
    fn name(&self) -> &'static str;
    /// Reads one repository. It never changes it. What is legitimately absent gives fewer
    /// facts; what is there and cannot be read is an error, never a shorter list.
    fn scan(&self, repo: &RepoConfig) -> Result<Vec<Fact>, SourceError>;
}

/// The one plain list of sources.
pub fn builtin() -> Vec<Box<dyn Source + Send + Sync>> {
    vec![
        Box::new(git::Git),
        Box::new(cargo::Cargo),
        Box::new(files::Files),
        Box::new(remote::Remote),
    ]
}

/// The result of a read, with `None` for a path that is not there.
pub(crate) fn present<T>(
    path: &std::path::Path,
    read: std::io::Result<T>,
) -> Result<Option<T>, SourceError> {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    match read {
        Ok(t) => Ok(Some(t)),
        Err(e) if matches!(e.kind(), NotFound | NotADirectory) => Ok(None),
        Err(e) => Err(SourceError::Read {
            path: path.to_path_buf(),
            message: e.to_string(),
        }),
    }
}

/// The text of a source file. `None` when it is not UTF-8: it is then not Rust.
pub(crate) fn source_text(path: &std::path::Path) -> Result<Option<String>, SourceError> {
    let bytes = std::fs::read(path).map_err(|e| SourceError::Read {
        path: path.to_path_buf(),
        message: e.to_string(),
    })?;
    Ok(String::from_utf8(bytes).ok())
}

/// The first line a failed program wrote to its error output.
pub(crate) fn failed(program: &str, ran: &Ran) -> SourceError {
    let line = ran.stderr.lines().find(|l| !l.trim().is_empty());
    SourceError::Failed(line.map_or_else(|| format!("{program} failed"), str::to_string))
}

/// What a finished program left behind.
pub(crate) struct Ran {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
}

#[cfg(test)]
thread_local! {
    /// Programs this thread has started, for the tests that pin a count.
    pub(crate) static STARTED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Runs a program in a directory.
pub(crate) fn run(
    program: &'static str,
    args: &[&str],
    dir: &std::path::Path,
) -> Result<Ran, SourceError> {
    #[cfg(test)]
    STARTED.with(|n| n.set(n.get() + 1));
    let out = Command::new(program)
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|e| SourceError::Spawn {
            program,
            message: e.to_string(),
        })?;
    Ok(Ran {
        ok: out.status.success(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    })
}
