//! Agent session records: folders of JSON Lines files that coding agents keep on disk.
//!
//! The reader is a tolerant allowlist. It takes only names and counts from three record types
//! (`assistant`, `user`, `system`); any other type is counted by name and nothing else is taken
//! from it, since some carry prompt text. A line that is not JSON is counted. One request may be
//! written over several lines, each with a copy of the same usage, so usage counts once per
//! request. A file stops at its first record from outside every mapped repository.

mod checks;
mod metrics;

use crate::RepoConfig;
use agora_model::agora_json::{self, Value};
pub use agora_model::seconds;
pub use checks::{Gate, Timed, is_check};
pub use metrics::Context;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use std::io::BufRead;
use std::path::{Path, PathBuf};

/// A gap longer than this between records is idle time, not work.
const IDLE_SECS: u64 = 20 * 60;

/// Tokens and requests for one model, effort level and kind of agent within a session.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Group {
    /// The model name as the records give it.
    pub model: String,
    /// The effort level, or `default` when the records give none.
    pub effort: String,
    /// True for helper agents the session started.
    pub helper: bool,
    /// Requests, each counted once.
    pub requests: u64,
    /// Input tokens read fresh.
    pub input: u64,
    /// Output tokens.
    pub output: u64,
    /// Input tokens read from the prompt cache.
    pub cache_read: u64,
    /// Input tokens written to the prompt cache.
    pub cache_write: u64,
}

/// One session: names and counts only.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Session {
    /// The session id from the records.
    pub id: String,
    /// The mapped repository it ran in.
    pub repo: String,
    /// The first record's time, RFC 3339 in UTC.
    pub first: String,
    /// The last record's time.
    pub last: String,
    /// Minutes with no gap over twenty minutes between records.
    pub active_minutes: u64,
    /// Messages the person typed (helpers excluded).
    pub prompts: u64,
    /// Times the agent summarised its context to make room.
    pub compactions: u64,
    /// Helper agents started.
    pub helpers: u64,
    /// Context per request, absent when no request reports input.
    pub context: Option<Context>,
    /// UTF-8 bytes of tool result text by kind.
    pub tool_output_bytes: BTreeMap<String, u64>,
    /// Calls per tool.
    pub tools: BTreeMap<String, u64>,
    /// Calls per skill.
    pub skills: BTreeMap<String, u64>,
    /// One group per model, effort level and kind of agent.
    pub groups: Vec<Group>,
    /// Check: commands that wait (a `watch`, or a `sleep` of ten seconds or more).
    pub waits: u64,
    /// Check: times one agent read one file a third time with no edit of it between.
    pub rereads: u64,
    /// Check: times the main agent's effort level changed, which voids the prompt cache.
    pub effort_changes: u64,
}

/// What a scan found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scan {
    /// Sessions in mapped repositories, oldest first.
    pub sessions: Vec<Session>,
    /// Files opened.
    pub files: u64,
    /// Files stopped at an invalid or unmapped working directory.
    pub unmapped_files: u64,
    /// Lines that were not JSON objects.
    pub bad_lines: u64,
    /// Records of a type the reader does not read, by type name.
    pub other_types: BTreeMap<String, u64>,
    /// Reads and edits of files inside mapped repositories, one per session and file.
    /// Files outside them are dropped. Worked out on each run and never stored.
    pub touches: Vec<Touch>,
    /// Local checks, timed only on request, by repository and then time.
    pub checks: Vec<Timed>,
}

/// A path as an agent writes it. Windows paths from `canonicalize` carry the verbatim prefix
/// `\\?\`, under which `C:\x` and `\\?\C:\x` are different paths; this takes it off a drive path.
fn plain(path: &str) -> &str {
    match path.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => rest,
        _ => path,
    }
}

/// One session's reads and edits of one file in a mapped repository.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Touch {
    /// The session id.
    pub session: String,
    /// The repository that holds the file.
    pub repo: String,
    /// The file, relative to the repository, with `/` between folders.
    pub path: String,
    /// Read calls.
    pub reads: u64,
    /// Edit, write and notebook edit calls.
    pub edits: u64,
}

/// Why a session folder could not be read.
#[derive(Debug)]
pub enum SessionError {
    /// A file or folder could not be read.
    Read {
        /// Where.
        path: PathBuf,
        /// What the system said.
        message: String,
    },
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SessionError::Read { path, message } => {
                write!(f, "cannot read {}: {message}", path.display())
            }
        }
    }
}

