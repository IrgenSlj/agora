//! The `agora brief` text: what changed, the closest first, cut to a size a session reads whole.

use agora_graph::changes::{Change, FormatMove, Judged, LINES, Repo};
use agora_model::NodeId;
use std::collections::{BTreeMap, BTreeSet};

/// The most characters of a brief without `--full`.
const CAP: usize = 1500;
/// Lost upstream items named before the rest are counted.
const LOST: usize = 5;

/// How one crate changed, in a few words.
fn summary(change: &Change) -> String {
    if change.new || change.gone {
        return if change.new { "new" } else { "gone" }.into();
    }
    let mut parts = Vec::new();
    let mut pair = |(came, went): (usize, usize), noun: &str| {
        let s = if came + went == 1 { "" } else { "s" };
        match (came, went) {
            (0, 0) => {}
            (n, 0) => parts.push(format!("+{n} {noun}{s}")),
            (0, n) => parts.push(format!("−{n} {noun}{s}")),
            (a, b) => parts.push(format!("+{a} −{b} {noun}{s}")),
        }
    };
    pair((change.items_in.len(), change.items_out.len()), "item");
    pair(change.modules, "module");
    pair(change.uses, "use");
    let alone = parts.is_empty() && change.other.is_empty();
    if change.lines.abs() >= LINES || (alone && change.lines != 0) {
        let sign = if change.lines < 0 { "−" } else { "+" };
        parts.push(format!("{sign}{} lines", change.lines.unsigned_abs()));
    }
    parts.extend(change.other.iter().cloned());
    parts.join(", ")
}

/// A repository's own changes in a few words; empty when only crates changed.
fn repo_summary(repo: &Repo) -> String {
    if repo.new || repo.gone {
        return if repo.new { "new" } else { "gone" }.into();
    }
    let mut parts = Vec::new();
    if let Some((a, b)) = &repo.head {
        let short = |h: &Option<String>| h.clone().unwrap_or_else(|| "none".into());
        parts.push(format!("head {}→{}", short(a), short(b)));
    }
    parts.extend(repo.other.iter().cloned());
    parts.extend(repo.judges.iter().map(|judged| match judged {
        Judged::First(name, fix) => format!("{name} read, {fix} to fix"),
        Judged::Moved(name, rules) => {
            let side = |v: &Option<String>| v.clone().unwrap_or_else(|| "none".into());
            let moved = rules.iter();
            let moved = moved.map(|(rule, a, b)| format!("{rule} {}→{}", side(a), side(b)));
            format!("{name} {}", moved.collect::<Vec<_>>().join(", "))
        }
    }));
    parts.join(", ")
}

/// What a brief says around the changes.
pub struct BriefHead {
    /// The first line: the repository, the entries compared and the time.
    pub header: String,
    /// The CI runs that are not green now, or why they were not read, whatever changed.
    pub ci: Vec<String>,
    /// The last lines, whatever was cut.
    pub footer: Vec<String>,
    /// The command that prints this brief whole.
    pub replay: String,
}

/// Everything a brief can say, before it is cut to size.
pub struct Brief {
    head: BriefHead,
    here: Option<(String, Repo)>,
    uses: Vec<String>,
    formats: Vec<String>,
    others: Vec<(String, Repo)>,
}

fn more(n: usize) -> String {
    format!("{n} more")
}

impl Brief {
    /// A brief for the repository `name`: its own changes, then those of the `upstream` crates it
    /// uses and of the formats it shares, then the other repositories'.
    pub fn new(
        head: BriefHead,
        name: &str,
        mut all: BTreeMap<String, Repo>,
        upstream: &BTreeSet<NodeId>,
        moves: &[FormatMove],
    ) -> Brief {
        // An upstream crate already has its line under Uses.
        let elsewhere = |(repo, mut changed): (String, Repo)| {
            let used = |c: &str| upstream.contains(&NodeId(format!("crate:{c}")));
            changed.crates.retain(|(c, _)| !used(c));
            (!changed.is_empty()).then_some((repo, changed))
        };
        Brief {
            head,
            uses: uses_lines(&all, upstream),
            formats: format_lines(moves),
            here: all.remove_entry(name),
            others: all.into_iter().filter_map(elsewhere).collect(),
        }
    }

