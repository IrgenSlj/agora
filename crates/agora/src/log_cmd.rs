//! The `diff` and `log` commands.

use crate::write_out;
use agora_log::Log;
use agora_model::agora_json::{self, Object, ToJson, Value};
use agora_model::{Fact, now_rfc3339};
use agora_term::{LogRow, Style};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// The folder for Agora's own state: `$AGORA_STATE`, else `$XDG_STATE_HOME/agora`,
/// else `~/.local/state/agora`.
pub(crate) fn state_dir() -> Result<PathBuf, String> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty());
    if let Some(dir) = var("AGORA_STATE") {
        return Ok(PathBuf::from(dir));
    }
    if let Some(dir) = var("XDG_STATE_HOME") {
        return Ok(PathBuf::from(dir).join("agora"));
    }
    let home = var("HOME")
        .or_else(|| var("USERPROFILE"))
        .ok_or("no state folder: set AGORA_STATE")?;
    Ok(PathBuf::from(home).join(".local/state/agora"))
}

/// An explicitly named collection or an unconfigured project's local history.
pub(crate) struct History {
    pub collection: Option<String>,
    pub project: Option<PathBuf>,
}

impl History {
    /// Public and private logs always have different names, including in scoped folders.
    pub fn path(&self, public: bool) -> Result<PathBuf, String> {
        state_dir().map(|root| self.path_under(root, public))
    }

    fn path_under(&self, root: PathBuf, public: bool) -> PathBuf {
        let scope = if let Some(name) = &self.collection {
            Some(format!("named-{name}"))
        } else if !public {
            self.project
                .as_ref()
                .map(|path| format!("project-{}", agora_log::local_path_id(path)))
        } else {
            None
        };
        let dir = match scope {
            Some(scope) => root.join("collections").join(scope),
            None => root,
        };
        dir.join(if public {
            "public-log.jsonl"
        } else {
            "log.jsonl"
        })
    }

    /// Start a scoped private history from a verified copy of the old private log.
    pub fn adopt(&self) -> Result<ExitCode, String> {
        if self.collection.is_none() && self.project.is_none() {
            return Err("select a named collection or an unconfigured checkout first".into());
        }
        let source = state_dir()?.join("log.jsonl");
        let target = self.path(false)?;
        Log::adopt(&source, &target).map_err(|error| error.to_string())?;
        write_out("Copied the verified legacy history into this collection.\n")?;
        Ok(ExitCode::SUCCESS)
    }
}

fn facts_json(facts: &[Fact]) -> Value {
    Value::Array(facts.iter().map(ToJson::to_json).collect())
}

/// The facts as a private log keeps them: each public item without its line, in the order of its
/// text. Nearly every edit moves the items below it, and that is not a change of what is public.
pub fn without_lines(mut facts: Vec<Fact>) -> Vec<Fact> {
    for fact in facts.iter_mut().filter(|fact| fact.key == "rust.items") {
        let Value::Array(items) = &mut fact.value else {
            continue;
        };
        for item in items.iter_mut() {
            if let Value::Object(item) = item {
                item.remove("line");
            }
        }
        items.sort_by_cached_key(|item| {
            let path = item.get("path").and_then(Value::as_str).unwrap_or("");
            (path.to_owned(), agora_json::to_canonical(item))
        });
    }
    facts
}

/// Scans were made by the caller; this compares them with the log, appends and prints.
pub fn diff(
    path: &Path,
    facts: &[Fact],
    repos: usize,
    json: bool,
    style: &Style,
) -> Result<ExitCode, String> {
    let mut log = Log::open(path).map_err(|e| e.to_string())?;
    let first = log.entries().is_empty();
    let change = log.changes(facts);
    let entry = log
        .append(change.clone(), &now_rfc3339())
        .map_err(|e| e.to_string())?;
    let out = if json {
        let o = Object::new()
            .with("v", 1u8)
            .with("seq", entry.as_ref().map(|e| e.seq))
            .with("added", facts_json(&change.added))
            .with("removed", facts_json(&change.removed));
        let mut s = agora_json::to_string_pretty(&Value::Object(o));
        s.push('\n');
        s
    } else if first && entry.is_some() {
        agora_term::render_first_entry(
            change.added.len(),
            repos,
            entry.as_ref().map_or(0, |e| e.seq),
            style,
        )
    } else {
        let seq = entry.as_ref().map(|e| e.seq);
        agora_term::render_change(&change.added, &change.removed, seq, style)
    };
    write_out(&out)?;
    Ok(ExitCode::SUCCESS)
}

/// Lists the entries, or checks the chain with `verify`.
pub fn log(path: &Path, json: bool, verify: bool, style: &Style) -> Result<ExitCode, String> {
    let opened = Log::open(path);
    if verify {
        return Ok(match opened {
            Ok(log) => {
                if json {
                    let o = Object::new()
                        .with("v", 1u8)
                        .with("ok", true)
                        .with("entries", log.entries().len());
                    write_out(&format!(
                        "{}\n",
                        agora_json::to_string_pretty(&Value::Object(o))
                    ))?;
                } else {
                    let n = log.entries().len();
                    let noun = if n == 1 { "entry" } else { "entries" };
                    write_out(&format!("chain ok: {n} {noun}\n"))?;
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                if json {
                    let o = Object::new()
                        .with("v", 1u8)
                        .with("ok", false)
                        .with("error", e.to_string());
                    write_out(&format!(
                        "{}\n",
                        agora_json::to_string_pretty(&Value::Object(o))
                    ))?;
                } else {
                    eprintln!("agora: {e}");
                }
                ExitCode::from(1)
            }
        });
    }
    let log = opened.map_err(|e| e.to_string())?;
    if json {
        let entries: Vec<Value> = log
            .entries()
            .iter()
            .map(|e| {
                Value::Object(
                    Object::new()
                        .with("seq", e.seq)
                        .with("at", &e.at)
                        .with("added", e.added.len())
                        .with("removed", e.removed.len())
                        .with("hash", &e.hash),
                )
            })
            .collect();
        let o = Object::new().with("v", 1u8).with("entries", entries);
        write_out(&format!(
            "{}\n",
            agora_json::to_string_pretty(&Value::Object(o))
        ))?;
    } else {
        let rows: Vec<LogRow> = log
            .entries()
            .iter()
            .map(|e| LogRow {
                seq: e.seq,
                at: e.at.clone(),
                added: e.added.len(),
                removed: e.removed.len(),
                hash: e.hash.clone(),
            })
            .collect();
        write_out(&agora_term::render_log(&rows, style))?;
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unconfigured_projects_get_distinct_private_logs() {
        let root = PathBuf::from("state");
        let project = |name| History {
            collection: None,
            project: Some(PathBuf::from(name)),
        };
        let one = project("first").path_under(root.clone(), false);
        let two = project("second").path_under(root.clone(), false);
        assert_ne!(one, two);
        assert_eq!(one, project("first").path_under(root.clone(), false));
        assert_eq!(
            project("first").path_under(root.clone(), true),
            root.join("public-log.jsonl")
        );
    }
}