impl std::error::Error for SessionError {}

#[derive(Default)]
struct Acc {
    repo: String,
    stamps: Vec<u64>,
    requests: metrics::Requests,
    tool_output: metrics::ToolOutput,
    prompts: u64,
    compactions: u64,
    helper_ids: BTreeSet<String>,
    tools: BTreeMap<String, u64>,
    skills: BTreeMap<String, u64>,
    reads: HashMap<(String, String), u32>,
    touched: BTreeMap<String, (u64, u64)>,
    waits: u64,
    rereads: u64,
    effort: Option<String>,
    effort_changes: u64,
    /// The repository of the latest working directory.
    here: String,
    checks: checks::Checks,
}

/// Builds a [`Scan`] one file at a time. Pure: the caller does the reading.
pub struct Reader<'a> {
    repos: &'a [RepoConfig],
    sessions: BTreeMap<String, Acc>,
    scan: Scan,
    inspect_waits: bool,
    /// Set when checks are timed: the gates named in the configuration.
    time_checks: Option<&'a [Gate]>,
}

/// What to do with the rest of a file.
#[derive(Debug, PartialEq, Eq)]
pub enum Next {
    /// Keep reading.
    More,
    /// Stop: the file is from outside every mapped repository.
    Stop,
}

impl<'a> Reader<'a> {
    /// A reader for sessions run inside `repos`.
    pub fn new(repos: &'a [RepoConfig]) -> Self {
        Reader {
            repos,
            sessions: BTreeMap::new(),
            scan: Scan::default(),
            inspect_waits: false,
            time_checks: None,
        }
    }

    /// Starts a new file.
    pub fn start_file(&mut self) {
        self.scan.files += 1;
    }

    /// Reads one line of the current file; `fallback_id` names its session when records do not.
    pub fn line(&mut self, line: &str, fallback_id: &str) -> Next {
        let line = line.trim();
        if line.is_empty() {
            return Next::More;
        }
        let Ok(record) = agora_json::parse(line) else {
            self.scan.bad_lines += 1;
            return Next::More;
        };
        // A working directory limits the whole file, even on an unfamiliar record.
        let mapped = match record.get("cwd") {
            Some(cwd) => {
                let Some(repo) = cwd.as_str().and_then(|path| self.repo_of(path)) else {
                    self.scan.unmapped_files += 1;
                    return Next::Stop;
                };
                Some(repo)
            }
            None => None,
        };
        let Some(kind) = record.get("type").and_then(Value::as_str) else {
            self.scan.bad_lines += 1;
            return Next::More;
        };
        if !matches!(kind, "assistant" | "user" | "system") {
            *self.scan.other_types.entry(kind.to_string()).or_default() += 1;
            if self.time_checks.is_some()
                && kind == "queue-operation"
                && let Some(content) = text(&record, "content")
                && let Some(acc) =
                    (self.sessions).get_mut(text(&record, "sessionId").unwrap_or(fallback_id))
            {
                let at = text(&record, "timestamp").and_then(seconds);
                acc.checks.notices(content, at);
            }
            return Next::More;
        }
        let id = text(&record, "sessionId")
            .unwrap_or(fallback_id)
            .to_string();
        let acc = match mapped {
            Some(repo) => self.sessions.entry(id).or_insert_with(|| Acc {
                repo: repo.to_owned(),
                ..Acc::default()
            }),
            None => match self.sessions.get_mut(&id) {
                Some(acc) => acc,
                None => return Next::More,
            },
        };
        if let Some(repo) = mapped
            && acc.here != repo
        {
            acc.here = repo.to_owned();
        }
        take(acc, kind, &record, self.inspect_waits, self.time_checks);
        Next::More
    }

