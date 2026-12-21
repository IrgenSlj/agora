//! `agora sessions`: what coding agents spent, read only from folders the user has granted.
//!
//! The folders are named in the configuration. A grant is one answer, kept with its date in the
//! state folder; `agora sessions forget` revokes it in one command. Summaries are worked out on
//! each run and never stored, so revoking leaves nothing behind.

use crate::{Failure, write_out};
use agora_model::agora_json::{self, Object, Value};
use agora_model::now_rfc3339;
use agora_source::RepoConfig;
use agora_source::sessions::{self, Scan, Session};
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
            eprint!("{}", notice(f, survey(f)));
        }
        eprintln!(
            "agora: nothing read: no terminal to ask. Run `agora sessions` in a terminal, \
             or pass --allow <folder> for this run only."
        );
        return Ok(ExitCode::from(1));
    }
    let mut refused = Vec::new();
    for f in pending {
        eprint!("{}Allow reading this folder? [y/N] ", notice(f, survey(f)));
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
        render_json(&scan, waits)
    } else {
        render_text(&scan)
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

/// What Agora parses and retains, shown before asking.
fn notice(folder: &Path, found: Option<(usize, u64)>) -> String {
    let found = match found {
        Some((n, bytes)) => format!("{n} record file{}, {}", plural(n as u64), size(bytes)),
        None => "cannot be listed".into(),
    };
    format!(
        "agora sessions reads the agent session records in\n  {}\n  {found}\n\
         It lists file sizes before asking. With permission it parses full records locally.\n\
         It counts session activity, models, tokens, tools, skills and mapped file paths.\n\
         It measures tool result text in bytes and discards the text.\n\
         Only --waits checks shell command text for waits, for one run only.\n\
         It keeps only your answer and sends nothing anywhere.\n",
        folder.display()
    )
}

fn plural(n: u64) -> &'static str {
    if n == 1 { "" } else { "s" }
}

fn size(bytes: u64) -> String {
    match bytes {
        b if b >= 1 << 30 => format!("{:.1} GB", b as f64 / f64::from(1u32 << 30)),
        b if b >= 1 << 20 => format!("{:.1} MB", b as f64 / f64::from(1u32 << 20)),
        b if b >= 1 << 10 => format!("{:.1} kB", b as f64 / f64::from(1u32 << 10)),
        b => format!("{b} B"),
    }
}

/// A token count in at most five characters: `812`, `34k`, `1.2M`, `3.8G`.
fn short(n: u64) -> String {
    match n {
        n if n >= 1_000_000_000 => format!("{:.1}G", n as f64 / 1e9),
        n if n >= 1_000_000 => format!("{:.1}M", n as f64 / 1e6),
        n if n >= 10_000 => format!("{}k", n / 1000),
        n => n.to_string(),
    }
}

fn totals(s: &Session) -> (u64, u64, u64) {
    s.groups.iter().fold((0, 0, 0), |(r, i, o), g| {
        (
            r + g.requests,
            i + g.input + g.cache_read + g.cache_write,
            o + g.output,
        )
    })
}

/// Show input per request separately from the total sent across all requests.
fn measurements(s: &Session, requests: u64) -> String {
    let mut out = match &s.context {
        Some(c) => {
            let coverage = if c.requests == requests {
                String::new()
            } else {
                format!(" ({} of {requests} requests)", c.requests)
            };
            format!(
                "  context in tokens{coverage}  first {}  mean {}  peak {}\n",
                c.first, c.mean, c.peak
            )
        }
        None => "  context unmeasured\n".into(),
    };
    let total: u64 = s.tool_output_bytes.values().sum();
    if total > 0 {
        out.push_str(&format!("  tool text  {total} bytes"));
        let mut kinds: Vec<_> = s.tool_output_bytes.iter().collect();
        kinds.sort_by_key(|(_, bytes)| std::cmp::Reverse(**bytes));
        for (kind, bytes) in kinds {
            let share = *bytes as f64 * 100.0 / total as f64;
            out.push_str(&format!("  {kind} {share:.0}%"));
        }
        out.push('\n');
    }
    out
}

/// One summary per session, then what was dropped or not read.
fn render_text(scan: &Scan) -> String {
    let w = scan
        .sessions
        .iter()
        .map(|s| s.repo.chars().count())
        .max()
        .unwrap_or(0)
        .max(4);
    let mut out = format!(
        "{:w$}  started      active  requests  tokens in    out  compact  helpers\n",
        "repo"
    );
    for s in &scan.sessions {
        let (requests, input, output) = totals(s);
        let started = s.first.get(5..16).unwrap_or("").replace('T', " ");
        let active = format!("{}h{:02}", s.active_minutes / 60, s.active_minutes % 60);
        out.push_str(&format!(
            "{:w$}  {started:11}  {active:>6}  {requests:>8}  {:>9}  {:>5}  {:>7}  {:>7}\n",
            s.repo,
            short(input),
            short(output),
            s.compactions,
            s.helpers,
        ));
        out.push_str(&measurements(s, requests));
    }
    out.push_str(&render_checks(scan, w));
    let other: u64 = scan.other_types.values().sum();
    let n = scan.sessions.len() as u64;
    out.push_str(&format!(
        "{n} session{} from {} file{}; {} from elsewhere, dropped\n\
         {} unreadable line{}; {other} record{} of other types, not read\n",
        plural(n),
        scan.files,
        plural(scan.files),
        scan.unmapped_files,
        scan.bad_lines,
        plural(scan.bad_lines),
        plural(other),
    ));
    out
}

