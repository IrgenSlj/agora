//! A hash-chained, append-only log of scans, as JSON Lines.
//!
//! Each line is one entry: the facts added and removed since the entry before it, and the
//! hash of that entry. When a held list changes, the line stores a patch on the old list, not
//! both lists. Opening the log replays every line and checks the chain. The log is never
//! repaired or truncated here.

#![cfg_attr(not(test), warn(clippy::unwrap_used))]
#![forbid(unsafe_code)]

use agora_hash::{hex, sha256};
use agora_model::Fact;
use agora_model::agora_json::{self, Object, ToJson, Value, obj};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

mod patch;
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
    /// The held lists this entry's line stores as patches. Their facts are in `added` and
    /// `removed` too, whole.
    patches: Vec<Patched>,
}

/// A held list that an entry changes by a patch, with the new fact's version and time.
#[derive(Clone, Debug, PartialEq)]
struct Patched {
    subject: String,
    key: String,
    source: String,
    v: u32,
    at: String,
    hunks: Vec<patch::Hunk>,
}

impl Patched {
    fn covers(&self, f: &Fact) -> bool {
        f.subject == self.subject && f.key == self.key && f.source == self.source
    }

    fn covers_same(&self, other: &Patched) -> bool {
        other.subject == self.subject && other.key == self.key && other.source == self.source
    }

    fn to_json(&self) -> Value {
        Value::Object(
            Object::new()
                .with("subject", &self.subject)
                .with("key", &self.key)
                .with("source", &self.source)
                .with("v", self.v)
                .with("at", &self.at)
                .with("patch", patch::to_json(&self.hunks)),
        )
    }

    fn from_json(value: &Value) -> Result<Patched, String> {
        let o = obj(value).map_err(|e| e.to_string())?;
        let text = |e: agora_json::FromJsonError| e.to_string();
        Ok(Patched {
            subject: o.req("subject").map_err(text)?,
            key: o.req("key").map_err(text)?,
            source: o.req("source").map_err(text)?,
            v: o.req("v").map_err(text)?,
            at: o.req("at").map_err(text)?,
            hunks: patch::from_json(value.get("patch").unwrap_or(&Value::Null))?,
        })
    }
}

/// An entry as stored: version 1 when nothing is patched, as every line before patches was.
fn body(
    seq: u64,
    at: &str,
    prev: &str,
    added: &[Fact],
    removed: &[Fact],
    patches: &[Patched],
) -> Object {
    let whole = |list: &[Fact]| {
        list.iter()
            .filter(|f| !patches.iter().any(|p| p.covers(f)))
            .map(ToJson::to_json)
            .collect::<Vec<_>>()
    };
    let o = Object::new()
        .with("v", if patches.is_empty() { 1u8 } else { 2u8 })
        .with("seq", seq)
        .with("at", at)
        .with("prev", prev)
        .with("added", whole(added))
        .with("removed", whole(removed));
    if patches.is_empty() {
        return o;
    }
    o.with(
        "changed",
        patches.iter().map(Patched::to_json).collect::<Vec<_>>(),
    )
}

fn hash_of(body: &Object) -> String {
    hex(&sha256(
        agora_json::to_canonical(&Value::Object(body.clone())).as_bytes(),
    ))
}

impl Entry {
    /// Builds an entry that stores every fact whole, and computes its hash.
    pub fn new(seq: u64, at: &str, prev: &str, change: Change) -> Entry {
        Self::with_patches(seq, at, prev, change, Vec::new())
    }

    fn with_patches(
        seq: u64,
        at: &str,
        prev: &str,
        change: Change,
        patches: Vec<Patched>,
    ) -> Entry {
        let hash = hash_of(&body(
            seq,
            at,
            prev,
            &change.added,
            &change.removed,
            &patches,
        ));
        Entry {
            seq,
            at: at.to_string(),
            prev: prev.to_string(),
            added: change.added,
            removed: change.removed,
            hash,
            patches,
        }
    }

    /// The entry as one line of text, without the newline.
    pub fn to_line(&self) -> String {
        let o = body(
            self.seq,
            &self.at,
            &self.prev,
            &self.added,
            &self.removed,
            &self.patches,
        )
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
        let patches = match (version, value.get("changed")) {
            (1, None) => Vec::new(),
            (2, Some(Value::Array(list))) if !list.is_empty() => list
                .iter()
                .map(Patched::from_json)
                .collect::<Result<_, _>>()
                .map_err(|e| bad(format!("changed: {e}")))?,
            (1 | 2, _) => return Err(bad(format!("version {version} with the wrong changed"))),
            _ => return Err(bad(format!("unknown version {version}"))),
        };
        let read = |e: agora_json::FromJsonError| bad(e.to_string());
        Ok(Entry {
            seq: o.req("seq").map_err(read)?,
            at: o.req("at").map_err(read)?,
            prev: o.req("prev").map_err(read)?,
            added: o.req("added").map_err(read)?,
            removed: o.req("removed").map_err(read)?,
            hash: stored,
            patches,
        })
    }
}