    /// The repository whose folder holds `cwd`; the deepest wins.
    fn repo_of(&self, cwd: &str) -> Option<&'a str> {
        self.repo_and_rest(cwd).map(|(r, _)| r)
    }

    /// The repository whose folder holds `path`, the deepest, and the rest of the path
    /// with `/` between its parts.
    fn repo_and_rest(&self, path: &str) -> Option<(&'a str, String)> {
        let path = Path::new(plain(path));
        // Records describe past paths. Never consult the filesystem to resolve them.
        if path
            .components()
            .any(|c| c == std::path::Component::ParentDir)
        {
            return None;
        }
        let root = |r: &RepoConfig| PathBuf::from(plain(&r.path.to_string_lossy()));
        let (repo, root) = self
            .repos
            .iter()
            .map(|r| (r, root(r)))
            .filter(|(_, root)| path.starts_with(root))
            .max_by_key(|(_, root)| root.components().count())?;
        let rest = path.strip_prefix(&root).ok()?;
        let parts: Vec<String> = rest
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        Some((repo.name.as_str(), parts.join("/")))
    }

    /// The finished scan.
    pub fn finish(mut self) -> Scan {
        let mut out = Vec::new();
        for (id, mut acc) in std::mem::take(&mut self.sessions) {
            for (path, (reads, edits)) in std::mem::take(&mut acc.touched) {
                if let Some((repo, rest)) = self.repo_and_rest(&path).filter(|(_, r)| !r.is_empty())
                {
                    self.scan.touches.push(Touch {
                        session: id.clone(),
                        repo: repo.to_string(),
                        path: rest,
                        reads,
                        edits,
                    });
                }
            }
            self.scan.checks.append(&mut acc.checks.timed);
            out.push(session(id, acc));
        }
        self.scan
            .checks
            .sort_by(|a, b| (&a.repo, a.at).cmp(&(&b.repo, b.at)));
        out.sort_by(|a, b| (&a.first, &a.id).cmp(&(&b.first, &b.id)));
        self.scan.sessions = out;
        self.scan
    }
}

fn text<'v>(v: &'v Value, key: &str) -> Option<&'v str> {
    v.get(key).and_then(Value::as_str)
}

/// Takes the names and counts from one record of a read type.
fn take(
    acc: &mut Acc,
    kind: &str,
    record: &Value,
    inspect_waits: bool,
    time_checks: Option<&[Gate]>,
) {
    let at = text(record, "timestamp").and_then(seconds);
    if let Some(at) = at {
        acc.stamps.push(at);
    }
    let helper = record.get("isSidechain").and_then(Value::as_bool) == Some(true);
    if helper && let Some(agent) = text(record, "agentId") {
        acc.helper_ids.insert(agent.to_string());
    }
    let message = record.get("message");
    match kind {
        "system" => {
            if text(record, "subtype") == Some("compact_boundary") {
                acc.compactions += 1;
            }
        }
        "user" => match message.and_then(|m| m.get("content")) {
            Some(Value::String(_)) if !helper => acc.prompts += 1,
            Some(Value::Array(blocks)) => {
                acc.tool_output
                    .results(text(record, "agentId").unwrap_or(""), blocks);
                acc.checks.results(blocks, at);
            }
            _ => {}
        },
        _ => take_reply(
            acc,
            record,
            message,
            helper,
            (inspect_waits, time_checks),
            at,
        ),
    }
}

fn take_reply(
    acc: &mut Acc,
    record: &Value,
    message: Option<&Value>,
    helper: bool,
    (inspect_waits, time_checks): (bool, Option<&[Gate]>),
    at: Option<u64>,
) {
    let Some(message) = message else { return };
    if let Some(blocks) = message.get("content").and_then(Value::as_array) {
        for b in blocks {
            if text(b, "type") != Some("tool_use") {
                continue;
            }
            let name = tool_name(text(b, "name").unwrap_or("?"));
            acc.tool_output
                .register(text(record, "agentId").unwrap_or(""), b, &name);
            watch_tool(acc, record, &name, b.get("input"), inspect_waits);
            if let Some(gates) = time_checks.filter(|_| name == "Bash") {
                acc.checks.call(b, &acc.here, at, gates);
            }
            if name == "Skill" {
                let skill = b.get("input").and_then(|i| text(i, "skill")).unwrap_or("?");
                *acc.skills.entry(skill.to_string()).or_default() += 1;
            }
            *acc.tools.entry(name).or_default() += 1;
        }
    }
    if !acc.requests.record(record, message, helper, at) {
        return;
    }
    if let Some(e) = text(record, "effort").filter(|_| !helper) {
        if acc.effort.as_deref().is_some_and(|last| last != e) {
            acc.effort_changes += 1;
        }
        acc.effort = Some(e.to_string());
    }
}

