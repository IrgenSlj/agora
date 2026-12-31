//! Sources that read a repository without changing it and emit facts.

#![cfg_attr(not(test), warn(clippy::unwrap_used))]
#![forbid(unsafe_code)]

pub mod cargo;
pub mod ci;
pub mod files;
pub mod git;
pub mod health;
pub mod measured;
pub mod opening;
pub mod practice;
pub mod privacy;
pub mod remote;
pub mod rust;
pub mod sessions;
mod start;
pub mod touched;

use agora_model::Fact;
use std::fmt;
use std::path::PathBuf;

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
