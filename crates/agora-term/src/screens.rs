//! The diff, log and check screens, drawn from plain data.

use super::{Style, Tone, cut_left, cut_right, footer, heading, len, pad, plural, wrap_words};
use agora_model::agora_json::{self, Object, ToJson, Value};
use agora_model::{Fact, Finding, Level};

/// One entry of the log, as the log screen lists it.
#[derive(Clone, Debug)]
pub struct LogRow {
    /// Position in the log, from 1.
    pub seq: u64,
    /// When the entry was written.
    pub at: String,
    /// How many facts appeared.
    pub added: usize,
    /// How many facts went away.
    pub removed: usize,
    /// The hash of the entry, in hexadecimal.
    pub hash: String,
}

/// The repository a finding is about, read from its subject.
pub fn finding_repo(finding: &Finding) -> &str {
    finding.subject.repository().unwrap_or_default()
}

/// The width left for text after an indent, never less than a few words.
fn room(style: &Style, indent: usize) -> usize {
    style.width.saturating_sub(indent).max(20)
}

/// The footer of the diff screens.
fn diff_footer(style: &Style, added: usize, removed: usize, seq: Option<u64>) -> String {
    footer(
        style,
        &[
            ("ADDED", added.to_string(), Tone::Normal),
            (
                "REMOVED",
                removed.to_string(),
                if removed > 0 {
                    Tone::Amber
                } else {
                    Tone::Normal
                },
            ),
            (
                "ENTRY",
                seq.map_or("-".to_string(), |s| s.to_string()),
                Tone::Normal,
            ),
        ],
    )
}

/// One line of the diff screen: subject, key, then `0` removed, `1` added or `2`
/// moved, and the text after the key.
type ChangeLine<'a> = (&'a str, &'a str, u8, String);

/// A list member as text, without the line number it was found at: code that only
/// moved down its file has not changed.
fn member(value: &Value) -> String {
    match value.as_object() {
        Some(object) if object.get("line").is_some() => {
            let mut object = object.clone();
            object.remove("line");
            agora_json::to_string(&Value::Object(object))
        }
        _ => agora_json::to_string(value),
    }
}

/// What changed between two lists under one key: only the members that went or
/// came, or one line when they all just moved.
fn list_lines<'a>(old: &'a Fact, before: &[Value], after: &[Value]) -> Vec<ChangeLine<'a>> {
    let mut gone: Vec<String> = before.iter().map(member).collect();
    let mut came = Vec::new();
    for text in after.iter().map(member) {
        match gone.iter().position(|g| *g == text) {
            Some(at) => {
                gone.remove(at);
            }
            None => came.push(text),
        }
    }
    let line = |sign| move |text| (old.subject.as_str(), old.key.as_str(), sign, text);
    if gone.is_empty() && came.is_empty() {
        return vec![line(2)("the same members, moved".to_string())];
    }
    let gone = gone.into_iter().map(line(0));
    gone.chain(came.into_iter().map(line(1))).collect()
}

/// The lines of the diff screen, in order. A list that replaced a list shows its
/// changed members; every other fact shows whole.
fn change_lines<'a>(added: &'a [Fact], removed: &'a [Fact]) -> Vec<ChangeLine<'a>> {
    fn only<'a>(facts: &'a [Fact], like: &Fact) -> Option<&'a Fact> {
        let mut same = facts
            .iter()
            .filter(|f| f.subject == like.subject && f.key == like.key);
        same.next().filter(|_| same.next().is_none())
    }
    let lists = |fact: &Fact| {
        let (old, new) = (only(removed, fact)?, only(added, fact)?);
        Some((old, old.value.as_array()?, new.value.as_array()?))
    };
    let mut lines: Vec<ChangeLine> = Vec::new();
    for f in removed {
        match lists(f) {
            Some((old, before, after)) => lines.extend(list_lines(old, before, after)),
            None => lines.push((&f.subject, &f.key, 0, agora_json::to_string(&f.value))),
        }
    }
    for f in added.iter().filter(|f| lists(f).is_none()) {
        lines.push((&f.subject, &f.key, 1, agora_json::to_string(&f.value)));
    }
    lines.sort_by(|a, b| (a.0, a.1, a.2, &a.3).cmp(&(b.0, b.1, b.2, &b.3)));
    lines
}