/// Tools served by an outside server are counted per server: `mcp__srv__tool` becomes `mcp:srv`.
fn tool_name(name: &str) -> String {
    match name.strip_prefix("mcp__") {
        Some(rest) => format!("mcp:{}", rest.split("__").next().unwrap_or(rest)),
        None => name.to_string(),
    }
}

fn session(id: String, mut acc: Acc) -> Session {
    acc.stamps.sort_unstable();
    let first = acc
        .stamps
        .first()
        .map_or(String::new(), |s| agora_model::rfc3339(*s));
    let last = acc
        .stamps
        .last()
        .map_or(String::new(), |s| agora_model::rfc3339(*s));
    let active: u64 = acc
        .stamps
        .windows(2)
        .map(|w| w[1] - w[0])
        .filter(|gap| *gap < IDLE_SECS)
        .sum();
    let (groups, context) = acc.requests.finish();
    Session {
        id,
        repo: acc.repo,
        first,
        last,
        active_minutes: active / 60,
        prompts: acc.prompts,
        compactions: acc.compactions,
        helpers: acc.helper_ids.len() as u64,
        context,
        tool_output_bytes: acc.tool_output.finish(),
        tools: acc.tools,
        skills: acc.skills,
        groups,
        waits: acc.waits,
        rereads: acc.rereads,
        effort_changes: acc.effort_changes,
    }
}

/// Feeds the checks from one tool call. Paths and commands are matched here and never kept
/// past the session: only the counts leave.
fn watch_tool(
    acc: &mut Acc,
    record: &Value,
    name: &str,
    input: Option<&Value>,
    inspect_waits: bool,
) {
    let agent = text(record, "agentId").unwrap_or("").to_string();
    let field = |k: &str| input.and_then(|i| text(i, k));
    match name {
        "Read" => {
            if let Some(path) = field("file_path") {
                acc.touched.entry(path.to_string()).or_default().0 += 1;
                let n = acc.reads.entry((agent, path.to_string())).or_default();
                *n += 1;
                if *n == 3 {
                    acc.rereads += 1;
                }
            }
        }
        "Edit" | "Write" | "NotebookEdit" => {
            if let Some(path) = field("file_path").or_else(|| field("notebook_path")) {
                acc.touched.entry(path.to_string()).or_default().1 += 1;
                acc.reads.remove(&(agent, path.to_string()));
            }
        }
        "Bash" if inspect_waits && field("command").is_some_and(waits) => acc.waits += 1,
        _ => {}
    }
}

/// True when a shell command waits: a `watch` word or flag, or a `sleep` of ten seconds or more.
pub fn waits(command: &str) -> bool {
    let words: Vec<&str> = command
        .split(|c: char| c.is_whitespace() || ";&|()".contains(c))
        .filter(|w| !w.is_empty())
        .collect();
    words.iter().enumerate().any(|(i, w)| {
        *w == "watch"
            || *w == "--watch"
            || (*w == "sleep"
                && words
                    .get(i + 1)
                    .and_then(|n| n.trim_end_matches('s').parse::<f64>().ok())
                    .is_some_and(|n| n >= 10.0))
    })
}

/// Every `.jsonl` file under `folder`, sorted; symbolic links are not followed.
pub fn files(folder: &Path) -> Result<Vec<(PathBuf, u64)>, SessionError> {
    let mut out = Vec::new();
    let mut todo = vec![folder.to_path_buf()];
    while let Some(dir) = todo.pop() {
        let read = std::fs::read_dir(&dir).map_err(|e| SessionError::Read {
            path: dir.clone(),
            message: e.to_string(),
        })?;
        for entry in read.flatten() {
            let Ok(meta) = std::fs::symlink_metadata(entry.path()) else {
                continue;
            };
            let path = entry.path();
            if meta.is_dir() {
                todo.push(path);
            } else if meta.is_file() && path.extension().is_some_and(|e| e == "jsonl") {
                out.push((path, meta.len()));
            }
        }
    }
    out.sort();
    Ok(out)
}

/// Reads every session file under each folder.
pub fn scan(folders: &[PathBuf], repos: &[RepoConfig]) -> Result<Scan, SessionError> {
    scan_with_waits(folders, repos, false)
}

