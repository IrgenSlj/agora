//! A hash-chained, append-only log of scans, as JSON Lines.
//!
//! Each line is one entry: the facts added and removed since the entry before it, and the
//! hash of that entry. Opening the log replays every line and checks the chain. The log is
//! never repaired or truncated here.

#![forbid(unsafe_code)]

use agora_hash::{hex, sha256};
use agora_model::Fact;
use agora_model::agora_json::{self, Object, ToJson, Value, obj};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

mod positions;
pub use positions::Position;

/// Why the log could not be read or written.
#[derive(Debug)]
pub enum LogError {
    /// A file or folder could not be read or written.
    Io {
        /// The path involved.
        path: PathBuf,
        /// What the system said.
        message: String,
    },
    /// A line is not a valid entry.
    BadLine {
        /// The line, counting from 1.
        line: usize,
        /// What is wrong with it.
        reason: String,
    },
    /// The hash of a line does not match its content.
    BadHash {
        /// The line, counting from 1.
        line: usize,
    },
    /// A line does not point at the hash of the line before it.
    BadPrev {
        /// The line, counting from 1.
        line: usize,
    },
    /// The sequence numbers skip or repeat.
    BadSeq {
        /// The line, counting from 1.
        line: usize,
        /// The number that should be there.
        expected: u64,
        /// The number that is there.
        found: u64,
    },
    /// An entry removes a fact that is not there, or adds one twice.
    Inconsistent {
        /// The line, counting from 1.
        line: usize,
        /// What is wrong with it.
        reason: String,
    },
    /// The last line has no newline: a write was cut short.
    Torn {
        /// The line, counting from 1.
        line: usize,
    },
    /// Another writer holds the lock file.
    Locked {
        /// The lock file.
        path: PathBuf,
    },
    /// The log changed on disk since it was opened.
    Changed {
        /// The log file.
        path: PathBuf,
    },
    /// A saved position cannot be read or does not belong to this log.
    Position {
        /// The positions file.
        path: PathBuf,
        /// What is wrong with it.
        reason: String,
    },
}

impl fmt::Display for LogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, message } => write!(f, "{}: {message}", path.display()),
            Self::BadLine { line, reason } => write!(f, "log line {line}: {reason}"),
            Self::BadHash { line } => write!(f, "log line {line}: the hash does not match"),
            Self::BadPrev { line } => {
                write!(f, "log line {line}: it does not follow the line before it")
            }
            Self::BadSeq {
                line,
                expected,
                found,
            } => write!(
                f,
                "log line {line}: expected entry {expected}, found {found}"
            ),
            Self::Inconsistent { line, reason } => write!(f, "log line {line}: {reason}"),
            Self::Torn { line } => write!(
                f,
                "log line {line}: the last line is cut short (a torn write); the log is not repaired"
            ),
            Self::Locked { path } => write!(
                f,
                "the log is locked by {}; if no agora is running, delete that file",
                path.display()
            ),
            Self::Changed { path } => write!(
                f,
                "{} changed while agora ran; run the command again",
                path.display()
            ),
            Self::Position { path, reason } => {
                write!(f, "saved position in {}: {reason}", path.display())
            }
        }
    }
}

impl std::error::Error for LogError {}

fn io_error(path: &Path, e: &std::io::Error) -> LogError {
    LogError::Io {
        path: path.to_path_buf(),
        message: e.to_string(),
    }
}

/// What differs between the log's state and a scan.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    /// Facts in the scan that the log does not hold.
    pub added: Vec<Fact>,
    /// Facts the log holds that the scan no longer has.
    pub removed: Vec<Fact>,
}

impl Change {
    /// True when nothing was added or removed.
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty()
    }
}

/// One line of the log.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Position in the log, from 1.
    pub seq: u64,
    /// When it was written, RFC 3339 in UTC.
    pub at: String,
    /// The hash of the entry before it, or empty for the first.
    pub prev: String,
    /// Facts that appeared.
    pub added: Vec<Fact>,
    /// Facts that went away.
    pub removed: Vec<Fact>,
    /// The hash of this entry, in lowercase hexadecimal.
    pub hash: String,
}

