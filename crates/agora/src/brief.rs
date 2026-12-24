//! A short private brief: what changed between two verified points of the log.
//!
//! It compares the facts at the start with the facts at the end, so a change that came and
//! went inside the interval does not show. It never scans and never reads a lab file.

use crate::{Failure, now};
use agora_check::{Floor, Policy, Report};
use agora_graph::Graph;
use agora_graph::formats::declared;
use agora_log::Log;
use agora_model::agora_json::{self, Value};
use agora_model::{EdgeKind, Fact, NodeId};
use agora_source::RepoConfig;
use agora_term::{one_line, red_run};
use agora_work::runs::last_runs;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::ExitCode;

const CAP: usize = 1500;
/// A smaller change in lines shows only when nothing else about the crate changed.
const LINES: i64 = 50;
/// Lost upstream items named before the rest are counted.
const LOST: usize = 5;
/// Keys a crate's summary counts itself (dependency evidence goes with the uses), and one that
/// changes whenever a crate moves.
const COUNTED: [&str; 8] = [
    "rust.items",
    "rust.lines",
    "cargo.modules",
    "cargo.uses",
    "cargo.uses_git",
    "cargo.uses_path",
    "cargo.dep",
    "cargo.manifest_dir",
];
const USES: [&str; 3] = ["cargo.uses", "cargo.uses_git", "cargo.uses_path"];
/// The repository keys `diff` adds for each rule of a command that judges a repository.
const JUDGES: [&str; 2] = ["practice.", "health."];

#[derive(Default)]
pub(crate) struct Options {
    pub since: Option<usize>,
    pub through: Option<usize>,
    pub full: bool,
    pub advance: bool,
}

// A fixed list of addresses. Never walk a lab, follow a link, or import text as instructions.
fn addresses(root: &Path) -> Vec<&'static str> {
    [
        "AGENTS.md",
        "PLAN.md",
        "lab/BOARD.md",
        "lab/research/INDEX.md",
        "lab/prompts/README.md",
        "lab/metrics/INDEX.md",
        "lab/modules/INDEX.md",
    ]
    .into_iter()
    .filter(|rel| {
        let mut path = root.to_path_buf();
        for part in rel.split('/') {
            path.push(part);
            let Ok(meta) = path.symlink_metadata() else {
                return false;
            };
            if meta.is_symlink() {
                return false;
            }
            if path == root.join(rel) {
                return meta.is_file();
            }
        }
        false
    })
    .collect()
}

fn providers(graph: &Graph, name: &str) -> BTreeSet<NodeId> {
    graph
        .crates_in(name)
        .into_iter()
        .flat_map(|n| graph.uses(&n.id))
        .filter(|id| id.repository() != Some(name))
        .cloned()
        .collect()
}

/// A subject's facts by key; a key may hold several values.
type Keys<'a> = BTreeMap<&'a str, Vec<&'a Value>>;

fn by_subject(facts: &[Fact]) -> BTreeMap<&str, Keys<'_>> {
    let mut out: BTreeMap<&str, Keys<'_>> = BTreeMap::new();
    for f in facts {
        out.entry(&f.subject)
            .or_default()
            .entry(&f.key)
            .or_default()
            .push(&f.value);
    }
    out
}

/// The members of some keys as text: a list value gives one member per element.
fn members(keys: Option<&Keys>, of: &[&str]) -> BTreeSet<String> {
    let text = |v: &Value| {
        v.as_str()
            .map_or_else(|| agora_json::to_canonical(v), str::to_owned)
    };
    of.iter()
        .filter_map(|key| keys?.get(key))
        .flatten()
        .flat_map(|v| match v.as_array() {
            Some(list) => list.iter().map(text).collect(),
            None => vec![text(v)],
        })
        .collect()
}

/// Items by kind, name and file; a line number alone moving is no change.
fn items(keys: Option<&Keys>) -> BTreeSet<(String, String)> {
    let field = |v: &Value, k| v.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    keys.and_then(|k| k.get("rust.items"))
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_array())
        .flatten()
        .map(|item| {
            let label = format!("{} {}", field(item, "kind"), field(item, "name"));
            (label, field(item, "path"))
        })
        .collect()
}

fn lines(keys: Option<&Keys>) -> i64 {
    keys.and_then(|k| k.get("rust.lines"))
        .and_then(|v| v.first())
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
}

/// How one crate changed between the two points.
#[derive(Debug, Default, PartialEq)]
struct Change {
    new: bool,
    gone: bool,
    items_in: BTreeSet<String>,
    items_out: BTreeSet<String>,
    modules: (usize, usize),
    uses: (usize, usize),
    lines: i64,
    other: BTreeSet<String>,
}

