//! Sources that read a repository without changing it and emit facts.
#![forbid(unsafe_code)]

pub mod cargo;
pub mod files;
pub mod git;
pub mod rust;
pub mod sessions;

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
}

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SourceError::Spawn { program, message } => {
                write!(f, "could not run {program}: {message}")
            }
            SourceError::Parse(m) => write!(f, "unexpected output: {m}"),
        }
    }
}

impl std::error::Error for SourceError {}

/// Something that reads a repository and emits facts.
pub trait Source {
    /// Short name, recorded on every fact.
    fn name(&self) -> &'static str;
    /// Reads one repository. It never changes it.
    fn scan(&self, repo: &RepoConfig) -> Result<Vec<Fact>, SourceError>;
}

/// The one plain list of sources.
pub fn builtin() -> Vec<Box<dyn Source + Send + Sync>> {
    vec![
        Box::new(git::Git),
        Box::new(cargo::Cargo),
        Box::new(files::Files),
    ]
}

/// What a finished program left behind.
pub(crate) struct Ran {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
}

/// Runs a program in a directory.
pub(crate) fn run(
    program: &'static str,
    args: &[&str],
    dir: &std::path::Path,
) -> Result<Ran, SourceError> {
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
