//! The one place where sources start a program.
//!
//! A mapped repository is somebody's folder, not an instruction. Git reads that folder's own
//! settings, and some of them name a program to run; a Git hook tells every program it starts
//! which repository to use. Neither may decide what a scan runs or reads.

use crate::SourceError;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// What a Git hook sets to point Git at its own repository (`git rev-parse --local-env-vars`,
/// without the settings a person gave on the command line).
const OF_A_HOOK: [&str; 13] = [
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_CONFIG",
    "GIT_DIR",
    "GIT_GRAFT_FILE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_NAMESPACE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_PREFIX",
    "GIT_REPLACE_REF_BASE",
    "GIT_SHALLOW_FILE",
    "GIT_WORK_TREE",
];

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

/// A program in a directory, told of no other repository.
fn program(name: &str, dir: &Path) -> Command {
    #[cfg(test)]
    STARTED.with(|n| n.set(n.get() + 1));
    let mut command = Command::new(name);
    command.current_dir(dir);
    for key in OF_A_HOOK {
        command.env_remove(key);
    }
    command
}

/// Git in a directory, only to read: it takes no lock (so no hook runs), fetches nothing and
/// starts no program that watches the files. A call that compares files goes through [`ask_of_files`].
pub(crate) fn git(dir: &Path) -> Command {
    let mut command = program("git", dir);
    command
        .arg("--no-optional-locks")
        .args(["-c", "core.fsmonitor=false"])
        // In a partial copy, a missing object would start the remote's own program.
        .env("GIT_NO_LAZY_FETCH", "1");
    command
}

fn finish(name: &'static str, command: &mut Command) -> Result<Ran, SourceError> {
    let out = command.output().map_err(|e| SourceError::Spawn {
        program: name,
        message: e.to_string(),
    })?;
    Ok(Ran {
        ok: out.status.success(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    })
}

/// Runs a program other than Git in a directory.
pub(crate) fn run(name: &'static str, args: &[&str], dir: &Path) -> Result<Ran, SourceError> {
    finish(name, program(name, dir).args(args))
}

/// Runs a program that asks over the network, and stops it when `limit` passes without an end:
/// a session that is starting must not wait on a slow line.
pub(crate) fn run_within(
    name: &'static str,
    args: &[&str],
    dir: &Path,
    limit: Duration,
) -> Result<Ran, SourceError> {
    let fault = |message: String| SourceError::Spawn {
        program: name,
        message,
    };
    let mut command = program(name, dir);
    command.args(args).stdin(Stdio::null());
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|e| fault(e.to_string()))?;
    // Read while it runs, or a long answer would fill the pipe and stop it.
    let (out, err) = (
        reader(child.stdout.take().expect("piped")),
        reader(child.stderr.take().expect("piped")),
    );
    let end = Instant::now() + limit;
    let late = || fault(format!("no answer in {} s", limit.as_secs_f32()));
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(10)),
            ended => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(ended.map_or_else(|e| fault(e.to_string()), |_| late()));
            }
        }
    };
    // A program it started may outlive it and hold the pipe open, so this wait has the same end.
    let text = |from: Receiver<String>| {
        let left = end.saturating_duration_since(Instant::now());
        from.recv_timeout(left).map_err(|_| late())
    };
    Ok(Ran {
        ok: status.success(),
        stdout: text(out)?,
        stderr: text(err)?,
    })
}

/// Reads a pipe to its end on a thread of its own and hands over the text.
fn reader(mut pipe: impl Read + Send + 'static) -> Receiver<String> {
    let (send, receive) = channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = pipe.read_to_end(&mut bytes);
        let _ = send.send(String::from_utf8_lossy(&bytes).into_owned());
    });
    receive
}

/// Runs Git for an answer that needs no look at the files' contents.
pub(crate) fn ask(dir: &Path, args: &[&str]) -> Result<Ran, SourceError> {
    finish("git", git(dir).args(args))
}

/// Runs a `git status` or `git diff`, which reads the files: `args` after the subcommand.
///
/// To compare a file, Git first passes it through the filter that the repository's settings
/// name. Filters from the person's own settings stay; those of the repository are off, so a
/// file that only its own filter would make equal counts as changed. A submodule is another
/// repository with settings of its own: its commit is compared, and its files are not.
pub(crate) fn ask_of_files(
    dir: &Path,
    subcommand: &str,
    args: &[&str],
) -> Result<Ran, SourceError> {
    let list = [
        "config",
        "-z",
        "--show-scope",
        "--name-only",
        "--get-regexp",
        r"^filter\..*\.(clean|process)$",
    ];
    let named = ask(dir, &list)?;
    // Git says nothing when there is none, and says why when it fails.
    if !named.ok && !named.stderr.trim().is_empty() {
        return Err(failed("git config", &named));
    }
    let mut command = git(dir);
    for name in filters(&named.stdout)? {
        for off in ["clean=", "process=", "required=false"] {
            command.args(["-c", &format!("filter.{name}.{off}")]);
        }
    }
    command.args([subcommand, "--ignore-submodules=dirty"]);
    finish("git", command.args(args))
}

/// The filters a repository's own settings name, from pairs of scope and key.
fn filters(listed: &str) -> Result<Vec<&str>, SourceError> {
    let mut found = Vec::new();
    let mut fields = listed.split_terminator('\0');
    while let (Some(scope), Some(key)) = (fields.next(), fields.next()) {
        if ["system", "global", "command"].contains(&scope) {
            continue;
        }
        let name = key
            .strip_prefix("filter.")
            .and_then(|key| key.rsplit_once('.'))
            .map(|(name, _)| name);
        // Git cuts `-c KEY=VALUE` at the first `=`, so such a name cannot be turned off.
        match name {
            Some(name) if !name.contains(['=', '\u{fffd}']) => found.push(name),
            _ => {
                let why = "a filter in this repository's Git settings cannot be turned off";
                return Err(SourceError::Failed(format!("{why}: {key}")));
            }
        }
    }
    found.dedup();
    Ok(found)
}

/// The first line a failed program wrote to its error output.
pub(crate) fn failed(program: &str, ran: &Ran) -> SourceError {
    let line = ran.stderr.lines().find(|l| !l.trim().is_empty());
    SourceError::Failed(line.map_or_else(|| format!("{program} failed"), str::to_string))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_repositorys_own_filters_are_turned_off() {
        let listed = "global\0filter.lfs.clean\0local\0filter.a b.c.clean\0local\0filter.a b.c.process\0\
                      worktree\0filter.w.clean\0";
        assert_eq!(filters(listed).unwrap(), ["a b.c", "w"]);
        assert!(filters("").unwrap().is_empty());
        assert!(filters("local\0filter.a=b.clean\0").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_gives_no_answer_is_stopped_and_a_long_answer_comes_whole() {
        let run = |line: &str, millis| {
            let limit = Duration::from_millis(millis);
            run_within("sh", &["-c", line], Path::new("/"), limit)
        };
        let began = Instant::now();
        // The second one ends at once and leaves a program behind that holds the pipe.
        for line in ["exec sleep 20", "sleep 20 & echo done"] {
            let stopped = run(line, 200).err().expect("stopped").to_string();
            assert!(stopped.contains("sh: no answer in 0.2 s"), "{stopped}");
        }
        assert!(began.elapsed() < Duration::from_secs(10));
        let long = run("head -c 300000 /dev/zero; exit 3", 20_000).expect("runs");
        assert_eq!((long.ok, long.stdout.len()), (false, 300_000));
    }
}