    /// There is nothing to tell.
    pub fn is_empty(&self) -> bool {
        self.head.ci.is_empty()
            && self.here.is_none()
            && self.uses.is_empty()
            && self.formats.is_empty()
            && self.others.is_empty()
    }

    /// The text with at most `k` crates per repository, and how many it left out.
    fn render(&self, k: usize) -> (Vec<String>, usize) {
        let mut out = vec![self.head.header.clone()];
        out.extend(self.head.ci.iter().map(|line| format!("CI {line}")));
        let mut hidden = 0;
        if let Some((name, repo)) = &self.here {
            let short = |c: &str| c.strip_prefix(&format!("{name}/")).unwrap_or(c).to_owned();
            out.push(
                format!("Here  {}", repo_summary(repo))
                    .trim_end()
                    .to_owned(),
            );
            for (krate, change) in repo.crates.iter().take(k) {
                out.push(format!("  {}  {}", short(krate), summary(change)));
            }
            let rest = repo.crates.len().saturating_sub(k);
            if rest > 0 {
                out.push(format!("  {} crates", more(rest)));
            }
            hidden += rest;
        }
        if !self.uses.is_empty() {
            out.push("Uses".into());
            out.extend(self.uses.iter().map(|line| format!("  {line}")));
        }
        if !self.formats.is_empty() {
            out.push("Formats".into());
            out.extend(self.formats.iter().map(|line| format!("  {line}")));
        }
        if !self.others.is_empty() {
            out.push("Others".into());
        }
        for (name, repo) in &self.others {
            let mut parts: Vec<String> = Some(repo_summary(repo))
                .filter(|s| !s.is_empty())
                .into_iter()
                .collect();
            let short = |c: &str| c.strip_prefix(&format!("{name}/")).unwrap_or(c).to_owned();
            // A line elsewhere names only crates that changed in more than a few lines.
            let shown: Vec<_> = repo
                .crates
                .iter()
                .filter(|(_, c)| c.weight() > 0)
                .take(k)
                .collect();
            for (krate, change) in &shown {
                parts.push(format!("{} {}", short(krate), summary(change)));
            }
            let rest = repo.crates.len() - shown.len();
            if rest > 0 {
                parts.push(format!("{} crates", more(rest)));
            }
            hidden += rest;
            out.push(format!("  {name}  {}", parts.join("; ")));
        }
        out.extend(self.head.footer.iter().cloned());
        (out, hidden)
    }

    /// The most detail that fits the cap, or all of it; a cut always says how to see the rest.
    pub fn fit(&self, full: bool) -> String {
        let note = |what: String| format!("cut: {what} · {} shows all", self.head.replay);
        let join = |lines: &[String]| lines.iter().map(|l| format!("{l}\n")).collect::<String>();
        if full {
            return join(&self.render(usize::MAX).0);
        }
        for k in (0..=12).rev() {
            let (lines, hidden) = self.render(k);
            let mut text = join(&lines);
            if hidden > 0 {
                text += &format!("{}\n", note(format!("{hidden} crates")));
            }
            if text.chars().count() <= CAP {
                return text;
            }
        }
        let (lines, _) = self.render(0);
        let mut text = String::new();
        for (i, line) in lines.iter().enumerate() {
            let end = format!("{}\n", note(format!("{} lines", lines.len() - i)));
            if text.chars().count() + line.chars().count() + 1 + end.chars().count() > CAP {
                return text + &end;
            }
            text += &format!("{line}\n");
        }
        text
    }
}

/// A line for each format that moved: its ends that came or went, then the crates that changed.
fn format_lines(moves: &[FormatMove]) -> Vec<String> {
    let shown = |c: &NodeId| c.0.strip_prefix("crate:").unwrap_or(&c.0).to_owned();
    let line = |moved: &FormatMove| {
        let mut parts = Vec::new();
        if moved.new || moved.gone {
            parts.push(if moved.new { "new" } else { "gone" }.into());
        }
        for (ends, word) in [(&moved.added, "added"), (&moved.dropped, "dropped")] {
            parts.extend(
                ends.iter()
                    .map(|(c, role)| format!("{role} {word} {}", shown(c))),
            );
        }
        for (c, roles, change) in &moved.changed {
            let roles = roles.join(" and ");
            parts.push(format!("{roles} {} {}", shown(c), summary(change)));
        }
        let handle = moved.id.0.strip_prefix("format:").unwrap_or(&moved.id.0);
        format!("{handle}  {}", parts.join("; "))
    };
    moves.iter().map(line).collect()
}