fn counts(old: &BTreeSet<String>, new: &BTreeSet<String>) -> (usize, usize) {
    (new.difference(old).count(), old.difference(new).count())
}

fn tail(key: &str) -> String {
    key.rsplit('.').next().unwrap_or(key).to_owned()
}

fn compare(old: Option<&Keys>, new: Option<&Keys>) -> Option<Change> {
    let (before, after) = (items(old), items(new));
    let labels = |a: &BTreeSet<_>, b| {
        a.difference(b)
            .map(|(l, _): &(String, _)| l.clone())
            .collect()
    };
    let mut c = Change {
        new: old.is_none(),
        gone: new.is_none(),
        items_in: labels(&after, &before),
        items_out: labels(&before, &after),
        ..Change::default()
    };
    if c.new || c.gone {
        return (old.is_some() || new.is_some()).then_some(c);
    }
    let modules = |keys| members(keys, &["cargo.modules"]);
    c.modules = counts(&modules(old), &modules(new));
    c.uses = counts(&members(old, &USES), &members(new, &USES));
    c.lines = lines(new) - lines(old);
    let keys: BTreeSet<&str> = old
        .into_iter()
        .chain(new)
        .flat_map(|k| k.keys().copied())
        .collect();
    for key in keys.into_iter().filter(|k| !COUNTED.contains(k)) {
        if members(old, &[key]) != members(new, &[key]) {
            c.other.insert(tail(key));
        }
    }
    (c != Change::default()).then_some(c)
}

impl Change {
    fn weight(&self) -> usize {
        let (m, u) = (self.modules, self.uses);
        let size = self.items_in.len() + self.items_out.len() + m.0 + m.1 + u.0 + u.1;
        let lines = usize::try_from(self.lines.unsigned_abs()).unwrap_or(usize::MAX);
        let fresh = if self.new || self.gone { 25 } else { 0 };
        size + lines / LINES as usize + self.other.len() + fresh
    }