/// Only inspect command text for waits on explicit per-run opt-in.
pub fn scan_with_waits(
    folders: &[PathBuf],
    repos: &[RepoConfig],
    inspect_waits: bool,
) -> Result<Scan, SessionError> {
    let mut reader = Reader::new(repos);
    reader.inspect_waits = inspect_waits;
    read_folders(reader, folders)
}

/// The local checks in the session files, by repository and time. Command text is read for
/// this alone, on the caller's request for one run.
pub fn scan_checks(
    folders: &[PathBuf],
    repos: &[RepoConfig],
    gates: &[Gate],
) -> Result<Vec<Timed>, SessionError> {
    let mut reader = Reader::new(repos);
    reader.time_checks = Some(gates);
    Ok(read_folders(reader, folders)?.checks)
}

fn read_folders(mut reader: Reader<'_>, folders: &[PathBuf]) -> Result<Scan, SessionError> {
    let mut seen = HashSet::new();
    for folder in folders {
        let root = folder.canonicalize().map_err(|e| SessionError::Read {
            path: folder.clone(),
            message: e.to_string(),
        })?;
        if folder.is_absolute() && root != *folder {
            return Err(SessionError::Read {
                path: folder.clone(),
                message: "session folder changed after consent".into(),
            });
        }
        for (path, _) in files(&root)? {
            let real = std::fs::canonicalize(&path).map_err(|e| SessionError::Read {
                path,
                message: e.to_string(),
            })?;
            if !real.starts_with(&root) {
                return Err(SessionError::Read {
                    path: real,
                    message: "record outside approved folder".into(),
                });
            }
            if seen.insert(real.clone()) {
                read_file(&mut reader, &real)?;
            }
        }
    }
    Ok(reader.finish())
}