/// Sorts facts as the log stores them: by subject, key, value, then source.
fn sort_facts(list: &mut [Fact]) {
    list.sort_by_cached_key(|f| {
        let (subject, key, source, value) = identity(f);
        (subject, key, value, source)
    });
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
            let mut entry = Entry::from_line(line, text)?;
            log.resolve(line, &mut entry)?;
            let step = log.check(line, &entry)?;
            log.apply(entry, step);
            log.head = raw.to_vec();
        }
        Ok(log)
    }

    /// The facts held with this subject, key and source: at most two, enough to tell one
    /// from many.
    fn held_with(&self, subject: &str, key: &str, source: &str) -> Vec<&Fact> {
        let from = (
            subject.to_string(),
            key.to_string(),
            source.to_string(),
            String::new(),
        );
        self.state
            .range(from..)
            .take_while(|(id, _)| id.0 == subject && id.1 == key && id.2 == source)
            .take(2)
            .map(|(_, f)| f)
            .collect()
    }

    /// The lists in a change that can be stored as patches: a fact whose value is a list,
    /// held once, that the change removes and adds once, with a new list.
    fn patches_for(&self, change: &Change) -> Vec<Patched> {
        let same =
            |a: &Fact, b: &Fact| a.subject == b.subject && a.key == b.key && a.source == b.source;
        let mut patches = Vec::new();
        for new in &change.added {
            let Value::Array(new_list) = &new.value else {
                continue;
            };
            let mut gone = change.removed.iter().filter(|f| same(f, new));
            let (Some(old), None) = (gone.next(), gone.next()) else {
                continue;
            };
            let Value::Array(old_list) = &old.value else {
                continue;
            };
            if change.added.iter().filter(|f| same(f, new)).count() != 1
                || self.held_with(&new.subject, &new.key, &new.source).len() != 1
            {
                continue;
            }
            patches.push(Patched {
                subject: new.subject.clone(),
                key: new.key.clone(),
                source: new.source.clone(),
                v: new.v,
                at: new.at.clone(),
                hunks: patch::diff(old_list, new_list),
            });
        }
        patches
    }

    /// Puts the facts a line stores as patches back in the entry, whole, from the facts held.
    fn resolve(&self, line: usize, entry: &mut Entry) -> Result<(), LogError> {
        if entry.patches.is_empty() {
            return Ok(());
        }
        let wrong = |p: &Patched, what: &str| LogError::Inconsistent {
            line,
            reason: format!("{what}: {} {}", p.subject, p.key),
        };
        for (n, p) in entry.patches.iter().enumerate() {
            let twice = entry.patches[..n].iter().any(|q| q.covers_same(p));
            let whole = entry
                .added
                .iter()
                .chain(&entry.removed)
                .any(|f| p.covers(f));
            if twice || whole {
                return Err(wrong(p, "it changes a fact twice"));
            }
            let held = self.held_with(&p.subject, &p.key, &p.source);
            let [old] = held.as_slice() else {
                return Err(wrong(p, "it patches a fact that is not held once"));
            };
            let Value::Array(old_list) = &old.value else {
                return Err(wrong(p, "it patches a fact that is not a list"));
            };
            let new_list = patch::apply(old_list, &p.hunks)
                .map_err(|e| wrong(p, &format!("the patch does not fit ({e})")))?;
            entry.removed.push((*old).clone());
            entry.added.push(Fact {
                v: p.v,
                subject: p.subject.clone(),
                key: p.key.clone(),
                value: Value::Array(new_list),
                source: p.source.clone(),
                at: p.at.clone(),
            });
        }
        sort_facts(&mut entry.added);
        sort_facts(&mut entry.removed);
        Ok(())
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

    /// The newest state, counted in entries, that held a fact of this subject under a key that
    /// starts so.
    pub fn last_held(&self, subject: &str, key: &str) -> Option<usize> {
        let held = |f: &Fact| f.subject == subject && f.key.starts_with(key);
        if self.facts().iter().any(held) {
            return Some(self.entries.len());
        }
        let gone = self
            .entries
            .iter()
            .rev()
            .find(|e| e.removed.iter().any(held) && !e.added.iter().any(held))?;
        usize::try_from(gone.seq).ok().map(|seq| seq - 1)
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
        let line = self.entries.len() + 1;
        let mut change = change;
        sort_facts(&mut change.added);
        sort_facts(&mut change.removed);
        let patches = self.patches_for(&change);
        let entry = Entry::with_patches(seq, at, self.last_hash(), change, patches);
        let step = self.check(line, &entry)?;
        let head = entry.to_line();
        let mut back = Entry::from_line(line, &head)?;
        self.resolve(line, &mut back)?;
        if back != entry {
            return Err(LogError::Inconsistent {
                line,
                reason: "the entry does not read back as it was built; nothing was written".into(),
            });
        }
        if let Some(dir) = self.path.parent().filter(|d| !d.as_os_str().is_empty()) {
            fs::create_dir_all(dir).map_err(|e| io_error(dir, &e))?;
        }
        let _lock = Lock::take(&self.lock_path())?;
        if !self.is_current().map_err(|e| io_error(&self.path, &e))? {
            return Err(LogError::Changed {
                path: self.path.clone(),
            });
        }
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
mod tests;