/// The diff screen: what changed since the last entry, by subject. An added fact
/// is in the normal colour and a removed fact is dim. A changed list shows only
/// the members that went or came. The footer counts facts, not lines. `seq` is
/// the entry that was written, or `None` when nothing changed.
pub fn render_change(added: &[Fact], removed: &[Fact], seq: Option<u64>, style: &Style) -> String {
    let note = seq.map_or(String::new(), |s| format!("entry {s}"));
    let mut out = heading(style, "DIFF", Tone::Bright, &note);
    let lines = change_lines(added, removed);
    if seq.is_none() {
        out.push_str(&style.paint(Tone::Muted, "no change"));
        out.push('\n');
    }
    let mut subject = "";
    for (s, key, sign, value) in &lines {
        if *s != subject {
            out.push('\n');
            out.push_str(&style.paint(Tone::Bright, s));
            out.push('\n');
            subject = s;
        }
        let (mark, tone) = match sign {
            0 => ('-', Tone::Dim),
            1 => ('+', Tone::Normal),
            _ => ('~', Tone::Dim),
        };
        let text = format!("{key} {value}");
        for (i, piece) in wrap_words(&text, room(style, 4)).iter().enumerate() {
            let lead = if i == 0 {
                format!("  {mark} ")
            } else {
                "    ".to_string()
            };
            out.push_str(&style.paint(tone, &format!("{lead}{piece}")));
            out.push('\n');
        }
    }
    out.push('\n');
    out.push_str(&diff_footer(style, added.len(), removed.len(), seq));
    out
}

/// The diff screen for the first entry of a log: how many facts from how many
/// repositories.
pub fn render_first_entry(facts: usize, repos: usize, seq: u64, style: &Style) -> String {
    let mut out = heading(style, "DIFF", Tone::Bright, "first entry");
    let text = format!(
        "{} from {}",
        plural(facts, "fact", "facts"),
        plural(repos, "repo", "repos")
    );
    out.push_str(&style.paint(Tone::Normal, &text));
    out.push_str("\n\n");
    out.push_str(&diff_footer(style, facts, 0, Some(seq)));
    out
}

/// The log screen: one row per entry, with the first 12 characters of the hash.
pub fn render_log(rows: &[LogRow], style: &Style) -> String {
    let mut out = heading(style, "LOG", Tone::Bright, "");
    if rows.is_empty() {
        out.push_str(&style.paint(Tone::Muted, "no log yet: run agora diff"));
        out.push_str("\n\n");
        out.push_str(&footer(
            style,
            &[("ENTRIES", "0".to_string(), Tone::Normal)],
        ));
        return out;
    }
    let head = ["SEQ", "TIME", "ADDED", "REMOVED", "HASH"];
    let body: Vec<[String; 5]> = rows
        .iter()
        .map(|r| {
            [
                r.seq.to_string(),
                r.at.clone(),
                r.added.to_string(),
                r.removed.to_string(),
                r.hash.chars().take(12).collect(),
            ]
        })
        .collect();
    let mut widths: Vec<usize> = head.iter().map(|h| len(h)).collect();
    for row in &body {
        for (w, c) in widths.iter_mut().zip(row) {
            *w = (*w).max(len(c));
        }
    }
    let header: Vec<String> = head
        .iter()
        .zip(&widths)
        .map(|(h, w)| style.paint(Tone::Muted, &pad(h, *w)))
        .collect();
    out.push_str(header.join("  ").trim_end());
    out.push('\n');
    out.push_str(&style.rule(widths.iter().sum::<usize>() + 2 * (widths.len() - 1)));
    out.push('\n');
    let tones = [
        Tone::Bright,
        Tone::Normal,
        Tone::Normal,
        Tone::Normal,
        Tone::Muted,
    ];
    for row in &body {
        let cells: Vec<String> = row
            .iter()
            .zip(&widths)
            .zip(tones)
            .map(|((c, w), t)| {
                format!(
                    "{}{}",
                    style.paint(t, c),
                    " ".repeat(w.saturating_sub(len(c)))
                )
            })
            .collect();
        out.push_str(cells.join("  ").trim_end());
        out.push('\n');
    }
    out.push('\n');
    let added: usize = rows.iter().map(|r| r.added).sum();
    let removed: usize = rows.iter().map(|r| r.removed).sum();
    out.push_str(&footer(
        style,
        &[
            ("ENTRIES", rows.len().to_string(), Tone::Normal),
            ("ADDED", added.to_string(), Tone::Normal),
            ("REMOVED", removed.to_string(), Tone::Normal),
        ],
    ));
    out
}

