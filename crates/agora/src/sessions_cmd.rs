//! `agora sessions`: what coding agents spent, read only from folders the user has granted.
//!
//! The folders are named in the configuration. A grant is one answer, kept with its date in the
//! state folder; `agora sessions forget` revokes it in one command. Summaries are worked out on
//! each run and never stored, so revoking leaves nothing behind.

use crate::{Failure, write_out};
use agora_model::agora_json::{self, Object, Value};
use agora_model::now_rfc3339;
use agora_source::RepoConfig;
use agora_source::sessions;
use agora_term::{render_sessions, render_sessions_json, sessions_notice};
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

// A stored permission follows the selected directory, never a retargeted alias.
fn resolve(folder: &Path) -> Result<PathBuf, Failure> {
    let path = folder
        .canonicalize()
        .map_err(|e| Failure::Error(format!("cannot resolve {}: {e}", folder.display())))?;
    if !path.is_dir() || path.to_str().is_none() {
        return Err(Failure::Error(
            "session grants require a directory with a UTF-8 path".into(),
        ));
    }
    Ok(path)
}

/// Runs `agora sessions [forget [<folder>...]]`.
pub(crate) fn run(
    folders: &[PathBuf],
    repos: &[RepoConfig],
    names: &[String],
    allow: &[PathBuf],
    json: bool,
    waits: bool,
) -> Result<ExitCode, Failure> {
    let file = crate::log_cmd::state_dir()
        .map_err(Failure::Error)?
        .join("sessions-grants.json");
    match names.split_first() {
        Some((f, rest)) if f == "forget" => return forget(&file, rest),
        Some((other, _)) => {
            return Err(Failure::Usage(format!(
                "sessions takes `forget` or nothing, not {other}"
            )));
        }
        None => {}
    }
    if folders.is_empty() {
        return Err(Failure::Error(
            "no session folders: list them under \"sessions\" in the configuration".into(),
        ));
    }
    if let Some(a) = allow.iter().find(|a| !folders.contains(a)) {
        return Err(Failure::Usage(format!(
            "--allow names a folder that is not in the configuration: {}",
            a.display()
        )));
    }
    let folders = folders
        .iter()
        .map(|f| resolve(f))
        .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
    let allow = allow
        .iter()
        .map(|f| resolve(f))
        .collect::<Result<Vec<_>, _>>()?;
    let key = |f: &Path| f.to_string_lossy().into_owned();
    let grants = load(&file)?;
    let pending: Vec<&PathBuf> = folders
        .iter()
        .filter(|f| !allow.contains(f) && !grants.iter().any(|g| g.0 == key(f)))
        .collect();
    let ask = std::io::stdin().is_terminal() && std::io::stderr().is_terminal();
    if !pending.is_empty() && !ask {
        for f in &pending {
            eprint!("{}", sessions_notice(f, survey(f)));
        }
        eprintln!(
            "agora: nothing read: no terminal to ask. Run `agora sessions` in a terminal, \
             or pass --allow <folder> for this run only."
        );
        return Ok(ExitCode::from(1));
    }
    let mut refused = Vec::new();
    for f in pending {
        eprint!(
            "{}Allow reading this folder? [y/N] ",
            sessions_notice(f, survey(f))
        );
        let mut answer = String::new();
        std::io::stdin()
            .lock()
            .read_line(&mut answer)
            .map_err(|e| Failure::Error(e.to_string()))?;
        if is_yes(&answer) {
            update(&file, |latest| {
                if !latest.iter().any(|g| g.0 == key(f)) {
                    latest.push((key(f), now_rfc3339()));
                }
            })?;
            eprintln!("agora: granted; `agora sessions forget` takes it back");
        } else {
            eprintln!("agora: not granted; nothing read from {}", f.display());
            refused.push(f.clone());
        }
    }
    // A revocation might have arrived while this terminal was waiting for an answer.
    let latest = load(&file)?;
    let granted: Vec<PathBuf> = folders
        .iter()
        .filter(|f| allow.contains(f) || latest.iter().any(|g| g.0 == key(f)))
        .filter(|f| {
            !refused
                .iter()
                .any(|path| path.starts_with(f) || f.starts_with(path))
        })
        .cloned()
        .collect();
    if granted.is_empty() {
        return Ok(ExitCode::from(1));
    }
    let scan = sessions::scan_with_waits(&granted, repos, waits)
        .map_err(|e| Failure::Error(e.to_string()))?;
    let text = if json {
        render_sessions_json(&scan, waits)
    } else {
        render_sessions(&scan)
    };
    write_out(&text)
        .map(|()| ExitCode::SUCCESS)
        .map_err(Failure::Error)
}

