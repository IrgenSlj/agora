//! The `diff` and `log` commands.

use crate::write_out;
use agora_log::Log;
use agora_model::agora_json::{self, Object, ToJson, Value};
use agora_model::{Fact, now_rfc3339};
use agora_term::{LogRow, Style};
use std::path::PathBuf;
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

/// The log of scans, or with `public` the log of the catalogue: a separate file, so the public
/// history never holds a private fact.
fn log_path(public: bool) -> Result<PathBuf, String> {
    let name = if public {
        "public-log.jsonl"
    } else {
        "log.jsonl"
    };
    Ok(state_dir()?.join(name))
}

fn facts_json(facts: &[Fact]) -> Value {
    Value::Array(facts.iter().map(ToJson::to_json).collect())
}

/// Scans were made by the caller; this compares them with the log, appends and prints.
pub fn diff(
    facts: &[Fact],
    repos: usize,
    json: bool,
    public: bool,
    style: &Style,
) -> Result<ExitCode, String> {
    let path = log_path(public)?;
    let mut log = Log::open(&path).map_err(|e| e.to_string())?;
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
pub fn log(json: bool, verify: bool, public: bool, style: &Style) -> Result<ExitCode, String> {
    let path = log_path(public)?;
    let opened = Log::open(&path);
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
    if json && log.entries().is_empty() {
        write_out("no log yet: run agora diff\n")?;
        return Ok(ExitCode::SUCCESS);
    }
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