fn body(seq: u64, at: &str, prev: &str, added: &[Fact], removed: &[Fact]) -> Object {
    Object::new()
        .with("v", 1u8)
        .with("seq", seq)
        .with("at", at)
        .with("prev", prev)
        .with(
            "added",
            added.iter().map(ToJson::to_json).collect::<Vec<_>>(),
        )
        .with(
            "removed",
            removed.iter().map(ToJson::to_json).collect::<Vec<_>>(),
        )
}

fn hash_of(body: &Object) -> String {
    hex(&sha256(
        agora_json::to_canonical(&Value::Object(body.clone())).as_bytes(),
    ))
}

impl Entry {
    /// Builds an entry and computes its hash.
    pub fn new(seq: u64, at: &str, prev: &str, change: Change) -> Entry {
        let hash = hash_of(&body(seq, at, prev, &change.added, &change.removed));
        Entry {
            seq,
            at: at.to_string(),
            prev: prev.to_string(),
            added: change.added,
            removed: change.removed,
            hash,
        }
    }

    /// The entry as one line of text, without the newline.
    pub fn to_line(&self) -> String {
        let o = body(self.seq, &self.at, &self.prev, &self.added, &self.removed)
            .with("hash", &self.hash);
        agora_json::to_string(&Value::Object(o))
    }

    fn from_line(line: usize, text: &str) -> Result<Entry, LogError> {
        let bad = |reason: String| LogError::BadLine { line, reason };
        let value = agora_json::parse(text).map_err(|e| bad(e.to_string()))?;
        let Value::Object(mut object) = value else {
            return Err(bad("not an object".into()));
        };
        let stored = match object.remove("hash") {
            Some(Value::String(h)) => h,
            _ => return Err(bad("missing hash".into())),
        };
        if hash_of(&object) != stored {
            return Err(LogError::BadHash { line });
        }
        let value = Value::Object(object);
        let o = obj(&value).map_err(|e| bad(e.to_string()))?;
        let version: u32 = o.req("v").map_err(|e| bad(e.to_string()))?;
        if version != 1 {
            return Err(bad(format!("unknown version {version}")));
        }
        let read = |e: agora_json::FromJsonError| bad(e.to_string());
        Ok(Entry {
            seq: o.req("seq").map_err(read)?,
            at: o.req("at").map_err(read)?,
            prev: o.req("prev").map_err(read)?,
            added: o.req("added").map_err(read)?,
            removed: o.req("removed").map_err(read)?,
            hash: stored,
        })
    }
}

type Identity = (String, String, String, String);

/// A fact's identity: subject, key, source and the canonical form of its value.
/// The fact's own time and version are left out on purpose.
fn identity(f: &Fact) -> Identity {
    (
        f.subject.clone(),
        f.key.clone(),
        f.source.clone(),
        agora_json::to_canonical(&f.value),
    )
}

fn sorted_by_identity(map: BTreeMap<Identity, Fact>) -> Vec<Fact> {
    // The order of Identity puts subject first, then key, then source.
    // The spec order is subject, key, value, so sort again on that.
    let mut keyed: Vec<(Identity, Fact)> = map.into_iter().collect();
    keyed.sort_by(|a, b| (&a.0.0, &a.0.1, &a.0.3, &a.0.2).cmp(&(&b.0.0, &b.0.1, &b.0.3, &b.0.2)));
    keyed.into_iter().map(|(_, f)| f).collect()
}

/// An open log: its entries and the facts they add up to.
#[derive(Debug)]
pub struct Log {
    path: PathBuf,
    entries: Vec<Entry>,
    state: BTreeMap<Identity, Fact>,
    bytes: u64,
    /// The last line as it stands on disk, without its newline.
    head: Vec<u8>,
}