/// The configured session folders that hold a grant. Never asks.
pub(crate) fn granted(folders: &[PathBuf]) -> Result<Vec<PathBuf>, Failure> {
    let file = crate::log_cmd::state_dir()
        .map_err(Failure::Error)?
        .join("sessions-grants.json");
    let grants = load(&file)?;
    Ok(folders
        .iter()
        .filter_map(|f| resolve(f).ok())
        .filter(|f| grants.iter().any(|g| Path::new(&g.0) == f.as_path()))
        .collect())
}

/// The reads and edits in the configured session folders that hold a grant. Never asks:
/// with no grant it fails and says how to give one.
pub(crate) fn granted_touches(
    folders: &[PathBuf],
    repos: &[RepoConfig],
) -> Result<Vec<sessions::Touch>, Failure> {
    let granted = granted(folders)?;
    if granted.is_empty() {
        return Err(Failure::Error(
            "--spend needs a granted session folder: run `agora sessions` first".into(),
        ));
    }
    let scan = sessions::scan(&granted, repos).map_err(|e| Failure::Error(e.to_string()))?;
    Ok(scan.touches)
}

/// Removes the grants for `names`, or every grant when none is named.
fn forget(file: &Path, names: &[String]) -> Result<ExitCode, Failure> {
    let roots: Vec<_> = names
        .iter()
        .filter_map(|n| Path::new(n).canonicalize().ok())
        .collect();
    let mut gone = Vec::new();
    update(file, |latest| {
        latest.retain(|g| {
            let remove = names.is_empty()
                || names.contains(&g.0)
                || roots.iter().any(|r| r == Path::new(&g.0));
            if remove {
                gone.push(g.clone());
            }
            !remove
        })
    })?;
    if gone.is_empty() {
        write_out("agora: no grant to forget\n").map_err(Failure::Error)?;
        return Ok(ExitCode::SUCCESS);
    }
    let text: String = gone
        .iter()
        .map(|g| format!("agora: forgot {}\n", g.0))
        .collect();
    write_out(&text)
        .map(|()| ExitCode::SUCCESS)
        .map_err(Failure::Error)
}

/// Only `y` or `yes`, in any case, grants.
fn is_yes(answer: &str) -> bool {
    matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

/// Files and bytes in a folder, from file sizes alone; `None` when it cannot be listed.
fn survey(folder: &Path) -> Option<(usize, u64)> {
    let files = sessions::files(folder).ok()?;
    Some((files.len(), files.iter().map(|f| f.1).sum()))
}

/// The stored grants: folder and date. A missing file means none.
fn load(file: &Path) -> Result<Vec<(String, String)>, Failure> {
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => {
            return Err(Failure::Error(format!(
                "cannot read {}: {e}",
                file.display()
            )));
        }
    };
    parse_grants(&text).ok_or_else(|| {
        Failure::Error(format!(
            "bad grants file {}: fix or delete it",
            file.display()
        ))
    })
}

fn parse_grants(text: &str) -> Option<Vec<(String, String)>> {
    let v = agora_json::parse(text).ok()?;
    if v.get("v")?.as_u64()? != 1 {
        return None;
    }
    v.get("grants")?
        .as_array()?
        .iter()
        .map(|g| {
            Some((
                g.get("folder")?.as_str()?.to_string(),
                g.get("granted")?.as_str()?.to_string(),
            ))
        })
        .collect()
}

fn render_grants(grants: &[(String, String)]) -> String {
    let list: Vec<Value> = grants
        .iter()
        .map(|(f, at)| Value::Object(Object::new().with("folder", f).with("granted", at)))
        .collect();
    let mut s = agora_json::to_string_pretty(&Value::Object(
        Object::new().with("v", 1u8).with("grants", list),
    ));
    s.push('\n');
    s
}

// Do not lock across a consent prompt. Merge each answer with the latest grants.
fn update(file: &Path, change: impl FnOnce(&mut Vec<(String, String)>)) -> Result<(), Failure> {
    let fail = |e: std::io::Error| Failure::Error(format!("cannot write {}: {e}", file.display()));
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(fail)?;
    }
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(file.with_extension("lock"))
        .map_err(fail)?;
    lock.lock().map_err(fail)?;
    let mut grants = load(file)?;
    change(&mut grants);
    let temp = file.with_extension(format!("tmp-{}", std::process::id()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut f = options.open(&temp).map_err(fail)?;
    let result = (|| {
        f.write_all(render_grants(&grants).as_bytes())?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&temp, file)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(temp);
    }
    result.map_err(fail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_y_or_yes_grants() {
        for a in ["y\n", "YES", " yes \r\n"] {
            assert!(is_yes(a), "{a:?}");
        }
        for a in ["", "\n", "n", "yeah", "ok", "1"] {
            assert!(!is_yes(a), "{a:?}");
        }
    }

    #[test]
    fn grants_round_trip() {
        let g = vec![("/a b".to_string(), "2026-12-16T00:00:00Z".to_string())];
        assert_eq!(parse_grants(&render_grants(&g)), Some(g));
        assert_eq!(parse_grants("{\"grants\":[{\"folder\":1}]}"), None);
    }
}