/// The findings as JSON with a final newline; `levels` counts those that fail and those that warn.
pub fn render_check_json(found: &[&Finding], policy: &str, levels: [usize; 2]) -> String {
    let findings: Vec<Value> = found.iter().map(|f| f.to_json()).collect();
    let [fail, warn] = levels;
    let v = Object::new()
        .with("v", 1u8)
        .with("findings", findings)
        .with("policy", policy)
        .with("fail", fail)
        .with("warn", warn);
    agora_json::to_string_pretty(&Value::Object(v)) + "\n"
}

/// The check screen: findings by repository, then crate, then level, check and
/// message; findings on formats follow under `formats`. A fail is in the alert colour and a warn in amber. `repos` lists the
/// repositories to show, in order.
pub fn render_check(found: &[&Finding], repos: &[&str], style: &Style) -> String {
    let fail = found.iter().filter(|f| f.level == Level::Fail).count();
    let warn = found.len() - fail;
    let note = plural(repos.len(), "repo", "repos");
    let mut out = heading(style, "CHECK", Tone::Bright, &note);
    let check_w = found.iter().map(|f| len(&f.check)).max().unwrap_or(0);
    // Formats belong to no one repository: their findings come last, under their own heading.
    let groups = repos.iter().map(|r| (*r, false)).chain([("formats", true)]);
    for (label, formats) in groups {
        let mine: Vec<&&Finding> = found
            .iter()
            .filter(|f| match formats {
                true => f.subject.is_format(),
                false => finding_repo(f) == label,
            })
            .collect();
        if mine.is_empty() {
            continue;
        }
        out.push('\n');
        out.push_str(&style.paint(Tone::Bright, label));
        out.push('\n');
        let mut last: Option<&str> = None;
        for f in mine {
            let subject = f.subject.0.as_str();
            let own = subject.starts_with("repo:");
            if !own && last != Some(subject) {
                let name = match subject.strip_prefix("format:") {
                    Some(id) => id,
                    None => subject.rsplit_once('/').map_or(subject, |(_, n)| n),
                };
                out.push_str(&format!("  {}\n", style.paint(Tone::Normal, name)));
            }
            last = Some(subject);
            let indent = if own { 2 } else { 4 };
            let prefix = indent + 4 + 2 + check_w + 2;
            let tone = match f.level {
                Level::Fail => Tone::Alert,
                Level::Warn => Tone::Amber,
            };
            for (i, piece) in wrap_words(&f.message, room(style, prefix))
                .iter()
                .enumerate()
            {
                if i == 0 {
                    out.push_str(&format!(
                        "{}{}  {}  {}\n",
                        " ".repeat(indent),
                        style.paint(tone, &f.level.to_string()),
                        style.paint(Tone::Muted, &pad(&f.check, check_w)),
                        style.paint(Tone::Normal, piece),
                    ));
                } else {
                    out.push_str(&format!(
                        "{}{}\n",
                        " ".repeat(prefix),
                        style.paint(Tone::Normal, piece)
                    ));
                }
            }
        }
    }
    out.push('\n');
    let (summary, tone) = if found.is_empty() {
        ("all checks pass".to_string(), Tone::Bright)
    } else {
        (
            format!("{fail} fail  {warn} warn"),
            if fail > 0 { Tone::Alert } else { Tone::Amber },
        )
    };
    out.push_str(&footer(
        style,
        &[
            ("CHECK", summary, tone),
            ("REPOS", repos.len().to_string(), Tone::Normal),
        ],
    ));
    out
}