    fn summary(&self) -> String {
        if self.new || self.gone {
            return if self.new { "new" } else { "gone" }.into();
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
        pair((self.items_in.len(), self.items_out.len()), "item");
        pair(self.modules, "module");
        pair(self.uses, "use");
        let alone = parts.is_empty() && self.other.is_empty();
        if self.lines.abs() >= LINES || (alone && self.lines != 0) {
            let sign = if self.lines < 0 { "−" } else { "+" };
            parts.push(format!("{sign}{} lines", self.lines.unsigned_abs()));
        }
        parts.extend(self.other.iter().cloned());
        parts.join(", ")
    }
}

/// A repository's own facts: its head, and any other key that is not Git's running state.
fn repo_summary(old: Option<&Keys>, new: Option<&Keys>) -> String {
    match (old, new) {
        (None, None) => return String::new(),
        (None, Some(_)) => return "new".into(),
        (Some(_), None) => return "gone".into(),
        _ => {}
    }
    let head = |keys| members(keys, &["git.head"]).into_iter().next();
    let mut parts = Vec::new();
    let (a, b) = (head(old), head(new));
    if a != b {
        let short = |h: Option<String>| h.unwrap_or_else(|| "none".into());
        parts.push(format!("head {}→{}", short(a), short(b)));
    }
    let keys: BTreeSet<&str> = old
        .into_iter()
        .chain(new)
        .flat_map(|k| k.keys().copied())
        .collect();
    for key in keys {
        let running = key.starts_with("git.") || key == "cargo.packages";
        let own = JUDGES.iter().any(|judge| key.starts_with(judge));
        if !running && !own && members(old, &[key]) != members(new, &[key]) {
            parts.push(tail(key));
        }
    }
    parts.extend(
        JUDGES
            .iter()
            .filter_map(|judge| answers_moved(judge, old, new)),
    );
    parts.join(", ")
}

/// The answers of one judge that moved, `rule fix→ok`; a first reading says only how many need a
/// look.
fn answers_moved(judge: &str, old: Option<&Keys>, new: Option<&Keys>) -> Option<String> {
    let name = judge.trim_end_matches('.');
    let answers = |keys: Option<&Keys>| -> BTreeMap<String, String> {
        keys.into_iter()
            .flat_map(|k| k.keys())
            .filter_map(|key| {
                let rule = key.strip_prefix(judge)?;
                let value = members(keys, &[*key]).into_iter().next()?;
                Some((rule.to_owned(), value))
            })
            .collect()
    };
    let (a, b) = (answers(old), answers(new));
    if a == b {
        return None;
    }
    if a.is_empty() {
        let fine = |v: &&String| matches!(v.as_str(), "ok" | "unknown" | "0");
        let fix = b.values().filter(|v| !fine(v)).count();
        return Some(format!("{name} read, {fix} to fix"));
    }
    let rules: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    let moved: Vec<String> = rules
        .into_iter()
        .filter(|rule| a.get(*rule) != b.get(*rule))
        .map(|rule| {
            let side = |m: &BTreeMap<String, String>| {
                m.get(rule).map_or("none", String::as_str).to_owned()
            };
            format!("{rule} {}→{}", side(&a), side(&b))
        })
        .collect();
    Some(format!("{name} {}", moved.join(", ")))
}

/// One repository's changes: its own summary and its crates, largest change first.
#[derive(Debug, Default)]
struct Repo {
    summary: String,
    crates: Vec<(String, Change)>,
}

impl Repo {
    fn is_empty(&self) -> bool {
        self.summary.is_empty() && self.crates.is_empty()
    }
}

fn changes(old: &[Fact], new: &[Fact]) -> BTreeMap<String, Repo> {
    let (old, new) = (by_subject(old), by_subject(new));
    let subjects: BTreeSet<&str> = old.keys().chain(new.keys()).copied().collect();
    let mut out: BTreeMap<String, Repo> = BTreeMap::new();
    for subject in subjects {
        let id = NodeId(subject.to_owned());
        let Some(repo) = id.repository() else {
            continue;
        };
        let (a, b) = (old.get(subject), new.get(subject));
        if subject.starts_with("repo:") {
            out.entry(repo.to_owned()).or_default().summary = repo_summary(a, b);
        } else if let Some(change) = compare(a, b) {
            let name = subject.strip_prefix("crate:").unwrap_or(subject).to_owned();
            out.entry(repo.to_owned())
                .or_default()
                .crates
                .push((name, change));
        }
    }
    out.retain(|_, r| !r.is_empty());
    for repo in out.values_mut() {
        repo.crates
            .sort_by(|(a, x), (b, y)| y.weight().cmp(&x.weight()).then(a.cmp(b)));
    }
    out
}

/// Everything a brief can say, before it is cut to size.
struct Brief {
    header: String,
    /// CI runs that are red now, whatever changed.
    red: Vec<String>,
    here: Option<(String, Repo)>,
    uses: Vec<String>,
    formats: Vec<String>,
    others: Vec<(String, Repo)>,
    footer: Vec<String>,
    replay: String,
}

fn more(n: usize) -> String {
    format!("{n} more")
}

impl Brief {
    fn is_empty(&self) -> bool {
        self.red.is_empty()
            && self.here.is_none()
            && self.uses.is_empty()
            && self.formats.is_empty()
            && self.others.is_empty()
    }

    /// The text with at most `k` crates per repository, and how many it left out.
    fn render(&self, k: usize) -> (Vec<String>, usize) {
        let mut out = vec![self.header.clone()];
        out.extend(self.red.iter().map(|line| format!("CI red  {line}")));
        let mut hidden = 0;
        if let Some((name, repo)) = &self.here {
            let short = |c: &str| c.strip_prefix(&format!("{name}/")).unwrap_or(c).to_owned();
            out.push(format!("Here  {}", repo.summary).trim_end().to_owned());
            for (krate, change) in repo.crates.iter().take(k) {
                out.push(format!("  {}  {}", short(krate), change.summary()));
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
            let mut parts: Vec<String> = Some(repo.summary.clone())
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
                parts.push(format!("{} {}", short(krate), change.summary()));
            }
            let rest = repo.crates.len() - shown.len();
            if rest > 0 {
                parts.push(format!("{} crates", more(rest)));
            }
            hidden += rest;
            out.push(format!("  {name}  {}", parts.join("; ")));
        }
        out.extend(self.footer.iter().cloned());
        (out, hidden)
    }