/// One line per session and check that fired, or one line saying none did.
fn render_checks(scan: &Scan, w: usize) -> String {
    let mut out = String::new();
    for s in &scan.sessions {
        let started = s.first.get(5..16).unwrap_or("").replace('T', " ");
        let fired = [
            (s.waits, "command waited on CI or slept 10 s or more"),
            (s.rereads, "file read a third time with no edit between"),
            (
                s.effort_changes,
                "effort change, which voids the prompt cache",
            ),
        ];
        for (n, what) in fired.into_iter().filter(|(n, _)| *n > 0) {
            out.push_str(&format!("{:w$}  {started:11}  {n} {what}\n", s.repo));
        }
    }
    if out.is_empty() {
        out.push_str("no check fired\n");
    }
    out
}

fn counts(m: &std::collections::BTreeMap<String, u64>) -> Value {
    Value::Object(
        m.iter()
            .fold(Object::new(), |o, (k, v)| o.with(k.as_str(), *v)),
    )
}

/// The scan as JSON with a final newline.
fn render_json(scan: &Scan, waits: bool) -> String {
    let sessions: Vec<Value> = scan
        .sessions
        .iter()
        .map(|s| {
            let groups: Vec<Value> = s
                .groups
                .iter()
                .map(|g| {
                    Value::Object(
                        Object::new()
                            .with("model", &g.model)
                            .with("effort", &g.effort)
                            .with("helper", g.helper)
                            .with("requests", g.requests)
                            .with("input", g.input)
                            .with("output", g.output)
                            .with("cache_read", g.cache_read)
                            .with("cache_write", g.cache_write),
                    )
                })
                .collect();
            Value::Object(
                Object::new()
                    .with("id", &s.id)
                    .with("repo", &s.repo)
                    .with("first", &s.first)
                    .with("last", &s.last)
                    .with("active_minutes", s.active_minutes)
                    .with("prompts", s.prompts)
                    .with("compactions", s.compactions)
                    .with("helpers", s.helpers)
                    .with(
                        "checks",
                        Value::Object(
                            Object::new()
                                .with("waits", s.waits)
                                .with("rereads", s.rereads)
                                .with("effort_changes", s.effort_changes),
                        ),
                    )
                    .with(
                        "context",
                        s.context.as_ref().map_or(Value::Null, |c| {
                            Value::Object(
                                Object::new()
                                    .with("requests", c.requests)
                                    .with("first", c.first)
                                    .with("mean", c.mean)
                                    .with("peak", c.peak),
                            )
                        }),
                    )
                    .with("tool_output_bytes", counts(&s.tool_output_bytes))
                    .with("tools", counts(&s.tools))
                    .with("skills", counts(&s.skills))
                    .with("groups", groups),
            )
        })
        .collect();
    let v = Value::Object(
        Object::new()
            .with("v", 1u8)
            .with("waits_enabled", waits)
            .with("sessions", sessions)
            .with("files", scan.files)
            .with("unmapped_files", scan.unmapped_files)
            .with("bad_lines", scan.bad_lines)
            .with("other_types", counts(&scan.other_types)),
    );
    let mut s = agora_json::to_string_pretty(&v);
    s.push('\n');
    s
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
    fn a_session_with_no_waste_says_so() {
        let quiet = agora_source::sessions::Session {
            repo: "fx".into(),
            ..Default::default()
        };
        let scan = Scan {
            sessions: vec![quiet],
            ..Default::default()
        };
        assert_eq!(render_checks(&scan, 4), "no check fired\n");
    }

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

    #[test]
    fn notice_explains_local_processing() {
        let n = notice(Path::new("/r"), Some((2, 3 << 20)));
        assert!(n.contains("/r\n  2 record files, 3.0 MB\n"));
        assert!(n.contains("parses full records locally"));
        assert!(n.contains("Only --waits"));
    }

    #[test]
    fn short_numbers() {
        assert_eq!(short(812), "812");
        assert_eq!(short(34_567), "34k");
        assert_eq!(short(1_250_000), "1.2M");
        assert_eq!(short(3_800_000_000), "3.8G");
    }
}