/// The place of one side of a pair, `path:first-last`, cut from the left with an
/// ellipsis when it is longer than `room`. The line range is always kept.
fn place_where(p: &agora_dupe::Place, room: usize, ascii: bool) -> String {
    cut_left(
        &format!("{}:{}-{}", p.path, p.first_line, p.last_line),
        room,
        ascii,
    )
}

/// Tokens from which a pair is worth a loud colour.
const BIG_TWIN: usize = 200;

/// The dupes screen: two lines per pair, the code that appears twice. A large
/// pair is amber. The footer counts the pairs that cross repositories.
pub fn render_dupes(twins: &[agora_dupe::Twin], style: &Style) -> String {
    let mut out = heading(style, "DUPES", Tone::Bright, "");
    let across = twins.iter().filter(|t| t.a.repo != t.b.repo).count();
    let mut repos: Vec<&str> = twins
        .iter()
        .flat_map(|t| [t.a.repo.as_str(), t.b.repo.as_str()])
        .collect();
    repos.sort_unstable();
    repos.dedup();
    if !twins.is_empty() {
        let name = |p: &agora_dupe::Place| format!("{}/{}", p.repo, p.krate);
        let tok_w = twins
            .iter()
            .map(|t| len(&t.tokens.to_string()))
            .max()
            .unwrap_or(0)
            .max(len("TOKENS"));
        // A name takes at most half the line; the place gets the rest, at least 12.
        let name_w = twins
            .iter()
            .flat_map(|t| [len(&name(&t.a)), len(&name(&t.b))])
            .max()
            .unwrap_or(0)
            .min(style.width.saturating_sub(tok_w + 4) / 2)
            .max(12);
        let room = style.width.saturating_sub(tok_w + 2 + name_w + 2).max(12);
        out.push_str(&style.paint(Tone::Muted, &format!("{}  WHERE", pad("TOKENS", tok_w))));
        out.push('\n');
        let arrow = if style.ascii { "<->" } else { "\u{2194}" };
        let side = |lead: String, p: &agora_dupe::Place| {
            let who = cut_right(&name(p), name_w, style.ascii);
            format!(
                "{lead}  {}{}  {}\n",
                style.paint(Tone::Bright, &who),
                " ".repeat(name_w - len(&who)),
                style.paint(Tone::Muted, &place_where(p, room, style.ascii)),
            )
        };
        for t in twins {
            let count = t.tokens.to_string();
            let tone = if t.tokens >= BIG_TWIN {
                Tone::Amber
            } else {
                Tone::Normal
            };
            let first = format!(
                "{}{}",
                " ".repeat(tok_w - len(&count)),
                style.paint(tone, &count)
            );
            let second = format!(
                "{}{}",
                " ".repeat(tok_w - len(arrow)),
                style.paint(Tone::Dim, arrow)
            );
            out.push_str(&side(first, &t.a));
            out.push_str(&side(second, &t.b));
        }
    } else {
        out.push_str(&style.paint(Tone::Muted, "no code appears twice"));
        out.push('\n');
    }
    out.push('\n');
    let (summary, tone) = if twins.is_empty() {
        ("no duplicates".to_string(), Tone::Bright)
    } else {
        (plural(twins.len(), "pair", "pairs"), Tone::Normal)
    };
    out.push_str(&footer(
        style,
        &[
            ("DUPES", summary, tone),
            ("ACROSS REPOS", across.to_string(), Tone::Normal),
            ("REPOS", repos.len().to_string(), Tone::Normal),
        ],
    ));
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::tests::{golden, style};
    use agora_model::{NodeId, Value, json};
    use std::slice;

    fn fact(subject: &str, key: &str, value: Value) -> Fact {
        Fact::new(subject, key, value, "t", "t")
    }

    pub(crate) fn added() -> Vec<Fact> {
        vec![
            fact("crate:alpha/core", "cargo.layer", json!(2)),
            fact("repo:alpha", "git.branch", json!("main")),
            fact(
                "crate:alpha/core",
                "cargo.description",
                json!(
                    "A long description that has to wrap when the screen is narrow, and it is cut nowhere."
                ),
            ),
        ]
    }

    pub(crate) fn removed() -> Vec<Fact> {
        vec![fact("crate:alpha/core", "cargo.layer", json!(1))]
    }

    fn narrow() -> Style {
        Style {
            width: 50,
            ..style()
        }
    }

    fn ascii() -> Style {
        Style {
            ascii: true,
            ..style()
        }
    }

    pub(crate) fn rows() -> Vec<LogRow> {
        vec![
            LogRow {
                seq: 1,
                at: "2026-01-02T03:04:05Z".into(),
                added: 120,
                removed: 0,
                hash: "0123456789abcdef0123456789abcdef".into(),
            },
            LogRow {
                seq: 2,
                at: "2026-01-03T10:00:00Z".into(),
                added: 3,
                removed: 2,
                hash: "fedcba9876543210fedcba9876543210".into(),
            },
        ]
    }

    fn finding(check: &str, level: Level, subject: &str, message: &str) -> Finding {
        Finding {
            check: check.into(),
            level,
            subject: NodeId(subject.into()),
            message: message.into(),
        }
    }

    fn findings() -> Vec<Finding> {
        vec![
            finding(
                "licence",
                Level::Fail,
                "crate:alpha/core",
                "alpha/core is licensed MIT. Change it to MIT OR Apache-2.0.",
            ),
            finding(
                "description",
                Level::Warn,
                "crate:alpha/tool",
                "alpha/tool has no description. Add one to Cargo.toml.",
            ),
            finding(
                "floor",
                Level::Fail,
                "repo:alpha",
                "alpha has no SECURITY.md. Add it.",
            ),
            finding(
                "plate",
                Level::Warn,
                "crate:beta/lib",
                "beta/lib needs a plate.",
            ),
            finding(
                "format",
                Level::Warn,
                "format:wire@1",
                "wire@1 has no reader. Name a crate that reads it.",
            ),
        ]
    }

    pub(crate) fn check_with(style: &Style) -> String {
        let all = findings();
        let found: Vec<&Finding> = all.iter().collect();
        render_check(&found, &["alpha", "beta", "quiet"], style)
    }

    #[test]
    fn repo_comes_from_the_subject() {
        let f = |s: &str| finding("c", Level::Warn, s, "m");
        assert_eq!(finding_repo(&f("repo:a")), "a");
        assert_eq!(finding_repo(&f("crate:a/x")), "a");
    }

    #[test]
    fn change_goldens() {
        let (a, r) = (added(), removed());
        golden("change.txt", &render_change(&a, &r, Some(3), &style()));
        let out = render_change(&a, &r, Some(3), &ascii());
        assert!(out.is_ascii());
        golden("change_ascii.txt", &out);
        golden(
            "change_narrow.txt",
            &render_change(&a, &r, Some(3), &narrow()),
        );
    }

    #[test]
    fn a_changed_list_shows_only_the_members_that_changed() {
        let items = |text: &str| {
            let list = agora_json::parse(text).expect("test JSON");
            Fact::new("crate:alpha/core", "rust.items", list, "rust", "t")
        };
        let old = items(r#"[{"name":"a","line":1},{"name":"b","line":5},{"name":"a","line":9}]"#);
        let new = items(r#"[{"name":"a","line":3},{"name":"b","line":8},{"name":"c","line":9}]"#);
        let wide = style();
        let out = render_change(slice::from_ref(&new), slice::from_ref(&old), Some(2), &wide);
        assert!(out.contains("- rust.items {\"name\":\"a\"}\n"), "{out}");
        assert!(out.contains("+ rust.items {\"name\":\"c\"}\n"), "{out}");
        assert!(!out.contains("\"b\""), "{out}");

        let moved =
            items(r#"[{"name":"a","line":2},{"name":"b","line":6},{"name":"a","line":10}]"#);
        let out = render_change(&[moved], slice::from_ref(&old), Some(2), &wide);
        assert!(
            out.contains("~ rust.items the same members, moved\n"),
            "{out}"
        );

        // A fact with several values under one key is not one list that changed.
        let out = render_change(&[new.clone(), old.clone()], &[old], Some(2), &wide);
        assert!(out.contains("\"line\":8"), "{out}");
    }

    #[test]
    fn no_change_and_first_entry_goldens() {
        golden("change_none.txt", &render_change(&[], &[], None, &style()));
        golden("change_first.txt", &render_first_entry(1, 2, 1, &style()));
    }

    #[test]
    fn log_goldens() {
        golden("log.txt", &render_log(&rows(), &style()));
        let out = render_log(&rows(), &ascii());
        assert!(out.is_ascii());
        golden("log_ascii.txt", &out);
        golden("log_narrow.txt", &render_log(&rows(), &narrow()));
        golden("log_empty.txt", &render_log(&[], &style()));
    }

    #[test]
    fn check_goldens() {
        golden("check.txt", &check_with(&style()));
        let out = check_with(&ascii());
        assert!(out.is_ascii());
        golden("check_ascii.txt", &out);
        golden("check_narrow.txt", &check_with(&narrow()));
        golden("check_pass.txt", &render_check(&[], &["alpha"], &style()));
    }

    fn place(repo: &str, krate: &str, path: &str, a: u32, b: u32) -> agora_dupe::Place {
        agora_dupe::Place {
            repo: repo.into(),
            krate: krate.into(),
            path: path.into(),
            first_line: a,
            last_line: b,
        }
    }

    pub(crate) fn twins() -> Vec<agora_dupe::Twin> {
        vec![
            agora_dupe::Twin {
                a: place("alpha", "core", "src/parse.rs", 53, 82),
                b: place(
                    "beta",
                    "lib",
                    "src/deeply/nested/folders/of/modules/read.rs",
                    98,
                    127,
                ),
                tokens: 351,
            },
            agora_dupe::Twin {
                a: place("alpha", "core", "src/a.rs", 5, 20),
                b: place("alpha", "tool", "src/b.rs", 7, 22),
                tokens: 64,
            },
            agora_dupe::Twin {
                a: place(
                    "alpha",
                    "render-surface-with-a-long-name",
                    "src/paint.rs",
                    12,
                    40,
                ),
                b: place("beta-with-a-long-repository-name", "lib", "src/x.rs", 3, 31),
                tokens: 40,
            },
        ]
    }

    #[test]
    fn dupes_goldens() {
        golden("dupes.txt", &render_dupes(&twins(), &style()));
        let out = render_dupes(&twins(), &ascii());
        assert!(out.is_ascii());
        golden("dupes_ascii.txt", &out);
        let tight = Style {
            width: 50,
            ..style()
        };
        let out = render_dupes(&twins(), &tight);
        assert!(out.lines().all(|l| len(l) <= 50), "{out}");
        golden("dupes_narrow.txt", &out);
        golden("dupes_none.txt", &render_dupes(&[], &style()));
    }

    #[test]
    fn dupes_count_pairs_across_repos() {
        let out = render_dupes(&twins(), &style());
        assert!(
            out.contains("DUPES 3 pairs \u{2502} ACROSS REPOS 2 \u{2502} REPOS 3"),
            "{out}"
        );
    }

    #[test]
    fn check_counts_agree_with_their_number() {
        let one = [finding("c", Level::Fail, "repo:a", "m")];
        let found: Vec<&Finding> = one.iter().collect();
        let out = render_check(&found, &["a"], &style());
        assert!(out.contains("1 fail  0 warn"), "{out}");
    }

    #[test]
    fn colours_follow_the_level() {
        let on = Style {
            colour: true,
            ..style()
        };
        let out = check_with(&on);
        assert!(out.contains(&on.paint(Tone::Alert, "fail")), "{out}");
        assert!(out.contains(&on.paint(Tone::Amber, "warn")), "{out}");
        let diff = render_change(&added(), &removed(), Some(1), &on);
        assert!(
            diff.contains(&format!("\x1b[{}m  - cargo.layer 1", Tone::Dim.ansi())),
            "{diff}"
        );
    }
}