fn read_file(reader: &mut Reader<'_>, path: &Path) -> Result<(), SessionError> {
    let err = |e: std::io::Error| SessionError::Read {
        path: path.to_path_buf(),
        message: e.to_string(),
    };
    let file = std::fs::File::open(path).map_err(err)?;
    let fallback = path
        .file_stem()
        .map_or(String::new(), |s| s.to_string_lossy().into_owned());
    reader.start_file();
    let mut lines = std::io::BufReader::new(file);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        if lines.read_until(b'\n', &mut buf).map_err(err)? == 0 {
            return Ok(());
        }
        if reader.line(&String::from_utf8_lossy(&buf), &fallback) == Next::Stop {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_verbatim_prefix_comes_off_drive_paths_only() {
        assert_eq!(plain(r"\\?\C:\code\alpha"), r"C:\code\alpha");
        assert_eq!(plain(r"\\?\UNC\server\share"), r"\\?\UNC\server\share");
        assert_eq!(plain("/home/someone/alpha"), "/home/someone/alpha");
    }

    fn repos() -> Vec<RepoConfig> {
        vec![RepoConfig {
            name: "app".into(),
            path: PathBuf::from("/w/app"),
        }]
    }

    fn read(lines: &[&str]) -> Scan {
        let repos = repos();
        let mut r = Reader::new(&repos);
        r.inspect_waits = true;
        r.start_file();
        for l in lines {
            if r.line(l, "f") == Next::Stop {
                break;
            }
        }
        r.finish()
    }

    const REPLY: &str = r#"{"type":"assistant","sessionId":"s1","cwd":"/w/app/src","requestId":"r1","effort":"high","timestamp":"2026-12-16T10:00:00.500Z","message":{"model":"m1","content":[{"type":"tool_use","name":"Read","input":{"file_path":"/w/app/a.rs"}}],"usage":{"input_tokens":3,"output_tokens":5,"cache_read_input_tokens":100,"cache_creation_input_tokens":7}}}"#;

    #[test]
    fn usage_counts_once_per_request_tools_every_line() {
        let s = read(&[REPLY, REPLY]);
        let g = &s.sessions[0].groups[0];
        assert_eq!(
            (g.requests, g.input, g.output, g.cache_read, g.cache_write),
            (1, 3, 5, 100, 7)
        );
        assert_eq!(s.sessions[0].tools["Read"], 2);
        assert_eq!(
            (g.model.as_str(), g.effort.as_str(), g.helper),
            ("m1", "high", false)
        );
    }

    #[test]
    fn late_usage_and_explicit_zero_each_measure_one_request() {
        let s = read(&[
            r#"{"type":"assistant","cwd":"/w/app","requestId":"r","message":{"model":"m"}}"#,
            r#"{"type":"assistant","requestId":"r","message":{"usage":{"input_tokens":0}}}"#,
            r#"{"type":"assistant","requestId":"r","message":{"usage":{"input_tokens":0}}}"#,
            r#"{"type":"assistant","requestId":"r","agentId":"h","isSidechain":true,"message":{"usage":{"cache_read_input_tokens":9}}}"#,
        ]);
        let session = &s.sessions[0];
        assert_eq!(
            session.context,
            Some(Context {
                requests: 2,
                first: 0,
                mean: 4,
                peak: 9
            })
        );
        assert_eq!(session.groups.len(), 2);
        assert!(session.groups.iter().all(|g| g.requests == 1));
    }

    #[test]
    fn other_types_and_bad_lines_are_counted_not_read() {
        let s = read(&[
            r#"{"type":"ai-title","sessionId":"s1","title":"SECRET"}"#,
            "not json",
            r#"[1,2]"#,
            REPLY,
        ]);
        assert_eq!(s.other_types["ai-title"], 1);
        assert_eq!(s.bad_lines, 2);
        assert_eq!(s.sessions.len(), 1);
    }

    #[test]
    fn parent_components_do_not_establish_repository_membership() {
        let outside = REPLY.replace("/w/app/src", "/w/app/../other");
        let s = read(&[&outside, REPLY]);
        assert_eq!(s.unmapped_files, 1);
        assert!(s.sessions.is_empty());
    }

    #[test]
    fn touches_cannot_escape_through_a_parent_component() {
        let outside = REPLY.replace("/w/app/a.rs", "/w/app/src/../../other/a.rs");
        let s = read(&[&outside]);
        assert!(s.touches.is_empty());
    }

    #[test]
    fn even_an_unknown_record_can_end_an_unmapped_file() {
        let s = read(&[r#"{"type":"elsewhere","cwd":"/w/other"}"#, REPLY]);
        assert_eq!(s.unmapped_files, 1);
        assert!(s.other_types.is_empty());
        assert!(s.sessions.is_empty());
    }

    #[test]
    fn a_malformed_working_directory_cannot_inherit_a_session() {
        let s = read(&[
            REPLY,
            r#"{"type":"user","sessionId":"s1","cwd":false,"message":{"content":"x"}}"#,
        ]);
        assert_eq!(s.sessions[0].prompts, 0);
        assert_eq!(s.unmapped_files, 1);
    }

    #[test]
    fn a_file_from_elsewhere_stops_at_its_first_record() {
        let away = REPLY.replace("/w/app/src", "/w/other");
        let s = read(&[&away, REPLY]);
        assert_eq!(s.unmapped_files, 1);
        assert!(s.sessions.is_empty());
    }

    #[test]
    fn prompts_compactions_helpers_and_skills() {
        let s = read(&[
            r#"{"type":"user","sessionId":"s1","cwd":"/w/app","message":{"content":"hello"}}"#,
            r#"{"type":"user","sessionId":"s1","cwd":"/w/app","isSidechain":true,"agentId":"h1","message":{"content":"task"}}"#,
            r#"{"type":"user","sessionId":"s1","cwd":"/w/app","message":{"content":[{"type":"tool_result"}]}}"#,
            r#"{"type":"system","sessionId":"s1","cwd":"/w/app","subtype":"compact_boundary"}"#,
            r#"{"type":"assistant","sessionId":"s1","cwd":"/w/app","isSidechain":true,"agentId":"h1","requestId":"r2","message":{"model":"m2","content":[{"type":"tool_use","name":"Skill","input":{"skill":"push"}},{"type":"tool_use","name":"mcp__srv__do"}]}}"#,
        ]);
        let x = &s.sessions[0];
        assert_eq!((x.prompts, x.compactions, x.helpers), (1, 1, 1));
        assert_eq!(x.skills["push"], 1);
        assert_eq!(x.tools["mcp:srv"], 1);
        assert!(x.groups[0].helper);
        assert_eq!(x.groups[0].effort, "default");
    }

    #[test]
    fn active_time_skips_idle_gaps() {
        let at = |t: &str| {
            REPLY
                .replace("2026-12-16T10:00:00.500Z", t)
                .replace("r1", t)
        };
        let s = read(&[
            &at("2026-12-16T10:00:00Z"),
            &at("2026-12-16T10:10:00Z"),
            &at("2026-12-16T11:10:00Z"),
            &at("2026-12-16T11:15:00Z"),
        ]);
        let x = &s.sessions[0];
        assert_eq!(x.active_minutes, 15);
        assert_eq!(
            (x.first.as_str(), x.last.as_str()),
            ("2026-12-16T10:00:00Z", "2026-12-16T11:15:00Z")
        );
    }

    #[test]
    fn waiting_commands() {
        for c in [
            "ci run watch 42",
            "x checks --watch",
            "sleep 30",
            "make && sleep 90s; ls",
        ] {
            assert!(waits(c), "{c}");
        }
        for c in [
            "sleep 2",
            "echo watched",
            "cargo test",
            "sleep",
            "stopwatch 30",
        ] {
            assert!(!waits(c), "{c}");
        }
    }

    #[test]
    fn a_third_read_with_no_edit_between_counts_once() {
        let call = |name: &str, key: &str, value: &str, req: &str| {
            format!(
                r#"{{"type":"assistant","sessionId":"s1","cwd":"/w/app","requestId":"{req}","message":{{"model":"m","content":[{{"type":"tool_use","name":"{name}","input":{{"{key}":"{value}"}}}}]}}}}"#
            )
        };
        let read = |f: &str, r: &str| call("Read", "file_path", f, r);
        let lines = [
            read("/a", "1"),
            read("/a", "2"),
            call("Edit", "file_path", "/a", "3"),
            read("/a", "4"),
            read("/a", "5"),
            read("/b", "6"),
            read("/b", "7"),
            read("/b", "8"),
            read("/b", "9"),
            call("Bash", "command", "sleep 15", "10"),
        ];
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let x = &read_all(&refs).sessions[0];
        assert_eq!((x.rereads, x.waits), (1, 1));
    }

    #[test]
    fn effort_changes_count_on_the_main_agent_only() {
        let at = |e: &str, r: &str, side: bool| {
            format!(
                r#"{{"type":"assistant","sessionId":"s1","cwd":"/w/app","isSidechain":{side},"agentId":"h","requestId":"{r}","effort":"{e}","message":{{"model":"m"}}}}"#
            )
        };
        let lines = [
            at("high", "1", false),
            at("low", "2", true),
            at("high", "3", false),
            at("xhigh", "4", false),
            at("high", "5", false),
        ];
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        assert_eq!(read_all(&refs).sessions[0].effort_changes, 2);
    }

    #[test]
    fn touches_keep_files_in_mapped_repositories_only() {
        let call = |name: &str, value: &str, req: &str| {
            format!(
                r#"{{"type":"assistant","sessionId":"s1","cwd":"/w/app","requestId":"{req}","message":{{"model":"m","content":[{{"type":"tool_use","name":"{name}","input":{{"file_path":"{value}"}}}}]}}}}"#
            )
        };
        let lines = [
            call("Read", "/w/app/src/lib.rs", "1"),
            call("Read", "/w/app/src/lib.rs", "2"),
            call("Edit", "/w/app/src/lib.rs", "3"),
            call("Write", "/w/app/README.md", "4"),
            call("Read", "/home/me/private/notes.md", "5"),
            call("Read", "/w/app", "6"),
        ];
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        let got = read_all(&refs).touches;
        let want = |path: &str, reads, edits| Touch {
            session: "s1".into(),
            repo: "app".into(),
            path: path.into(),
            reads,
            edits,
        };
        assert_eq!(got, vec![want("README.md", 0, 1), want("src/lib.rs", 2, 1)]);
    }

    fn read_all(lines: &[&str]) -> Scan {
        read(lines)
    }

    #[test]
    fn seconds_round_trips_with_rfc3339() {
        for t in [
            "1970-01-01T00:00:00Z",
            "2000-02-29T12:34:56Z",
            "2026-12-16T03:02:11Z",
        ] {
            assert_eq!(agora_model::rfc3339(seconds(t).expect("parses")), t);
        }
        assert_eq!(
            seconds("2026-12-16T03:02:11.999Z"),
            seconds("2026-12-16T03:02:11Z")
        );
        assert_eq!(seconds("2026-13-01T00:00:00Z"), None);
        assert_eq!(seconds("yesterday"), None);
    }
}