/// What a checked entry does to the facts held.
#[derive(Default)]
struct Step {
    removed: BTreeSet<Identity>,
    added: BTreeMap<Identity, Fact>,
}

/// Stable local identifier for a canonical checkout path.
pub fn local_path_id(path: &Path) -> String {
    agora_hash::hex(&agora_hash::sha256(path.as_os_str().as_encoded_bytes()))
}

impl Log {
    /// Copy an existing verified history to a new path. Both paths use the
    /// append locks so an Agora writer cannot change the inputs during adoption.
    pub fn adopt(source: &Path, target: &Path) -> Result<(), LogError> {
        let fail = |path: &Path, error: &std::io::Error| io_error(path, error);
        if let Some(dir) = target.parent().filter(|dir| !dir.as_os_str().is_empty()) {
            fs::create_dir_all(dir).map_err(|error| fail(dir, &error))?;
        }
        let _source_lock = Lock::take(&lock_path(source))?;
        let _target_lock = Lock::take(&lock_path(target))?;
        match target.symlink_metadata() {
            Ok(_) => {
                return Err(io_error(
                    target,
                    &std::io::Error::new(
                        std::io::ErrorKind::AlreadyExists,
                        "collection history already exists",
                    ),
                ));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(fail(target, &error)),
        }
        let mut input = File::open(source).map_err(|error| fail(source, &error))?;
        let scratch = target.with_extension(format!("adopt-{}", std::process::id()));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut output = options
            .open(&scratch)
            .map_err(|error| fail(&scratch, &error))?;
        let result = (|| {
            std::io::copy(&mut input, &mut output).map_err(|error| fail(&scratch, &error))?;
            output.sync_all().map_err(|error| fail(&scratch, &error))?;
            drop(output);
            Self::open(&scratch)?;
            fs::rename(&scratch, target).map_err(|error| fail(target, &error))?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&scratch);
        }
        result
    }

    /// Reads and checks the whole log. A missing file is an empty log.
    pub fn open(path: &Path) -> Result<Log, LogError> {
        let mut log = Log {
            path: path.to_path_buf(),
            entries: Vec::new(),
            state: BTreeMap::new(),
            bytes: 0,
            head: Vec::new(),
        };
        let data = match fs::read(path) {
            Ok(d) => d,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(log),
            Err(e) => return Err(io_error(path, &e)),
        };
        log.bytes = data.len() as u64;
        if data.last().is_some_and(|b| *b != b'\n') {
            let line = data.iter().filter(|b| **b == b'\n').count() + 1;
            return Err(LogError::Torn { line });
        }
        let lines = data.strip_suffix(b"\n").map_or(&data[..], |d| d);
        if data.is_empty() {
            return Ok(log);
        }
        for (i, raw) in lines.split(|b| *b == b'\n').enumerate() {
            let line = i + 1;
            let text = std::str::from_utf8(raw).map_err(|_| LogError::BadLine {
                line,
                reason: "not UTF-8".into(),
            })?;
            let entry = Entry::from_line(line, text)?;
            let step = log.check(line, &entry)?;
            log.apply(entry, step);
            log.head = raw.to_vec();
        }
        Ok(log)
    }

    /// Whether an entry may follow the ones held. Changes nothing, so a refused entry leaves
    /// the log usable. Returns the identities to take out and to put in.
    fn check(&self, line: usize, entry: &Entry) -> Result<Step, LogError> {
        let expected = self.entries.len() as u64 + 1;
        if entry.seq != expected {
            return Err(LogError::BadSeq {
                line,
                expected,
                found: entry.seq,
            });
        }
        if entry.prev != self.last_hash() {
            return Err(LogError::BadPrev { line });
        }
        let wrong = |what: &str, f: &Fact| LogError::Inconsistent {
            line,
            reason: format!("{what}: {} {}", f.subject, f.key),
        };
        let mut step = Step::default();
        for f in &entry.removed {
            let id = identity(f);
            if !self.state.contains_key(&id) || !step.removed.insert(id) {
                return Err(wrong("it removes a fact that is not there", f));
            }
        }
        for f in &entry.added {
            let id = identity(f);
            let held = self.state.contains_key(&id) && !step.removed.contains(&id);
            if held || step.added.insert(id, f.clone()).is_some() {
                return Err(wrong("it adds a fact twice", f));
            }
        }
        Ok(step)
    }

    /// Takes in an entry that `check` let through.
    fn apply(&mut self, entry: Entry, step: Step) {
        for id in &step.removed {
            self.state.remove(id);
        }
        self.state.extend(step.added);
        self.entries.push(entry);
    }

    fn last_hash(&self) -> &str {
        self.entries.last().map_or("", |e| e.hash.as_str())
    }

    /// The entries, oldest first.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The facts the log holds now, in order.
    pub fn facts(&self) -> Vec<Fact> {
        sorted_by_identity(self.state.clone())
    }

    /// Facts after a verified sequence, with zero denoting the initial empty state.
    /// Undo only the suffix, so a recent reader need not replay the whole history again.
    pub fn facts_at(&self, sequence: usize) -> Option<Vec<Fact>> {
        let suffix = self.entries.get(sequence..)?;
        if sequence == 0 {
            return Some(Vec::new());
        }
        let mut state = self.state.clone();
        for entry in suffix.iter().rev() {
            for fact in &entry.added {
                state.remove(&identity(fact));
            }
            for fact in &entry.removed {
                state.insert(identity(fact), fact.clone());
            }
        }
        Some(sorted_by_identity(state))
    }

    /// What differs between the log's state and a scan.
    pub fn changes(&self, current: &[Fact]) -> Change {
        let mut now: BTreeMap<Identity, Fact> = BTreeMap::new();
        for f in current {
            now.entry(identity(f)).or_insert_with(|| f.clone());
        }
        let added = now
            .iter()
            .filter(|(k, _)| !self.state.contains_key(*k))
            .map(|(k, f)| (k.clone(), f.clone()))
            .collect();
        let removed = self
            .state
            .iter()
            .filter(|(k, _)| !now.contains_key(*k))
            .map(|(k, f)| (k.clone(), f.clone()))
            .collect();
        Change {
            added: sorted_by_identity(added),
            removed: sorted_by_identity(removed),
        }
    }

    /// Appends one entry for a change, unless it is empty. Returns the entry written.
    ///
    /// The entry is checked before anything is written. After a failed write or sync the file
    /// may hold part of a line: open the log again before another append.
    pub fn append(&mut self, change: Change, at: &str) -> Result<Option<Entry>, LogError> {
        if change.is_empty() {
            return Ok(None);
        }
        let seq = self.entries.len() as u64 + 1;
        let entry = Entry::new(seq, at, self.last_hash(), change);
        let step = self.check(self.entries.len() + 1, &entry)?;
        if let Some(dir) = self.path.parent().filter(|d| !d.as_os_str().is_empty()) {
            fs::create_dir_all(dir).map_err(|e| io_error(dir, &e))?;
        }
        let _lock = Lock::take(&self.lock_path())?;
        if !self.is_current().map_err(|e| io_error(&self.path, &e))? {
            return Err(LogError::Changed {
                path: self.path.clone(),
            });
        }
        let head = entry.to_line();
        let mut file = OpenOptions::new()
            .append(true)
            .create(true)
            .open(&self.path)
            .map_err(|e| io_error(&self.path, &e))?;
        file.write_all(format!("{head}\n").as_bytes())
            .map_err(|e| io_error(&self.path, &e))?;
        file.sync_data().map_err(|e| io_error(&self.path, &e))?;
        self.bytes += head.len() as u64 + 1;
        self.head = head.into_bytes();
        self.apply(entry.clone(), step);
        Ok(Some(entry))
    }

    /// Whether the file still has the length and the last line this log was opened with.
    fn is_current(&self) -> std::io::Result<bool> {
        let mut file = match File::open(&self.path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(self.bytes == 0),
            Err(e) => return Err(e),
        };
        if file.metadata()?.len() != self.bytes {
            return Ok(false);
        }
        if self.head.is_empty() {
            return Ok(true);
        }
        file.seek(SeekFrom::Start(self.bytes - self.head.len() as u64 - 1))?;
        let mut tail = Vec::new();
        file.read_to_end(&mut tail)?;
        Ok(tail.strip_suffix(b"\n") == Some(&self.head[..]))
    }

    fn lock_path(&self) -> PathBuf {
        lock_path(&self.path)
    }
}

fn lock_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".lock");
    PathBuf::from(name)
}