/// The upstream crates that changed, each with the items it lost first.
fn uses_lines(all: &BTreeMap<String, Repo>, upstream: &BTreeSet<NodeId>) -> Vec<String> {
    let mut out = Vec::new();
    for repo in all.values() {
        for (krate, change) in &repo.crates {
            if !upstream.contains(&NodeId(format!("crate:{krate}"))) {
                continue;
            }
            let mut line = format!("{krate}  {}", summary(change));
            if !change.items_out.is_empty() && !change.new {
                let lost: Vec<&str> = change
                    .items_out
                    .iter()
                    .take(LOST)
                    .map(String::as_str)
                    .collect();
                line += &format!(" · lost {}", lost.join(", "));
                if change.items_out.len() > LOST {
                    line += &format!(" and {}", more(change.items_out.len() - LOST));
                }
            }
            out.push(line);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_graph::Graph;
    use agora_graph::changes::{changes, format_moves};
    use agora_model::agora_json::Value;
    use agora_model::{Fact, json};

    fn fact(subject: &str, key: &str, value: Value) -> Fact {
        Fact::new(subject, key, value, "test", "t")
    }

    fn item(kind: &str, name: &str, line: u32) -> Value {
        let o = agora_model::agora_json::Object::new()
            .with("kind", kind)
            .with("name", name)
            .with("path", "src/lib.rs")
            .with("line", line);
        Value::Object(o)
    }

    #[test]
    fn a_format_shows_when_its_ends_move_or_the_other_side_changed() {
        let krate = |c: &str, lines: i64| {
            [
                fact(&format!("crate:{c}"), "cargo.targets", json!(["lib"])),
                fact(&format!("crate:{c}"), "rust.lines", json!(lines)),
            ]
        };
        let format = |id: &str, writers: &[&str], readers: &[&str]| {
            let s = format!("format:{id}");
            let mut v = vec![fact(&s, "format.v", json!(1))];
            v.extend(writers.iter().map(|w| fact(&s, "format.writer", json!(*w))));
            v.extend(readers.iter().map(|r| fact(&s, "format.reader", json!(*r))));
            v
        };
        let at = |kit: i64, app: i64, wire_readers: &[&str]| {
            let mut v: Vec<Fact> =
                [krate("r/app", app), krate("s/kit", kit), krate("s/cli", 9)].concat();
            v.extend(format("wire@1", &["crate:s/kit"], wire_readers));
            v.extend(format("own@1", &["crate:s/kit"], &["crate:s/cli"]));
            v.extend(format("self@1", &["crate:r/app"], &["outside"]));
            v
        };
        let (old, new) = (
            at(100, 100, &["crate:r/app"]),
            at(300, 200, &["crate:r/app", "crate:s/cli"]),
        );
        let roots: Vec<(String, std::path::PathBuf)> = ["r", "s"]
            .iter()
            .map(|r| (r.to_string(), format!("/x/{r}").into()))
            .collect();
        let (before, current) = (
            Graph::from_facts(&old, &roots),
            Graph::from_facts(&new, &roots),
        );
        let all = changes(&old, &new);
        // In r, self@1's only crate is here, so its change is no news from the other side.
        assert_eq!(
            format_lines(&format_moves(&before, &current, &all, "r")),
            ["wire@1  reader added s/cli; writer s/kit +200 lines"]
        );
        assert_eq!(
            format_lines(&format_moves(&before, &current, &all, "s")),
            [
                "own@1  writer s/kit +200 lines",
                "wire@1  reader added s/cli; reader r/app +100 lines; writer s/kit +200 lines",
            ]
        );
        assert!(format_lines(&format_moves(&before, &current, &all, "t")).is_empty());
    }

    #[test]
    fn a_crate_change_counts_items_modules_uses_and_lines() {
        let old = [
            fact(
                "crate:r/a",
                "rust.items",
                json!([item("fn", "keep", 1), item("fn", "old", 2)]),
            ),
            fact("crate:r/a", "rust.lines", json!(100)),
            fact("crate:r/a", "cargo.uses", json!("crate:r/b")),
            fact("crate:r/a", "cargo.version", json!("0.1.0")),
        ];
        let new = [
            fact(
                "crate:r/a",
                "rust.items",
                json!([item("fn", "keep", 9), item("fn", "new", 3)]),
            ),
            fact("crate:r/a", "rust.lines", json!(30)),
            fact("crate:r/a", "cargo.modules", json!(["io"])),
            fact("crate:r/a", "cargo.version", json!("0.2.0")),
        ];
        let all = changes(&old, &new);
        let (name, change) = &all["r"].crates[0];
        assert_eq!(name, "r/a");
        assert_eq!(
            summary(change),
            "+1 −1 items, +1 module, −1 use, −70 lines, version"
        );
    }

    #[test]
    fn small_line_changes_show_only_alone_and_moves_are_no_change() {
        let at = |line, lines| {
            [
                fact("crate:r/a", "rust.items", json!([item("fn", "f", line)])),
                fact("crate:r/a", "rust.lines", json!(lines)),
            ]
        };
        assert!(changes(&at(1, 10), &at(5, 10)).is_empty());
        assert_eq!(
            summary(&changes(&at(1, 10), &at(1, 14))["r"].crates[0].1),
            "+4 lines"
        );
    }

    #[test]
    fn repositories_show_their_head_but_not_running_git_state() {
        let at = |head, dirty| {
            [
                fact("repo:r", "git.head", json!(head)),
                fact("repo:r", "git.dirty", json!(dirty)),
            ]
        };
        assert!(changes(&at("a1", false), &at("a1", true)).is_empty());
        assert_eq!(
            repo_summary(&changes(&at("a1", false), &at("b2", true))["r"]),
            "head a1→b2"
        );
    }

    #[test]
    fn practice_names_each_rule_that_moved_and_a_first_reading_once() {
        let at = |answers: &[(&str, &str)]| {
            let mut facts = vec![fact("repo:r", "git.head", json!("a1"))];
            for (rule, value) in answers {
                facts.push(fact("repo:r", &format!("practice.{rule}"), json!(*value)));
            }
            facts
        };
        let before = at(&[("dev-debug", "fix"), ("test-files", "fix 57")]);
        assert_eq!(
            repo_summary(&changes(&at(&[]), &before)["r"]),
            "practice read, 2 to fix"
        );
        let after = at(&[("dev-debug", "ok"), ("test-files", "fix 40")]);
        assert_eq!(
            repo_summary(&changes(&before, &after)["r"]),
            "practice dev-debug fix→ok, test-files fix 57→fix 40"
        );
        assert!(changes(&after, &after).is_empty());
    }

    #[test]
    fn a_long_brief_cuts_crates_first_and_names_the_replay() {
        let crate_change = |n: usize| {
            let change = Change {
                items_in: (0..n).map(|i| format!("fn item_{i}")).collect(),
                ..Change::default()
            };
            (format!("r/crate_with_a_long_name_{n:02}"), change)
        };
        let moved = || Some((Some("a".into()), Some("b".into())));
        let others = (0..30)
            .map(|i| {
                let repo = Repo {
                    head: moved(),
                    crates: (1..9).map(crate_change).collect(),
                    ..Repo::default()
                };
                (format!("repository_{i:02}"), repo)
            })
            .collect();
        let brief = Brief {
            head: BriefHead {
                header: "PRIVATE BRIEF r".into(),
                ci: Vec::new(),
                footer: vec!["Checks".into()],
                replay: "agora brief r --since 1 --through 2 --full".into(),
            },
            here: Some((
                "r".into(),
                Repo {
                    head: moved(),
                    crates: (1..40).map(crate_change).collect(),
                    ..Repo::default()
                },
            )),
            uses: vec![],
            formats: vec![],
            others,
        };
        let short = brief.fit(false);
        assert!(short.chars().count() <= CAP, "{}", short.chars().count());
        assert!(short.ends_with("--through 2 --full shows all\n"), "{short}");
        assert!(brief.fit(true).contains("crate_with_a_long_name_39"));
    }
}