    /// The most detail that fits the cap; a cut always says how to see the rest.
    fn fit(&self, full: bool) -> String {
        let note = |what: String| format!("cut: {what} · {} shows all", self.replay);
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

/// Formats with an end in `name` whose ends were added or dropped, or whose crate at one end
/// changed while another end sits in `name`: the other side of a boundary moved.
fn format_lines(
    before: &Graph,
    current: &Graph,
    all: &BTreeMap<String, Repo>,
    name: &str,
) -> Vec<String> {
    let changed: BTreeMap<String, &Change> = all
        .values()
        .flat_map(|r| &r.crates)
        .map(|(c, change)| (format!("crate:{c}"), change))
        .collect();
    let ends = |g: &Graph, id: &NodeId| -> Option<BTreeSet<(NodeId, &'static str)>> {
        let node = g.node(id)?;
        Some(
            [(EdgeKind::Writes, "writer"), (EdgeKind::Reads, "reader")]
                .into_iter()
                .flat_map(|(kind, role)| declared(node, kind).into_iter().map(move |c| (c, role)))
                .collect(),
        )
    };
    let here = |c: &NodeId| c.repository() == Some(name);
    let shown = |c: &NodeId| c.0.strip_prefix("crate:").unwrap_or(&c.0).to_owned();
    let ids: BTreeSet<NodeId> = before
        .formats()
        .into_iter()
        .chain(current.formats())
        .map(|n| n.id.clone())
        .collect();
    let mut out = Vec::new();
    for id in ids {
        let (old, new) = (ends(before, &id), ends(current, &id));
        let every: BTreeSet<&NodeId> = old.iter().chain(&new).flatten().map(|(c, _)| c).collect();
        if !every.iter().any(|c| here(c)) {
            continue;
        }
        let mut parts: Vec<String> = match (&old, &new) {
            (Some(a), Some(b)) => {
                let moved = |x: &BTreeSet<(NodeId, &str)>, y, word: &str| {
                    x.difference(y)
                        .map(|(c, role)| format!("{role} {word} {}", shown(c)))
                        .collect::<Vec<_>>()
                };
                [moved(b, a, "added"), moved(a, b, "dropped")].concat()
            }
            (None, _) => vec!["new".into()],
            (_, None) => vec!["gone".into()],
        };
        let mut roles: BTreeMap<&NodeId, Vec<&str>> = BTreeMap::new();
        for (c, role) in new.iter().flatten() {
            roles.entry(c).or_default().push(role);
        }
        for (c, roles) in roles {
            let Some(change) = changed.get(&c.0) else {
                continue;
            };
            if every.iter().any(|d| *d != c && here(d)) {
                let roles = roles.join(" and ");
                parts.push(format!("{roles} {} {}", shown(c), change.summary()));
            }
        }
        if !parts.is_empty() {
            let handle = id.0.strip_prefix("format:").unwrap_or(&id.0);
            out.push(format!("{handle}  {}", parts.join("; ")));
        }
    }
    out
}

/// The upstream crates that changed, each with the items it lost first.
fn uses_lines(all: &BTreeMap<String, Repo>, upstream: &BTreeSet<NodeId>) -> Vec<String> {
    let mut out = Vec::new();
    for repo in all.values() {
        for (krate, change) in &repo.crates {
            if !upstream.contains(&NodeId(format!("crate:{krate}"))) {
                continue;
            }
            let mut line = format!("{krate}  {}", change.summary());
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

pub(crate) fn run(
    path: &Path,
    repos: &[RepoConfig],
    names: &[String],
    opt: &Options,
) -> Result<ExitCode, Failure> {
    let [name] = names else {
        return Err(Failure::Usage("brief needs one repository".into()));
    };
    let repo = repos
        .iter()
        .find(|r| r.name == *name)
        .ok_or_else(|| Failure::Usage("unknown brief repository".into()))?;
    let log = Log::open(path).map_err(|e| Failure::Error(e.to_string()))?;
    let entries = log.entries();
    if entries.is_empty() {
        return Err(Failure::Error(
            "no private history yet. Run agora diff first".into(),
        ));
    }
    let end = opt.through.unwrap_or(entries.len());
    let saved = match (opt.since, opt.through) {
        (None, None) => log.position(name).map_err(|e| {
            Failure::Error(format!(
                "{e}; `agora brief {name} --since N --advance` saves a new one"
            ))
        })?,
        _ => None,
    };
    let since = opt
        .since
        .or(saved.map(|p| p.seq))
        .unwrap_or(end.saturating_sub(1));
    if since > end || end > entries.len() || end == 0 {
        return Err(Failure::Usage(
            "brief needs 0 <= since <= through and an existing end entry".into(),
        ));
    }
    let roots: Vec<_> = repos
        .iter()
        .map(|r| (r.name.clone(), r.path.clone()))
        .collect();
    let (old, new) = (log.facts_at(since), log.facts_at(end));
    let (Some(old), Some(new)) = (old, new) else {
        unreachable!("both points were checked against the log");
    };
    let (before, current) = (
        Graph::from_facts(&old, &roots),
        Graph::from_facts(&new, &roots),
    );
    if !current
        .repos()
        .iter()
        .any(|r| r.name == *name && r.attrs.contains_key("files.present"))
    {
        return Err(Failure::Error(
            "repository absent at that entry. Check the log or run agora diff".into(),
        ));
    }
    let mut upstream = providers(&current, name);
    upstream.extend(providers(&before, name));
    let mut all = changes(&old, &new);
    let report = Report::evaluate(&current, &Floor::builtin(), names, vec![], Policy::House);
    let mut footer = vec![format!(
        "Checks  {} fail · {} warn under house rules",
        report.fail, report.warn
    )];
    let paths = addresses(&repo.path);
    if !paths.is_empty() {
        footer.push(format!("Local  {}", paths.join("  ")));
    }
    // A session starts with `--advance`: only then is CI worth the wait of a second or two.
    let mut red = Vec::new();
    if opt.advance {
        let now = now();
        match agora_source::ci::latest(&repo.path) {
            Ok(runs) => {
                let last = last_runs(&runs.unwrap_or_default(), now);
                let last = last.iter().filter(|run| run.red > 0);
                red = last.map(|run| red_run(run, now)).collect();
            }
            Err(e) => footer.push(format!("CI  cannot be read: {}", one_line(&e.to_string()))),
        }
    }
    let at = &entries[end - 1].at;
    let brief = Brief {
        header: format!(
            "PRIVATE BRIEF {name} · entries {since}→{end} · {}",
            at.get(..16).unwrap_or(at).replace('T', " ")
        ),
        red,
        uses: uses_lines(&all, &upstream),
        formats: format_lines(&before, &current, &all, name),
        here: all.remove_entry(name.as_str()),
        others: all
            .into_iter()
            .filter_map(|(repo, mut changed)| {
                // An upstream crate already has its line under Uses.
                changed
                    .crates
                    .retain(|(c, _)| !upstream.contains(&NodeId(format!("crate:{c}"))));
                (!changed.is_empty()).then_some((repo, changed))
            })
            .collect(),
        footer,
        replay: format!("agora brief {name} --since {since} --through {end} --full"),
    };
    let text = if brief.is_empty() {
        String::new()
    } else {
        brief.fit(opt.full)
    };
    if deliver(&text)? && opt.advance {
        log.save_position(name, end)
            .map_err(|e| Failure::Error(e.to_string()))?;
    }
    Ok(ExitCode::SUCCESS)
}

/// Write the brief; false when the reader went away, so no position moves past unread text.
fn deliver(text: &str) -> Result<bool, Failure> {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => Ok(false),
        Err(e) => Err(Failure::Error(format!(
            "cannot write to standard output: {e}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_model::json;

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
            format_lines(&before, &current, &all, "r"),
            ["wire@1  reader added s/cli; writer s/kit +200 lines"]
        );
        assert_eq!(
            format_lines(&before, &current, &all, "s"),
            [
                "own@1  writer s/kit +200 lines",
                "wire@1  reader added s/cli; reader r/app +100 lines; writer s/kit +200 lines",
            ]
        );
        assert!(format_lines(&before, &current, &all, "t").is_empty());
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
            change.summary(),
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
            changes(&at(1, 10), &at(1, 14))["r"].crates[0].1.summary(),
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
            changes(&at("a1", false), &at("b2", true))["r"].summary,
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
            changes(&at(&[]), &before)["r"].summary,
            "practice read, 2 to fix"
        );
        let after = at(&[("dev-debug", "ok"), ("test-files", "fix 40")]);
        assert_eq!(
            changes(&before, &after)["r"].summary,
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
        let others = (0..30)
            .map(|i| {
                let repo = Repo {
                    summary: "head a→b".into(),
                    crates: (1..9).map(crate_change).collect(),
                };
                (format!("repository_{i:02}"), repo)
            })
            .collect();
        let brief = Brief {
            header: "PRIVATE BRIEF r".into(),
            red: Vec::new(),
            here: Some((
                "r".into(),
                Repo {
                    summary: "head a→b".into(),
                    crates: (1..40).map(crate_change).collect(),
                },
            )),
            uses: vec![],
            formats: vec![],
            others,
            footer: vec!["Checks".into()],
            replay: "agora brief r --since 1 --through 2 --full".into(),
        };
        let short = brief.fit(false);
        assert!(short.chars().count() <= CAP, "{}", short.chars().count());
        assert!(short.ends_with("--through 2 --full shows all\n"), "{short}");
        assert!(brief.fit(true).contains("crate_with_a_long_name_39"));
    }
}
