//! The `agora sessions` text and JSON, and what a person reads before they allow it.

use agora_model::agora_json::{self, Object, Value};
use agora_source::sessions::{Scan, Session};
use agora_work::sessions::{tool_shares, totals};
use std::path::Path;

/// What Agora parses and retains, shown before asking.
pub fn sessions_notice(folder: &Path, found: Option<(usize, u64)>) -> String {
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
    let (total, shares) = tool_shares(s);
    if total > 0 {
        out.push_str(&format!("  tool text  {total} bytes"));
        for (kind, share) in shares {
            out.push_str(&format!("  {kind} {share:.0}%"));
        }
        out.push('\n');
    }
    out
}

/// One summary per session, then what was dropped or not read.
pub fn render_sessions(scan: &Scan) -> String {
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
pub fn render_sessions_json(scan: &Scan, waits: bool) -> String {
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
    fn notice_explains_local_processing() {
        let n = sessions_notice(Path::new("/r"), Some((2, 3 << 20)));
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
