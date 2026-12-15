//! The `diff` and `log` commands.

use crate::write_out;
use agora_log::{Change, Entry, Log};
use agora_model::agora_json::{self, Object, ToJson, Value};
use agora_model::{Fact, now_rfc3339};
use std::path::PathBuf;
use std::process::ExitCode;

/// The folder for Agora's own state: `$AGORA_STATE`, else `$XDG_STATE_HOME/agora`,
/// else `~/.local/state/agora`.
fn state_dir() -> Result<PathBuf, String> {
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

fn log_path() -> Result<PathBuf, String> {
    Ok(state_dir()?.join("log.jsonl"))
}

fn facts_json(facts: &[Fact]) -> Value {
    Value::Array(facts.iter().map(ToJson::to_json).collect())
}

/// Scans were made by the caller; this compares them with the log, appends and prints.
pub fn diff(facts: &[Fact], repos: usize, json: bool) -> Result<ExitCode, String> {
    let path = log_path()?;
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
        format!(
            "first entry: {} facts from {} repos\n",
            change.added.len(),
            repos
        )
    } else {
        render_change(&change, entry.as_ref())
    };
    write_out(&out)?;
    Ok(ExitCode::SUCCESS)
}

fn render_change(change: &Change, entry: Option<&Entry>) -> String {
    let Some(entry) = entry else {
        return "no change\n".to_string();
    };
    let mut lines: Vec<(&str, &str, u8, String)> = Vec::new();
    for f in &change.removed {
        lines.push((&f.subject, &f.key, 0, agora_json::to_string(&f.value)));
    }
    for f in &change.added {
        lines.push((&f.subject, &f.key, 1, agora_json::to_string(&f.value)));
    }
    lines.sort_by(|a, b| (a.0, a.1, a.2, &a.3).cmp(&(b.0, b.1, b.2, &b.3)));
    let mut out = String::new();
    let mut subject = "";
    for (s, key, sign, value) in &lines {
        if *s != subject {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(s);
            out.push('\n');
            subject = s;
        }
        let mark = if *sign == 0 { '-' } else { '+' };
        out.push_str(&format!("  {mark} {key} {value}\n"));
    }
    out.push_str(&format!(
        "\n{} added, {} removed, entry {}\n",
        change.added.len(),
        change.removed.len(),
        entry.seq
    ));
    out
}

/// Lists the entries, or checks the chain with `verify`.
pub fn log(json: bool, verify: bool) -> Result<ExitCode, String> {
    let path = log_path()?;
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
                    write_out(&format!("chain ok: {} entries\n", log.entries().len()))?;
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
    if log.entries().is_empty() {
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
        for e in log.entries() {
            write_out(&format!(
                "{:>4}  {}  +{} -{}  {}\n",
                e.seq,
                e.at,
                e.added.len(),
                e.removed.len(),
                &e.hash[..12]
            ))?;
        }
    }
    Ok(ExitCode::SUCCESS)
}