/// A lock file that is removed when it goes out of scope.
struct Lock(PathBuf);

impl Lock {
    fn take(path: &Path) -> Result<Lock, LogError> {
        match OpenOptions::new().write(true).create_new(true).open(path) {
            Ok(_) => Ok(Lock(path.to_path_buf())),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(LogError::Locked {
                path: path.to_path_buf(),
            }),
            Err(e) => Err(io_error(path, &e)),
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_model::json;
    use std::sync::atomic::{AtomicUsize, Ordering};

    pub(crate) struct Temp(pub(crate) PathBuf);

    impl Temp {
        pub(crate) fn new() -> Temp {
            static N: AtomicUsize = AtomicUsize::new(0);
            let dir = std::env::temp_dir().join(format!(
                "agora-log-test-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&dir).expect("temp dir");
            Temp(dir)
        }

        fn log(&self) -> PathBuf {
            self.0.join("log.jsonl")
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn fact(subject: &str, key: &str, value: Value, at: &str) -> Fact {
        Fact::new(subject, key, value, "test", at)
    }

    fn scan() -> Vec<Fact> {
        vec![
            fact("crate:r/a", "cargo.version", json!("0.1.0"), "t1"),
            fact("crate:r/a", "cargo.uses", json!("b"), "t1"),
            fact("crate:r/a", "cargo.uses", json!("c"), "t1"),
        ]
    }

    fn write_first(t: &Temp) -> Log {
        let mut log = Log::open(&t.log()).expect("open");
        let change = log.changes(&scan());
        log.append(change, "2026-01-01T00:00:00Z").expect("append");
        log
    }

    #[test]
    fn the_first_entry_holds_every_fact() {
        let t = Temp::new();
        let mut log = Log::open(&t.log()).expect("open");
        let change = log.changes(&scan());
        assert_eq!(change.added.len(), 3);
        let entry = log
            .append(change, "2026-01-01T00:00:00Z")
            .expect("append")
            .expect("an entry");
        assert_eq!(entry.seq, 1);
        assert_eq!(entry.prev, "");
        assert_eq!(entry.hash.len(), 64);
        let text = fs::read_to_string(t.log()).expect("read");
        assert_eq!(text.lines().count(), 1);
        assert!(text.ends_with('\n'));
        assert!(!t.0.join("log.jsonl.lock").exists());
        assert_eq!(Log::open(&t.log()).expect("reopen").facts().len(), 3);
    }

    #[test]
    fn a_rescan_with_no_change_appends_nothing() {
        let t = Temp::new();
        let mut log = write_first(&t);
        let later: Vec<Fact> = scan()
            .into_iter()
            .map(|mut f| {
                f.at = "t2".into();
                f
            })
            .collect();
        let change = log.changes(&later);
        assert!(change.is_empty());
        assert!(log.append(change, "x").expect("append").is_none());
        assert_eq!(
            fs::read_to_string(t.log()).expect("read").lines().count(),
            1
        );
    }

    #[test]
    fn a_value_change_is_one_removed_and_one_added() {
        let t = Temp::new();
        let mut log = write_first(&t);
        let mut now = scan();
        now[0].value = json!("0.2.0");
        let change = log.changes(&now);
        assert_eq!(change.removed.len(), 1);
        assert_eq!(change.added.len(), 1);
        assert_eq!(change.removed[0].value, json!("0.1.0"));
        assert_eq!(change.added[0].value, json!("0.2.0"));
        let entry = log
            .append(change, "2026-01-02T00:00:00Z")
            .expect("append")
            .expect("an entry");
        assert_eq!(entry.seq, 2);
        assert_eq!(entry.prev, log.entries()[0].hash);
        let again = Log::open(&t.log()).expect("reopen");
        assert_eq!(again.entries().len(), 2);
        assert!(again.changes(&now).is_empty());
    }

    #[test]
    fn changes_are_sorted() {
        let t = Temp::new();
        let log = Log::open(&t.log()).expect("open");
        let mut now = scan();
        now.reverse();
        let change = log.changes(&now);
        let keys: Vec<_> = change
            .added
            .iter()
            .map(|f| (f.key.as_str(), agora_json::to_canonical(&f.value)))
            .collect();
        assert_eq!(
            keys,
            vec![
                ("cargo.uses", "\"b\"".to_string()),
                ("cargo.uses", "\"c\"".to_string()),
                ("cargo.version", "\"0.1.0\"".to_string()),
            ]
        );
    }

    #[test]
    fn an_edited_value_is_found_on_its_line() {
        let t = Temp::new();
        let mut log = write_first(&t);
        let mut now = scan();
        now.push(fact("crate:r/a", "cargo.edition", json!("2024"), "t"));
        let change = log.changes(&now);
        log.append(change, "2026-01-02T00:00:00Z").expect("append");
        let text = fs::read_to_string(t.log()).expect("read");
        let edited = text.replacen("2024", "2021", 1);
        assert_ne!(text, edited);
        fs::write(t.log(), edited).expect("write");
        match Log::open(&t.log()) {
            Err(LogError::BadHash { line }) => assert_eq!(line, 2),
            other => panic!("expected a bad hash, got {other:?}"),
        }
    }

    #[test]
    fn a_broken_prev_is_found() {
        let t = Temp::new();
        let log = write_first(&t);
        let wrong = Entry::new(
            2,
            "2026-01-02T00:00:00Z",
            "not the previous hash",
            Change {
                added: vec![fact("crate:r/a", "cargo.edition", json!("2024"), "t")],
                removed: vec![],
            },
        );
        let mut text = fs::read_to_string(t.log()).expect("read");
        text.push_str(&wrong.to_line());
        text.push('\n');
        fs::write(t.log(), text).expect("write");
        assert_eq!(log.entries().len(), 1);
        match Log::open(&t.log()) {
            Err(LogError::BadPrev { line }) => assert_eq!(line, 2),
            other => panic!("expected a broken prev, got {other:?}"),
        }
    }

    #[test]
    fn a_gap_in_seq_is_found() {
        let t = Temp::new();
        let log = write_first(&t);
        let skip = Entry::new(
            3,
            "2026-01-02T00:00:00Z",
            &log.entries()[0].hash,
            Change::default(),
        );
        let mut text = fs::read_to_string(t.log()).expect("read");
        text.push_str(&skip.to_line());
        text.push('\n');
        fs::write(t.log(), text).expect("write");
        match Log::open(&t.log()) {
            Err(LogError::BadSeq {
                line: 2,
                expected: 2,
                found: 3,
            }) => {}
            other => panic!("expected a gap, got {other:?}"),
        }
    }

    #[test]
    fn a_torn_tail_is_reported_and_left_alone() {
        let t = Temp::new();
        write_first(&t);
        let mut text = fs::read_to_string(t.log()).expect("read");
        text.push_str("{\"v\":1,\"seq\":2");
        fs::write(t.log(), &text).expect("write");
        match Log::open(&t.log()) {
            Err(LogError::Torn { line }) => assert_eq!(line, 2),
            other => panic!("expected a torn write, got {other:?}"),
        }
        assert_eq!(fs::read_to_string(t.log()).expect("read"), text);
    }

    #[test]
    fn garbage_names_its_line() {
        let t = Temp::new();
        fs::write(t.log(), "not json\n").expect("write");
        match Log::open(&t.log()) {
            Err(LogError::BadLine { line, .. }) => assert_eq!(line, 1),
            other => panic!("expected a bad line, got {other:?}"),
        }
    }

    #[test]
    fn an_existing_lock_stops_the_write() {
        let t = Temp::new();
        let mut log = Log::open(&t.log()).expect("open");
        let lock = t.0.join("log.jsonl.lock");
        fs::write(&lock, "").expect("lock");
        let change = log.changes(&scan());
        let err = log
            .append(change, "2026-01-01T00:00:00Z")
            .expect_err("locked");
        assert!(matches!(err, LogError::Locked { .. }));
        assert!(err.to_string().contains("log.jsonl.lock"));
        assert!(err.to_string().contains("delete"));
        assert!(!t.log().exists());
        assert!(lock.exists());
    }

    #[test]
    fn the_lock_is_removed_after_an_error() {
        let t = Temp::new();
        write_first(&t);
        let mut stale = Log::open(&t.log()).expect("open");
        write_first_again(&t);
        let change = stale.changes(&[]);
        let err = stale.append(change, "x").expect_err("changed");
        assert!(matches!(err, LogError::Changed { .. }));
        assert!(!t.0.join("log.jsonl.lock").exists());
    }

    #[test]
    fn a_change_that_does_not_fit_writes_nothing_and_leaves_the_log_usable() {
        let t = Temp::new();
        let ghost = fact("crate:r/ghost", "cargo.version", json!("9"), "t");
        let new = fact("crate:r/a", "cargo.edition", json!("2024"), "t");
        let mut empty = Log::open(&t.log()).expect("open");
        let missing = Change {
            added: vec![],
            removed: vec![ghost.clone()],
        };
        empty.append(missing, "x").expect_err("nothing to remove");
        assert!(!t.log().exists());

        let mut log = write_first(&t);
        let bytes = fs::read(t.log()).expect("read");
        let held = scan();
        let bad = [
            (vec![], vec![held[0].clone(), ghost]),
            (vec![], vec![held[0].clone(), held[0].clone()]),
            (vec![new.clone(), new.clone()], vec![held[0].clone()]),
            (vec![held[1].clone()], vec![held[0].clone()]),
        ];
        for (added, removed) in bad {
            let err = log.append(Change { added, removed }, "x");
            assert!(matches!(err, Err(LogError::Inconsistent { line: 2, .. })));
            assert_eq!(fs::read(t.log()).expect("read"), bytes);
            assert_eq!(log.facts().len(), 3);
        }
        let swap = Change {
            added: vec![new, held[0].clone()],
            removed: vec![held[0].clone()],
        };
        log.append(swap, "x").expect("append").expect("an entry");
        let again = Log::open(&t.log()).expect("reopen");
        assert_eq!((again.entries().len(), again.facts()), (2, log.facts()));
    }

    #[test]
    fn a_log_replaced_by_one_of_the_same_length_is_refused() {
        let t = Temp::new();
        let mut stale = write_first(&t);
        let text = fs::read_to_string(t.log()).expect("read");
        fs::remove_file(t.log()).expect("remove");
        let mut other = Log::open(&t.log()).expect("open");
        let change = other.changes(&scan());
        other
            .append(change, "2026-01-09T00:00:00Z")
            .expect("append");
        let swapped = fs::read_to_string(t.log()).expect("read");
        assert_eq!(text.len(), swapped.len());
        let err = stale.append(stale.changes(&[]), "x").expect_err("changed");
        assert!(matches!(err, LogError::Changed { .. }));
        assert_eq!(fs::read_to_string(t.log()).expect("read"), swapped);
    }

    fn write_first_again(t: &Temp) {
        let mut other = Log::open(&t.log()).expect("open");
        let mut now = scan();
        now.pop();
        let change = other.changes(&now);
        other
            .append(change, "2026-01-03T00:00:00Z")
            .expect("append");
    }
}
