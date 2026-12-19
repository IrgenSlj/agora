//! Where each repository's brief last stopped: one small file beside the log.
//!
//! A position is an entry's number and hash, so a position from another history is found,
//! never trusted. The file has its own lock and is replaced whole, never edited in place.

use crate::{Lock, Log, LogError, io_error, lock_path};
use agora_model::agora_json::{self, Object, Value};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// A reviewed point in the log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Position {
    /// The entry's number, counting from 1.
    pub seq: usize,
    /// The entry's hash.
    pub hash: String,
}

impl Log {
    fn positions_path(&self) -> PathBuf {
        self.path.with_file_name("positions.json")
    }

    fn holds(&self, position: &Position) -> bool {
        position.seq > 0
            && self
                .entries
                .get(position.seq - 1)
                .is_some_and(|e| e.hash == position.hash)
    }

    /// The saved position for a repository, checked against this log.
    pub fn position(&self, repo: &str) -> Result<Option<Position>, LogError> {
        let path = self.positions_path();
        let Some(position) = read(&path)?.remove(repo) else {
            return Ok(None);
        };
        if self.holds(&position) {
            Ok(Some(position))
        } else {
            Err(LogError::Position {
                path,
                reason: format!("entry {} is not in this history", position.seq),
            })
        }
    }

    /// Save entry `seq` as the repository's position. A position never moves back: a later
    /// one already saved for this history stays.
    pub fn save_position(&self, repo: &str, seq: usize) -> Result<(), LogError> {
        let path = self.positions_path();
        let position = Position {
            seq,
            hash: self
                .entries
                .get(seq.wrapping_sub(1))
                .map(|e| e.hash.clone())
                .ok_or_else(|| LogError::Position {
                    path: path.clone(),
                    reason: format!("entry {seq} is not in the log"),
                })?,
        };
        let _lock = Lock::take(&lock_path(&path))?;
        let mut all = read(&path)?;
        if all
            .get(repo)
            .is_some_and(|old| self.holds(old) && old.seq >= seq)
        {
            return Ok(());
        }
        all.insert(repo.to_owned(), position);
        write(&path, &all)
    }
}

fn read(path: &Path) -> Result<BTreeMap<String, Position>, LogError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(e) => return Err(io_error(path, &e)),
    };
    let bad = |reason: &str| LogError::Position {
        path: path.to_path_buf(),
        reason: reason.to_owned(),
    };
    let value = agora_json::parse(&text).map_err(|e| bad(&e.to_string()))?;
    if value.get("v").and_then(Value::as_u64) != Some(1) {
        return Err(bad("unknown version"));
    }
    let mut out = BTreeMap::new();
    for (repo, at) in value
        .get("positions")
        .and_then(Value::as_object)
        .ok_or_else(|| bad("no positions"))?
    {
        let seq = at.get("seq").and_then(Value::as_u64);
        let hash = at.get("hash").and_then(Value::as_str);
        let (Some(seq), Some(hash)) = (seq, hash) else {
            return Err(bad("a position needs seq and hash"));
        };
        let seq = usize::try_from(seq).map_err(|_| bad("seq out of range"))?;
        out.insert(
            repo.clone(),
            Position {
                seq,
                hash: hash.to_owned(),
            },
        );
    }
    Ok(out)
}

fn write(path: &Path, all: &BTreeMap<String, Position>) -> Result<(), LogError> {
    let mut positions = Object::new();
    for (repo, p) in all {
        let seq = u32::try_from(p.seq).map_err(|_| LogError::Position {
            path: path.to_path_buf(),
            reason: "seq out of range".into(),
        })?;
        let mut at = Object::new();
        at.insert("hash", p.hash.as_str());
        at.insert("seq", seq);
        positions.insert(repo.as_str(), Value::Object(at));
    }
    let mut root = Object::new();
    root.insert("positions", Value::Object(positions));
    root.insert("v", 1u8);
    let text = agora_json::to_canonical(&Value::Object(root)) + "\n";
    let scratch = path.with_extension(format!("tmp-{}", std::process::id()));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let result = (|| {
        let mut file = options.open(&scratch).map_err(|e| io_error(&scratch, &e))?;
        file.write_all(text.as_bytes())
            .and_then(|()| file.sync_all())
            .map_err(|e| io_error(&scratch, &e))?;
        fs::rename(&scratch, path).map_err(|e| io_error(path, &e))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&scratch);
    }
    result
}

#[cfg(test)]
mod tests {
    use crate::tests::Temp;
    use crate::{Change, Log, LogError};
    use agora_model::{Fact, json};

    // Each history gets its own facts, so no two share an entry hash.
    fn log_with(dir: &Temp, name: &str, entries: usize) -> Log {
        let path = dir.0.join(name).join("log.jsonl");
        let mut log = Log::open(&path).unwrap();
        for n in 0..entries {
            let fact = Fact::new("repo:a", name, json!(n), "test", "t");
            let change = Change {
                added: vec![fact],
                removed: vec![],
            };
            log.append(change, "t").unwrap();
        }
        log
    }

    #[test]
    fn positions_round_trip_and_never_move_back() {
        let dir = Temp::new();
        let log = log_with(&dir, "one", 3);
        assert_eq!(log.position("a").unwrap(), None);
        log.save_position("a", 2).unwrap();
        log.save_position("b", 3).unwrap();
        log.save_position("a", 1).unwrap();
        assert_eq!(log.position("a").unwrap().unwrap().seq, 2);
        assert_eq!(log.position("b").unwrap().unwrap().seq, 3);
        assert!(log.save_position("a", 4).is_err());
        assert!(log.save_position("a", 0).is_err());
    }

    #[test]
    fn a_position_from_another_history_is_refused_then_replaced() {
        let dir = Temp::new();
        let log = log_with(&dir, "one", 2);
        log.save_position("a", 2).unwrap();
        let other = log_with(&dir, "two", 3);
        std::fs::copy(
            dir.0.join("one/positions.json"),
            dir.0.join("two/positions.json"),
        )
        .unwrap();
        assert!(matches!(
            other.position("a"),
            Err(LogError::Position { .. })
        ));
        other.save_position("a", 1).unwrap();
        assert_eq!(other.position("a").unwrap().unwrap().seq, 1);
    }
}
