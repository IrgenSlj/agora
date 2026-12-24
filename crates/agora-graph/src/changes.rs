//! What changed between two sets of facts, for the brief: each repository's own answers, its crates
//! by the size of their change, and the formats whose other side moved. Pure sums; the text is in
//! `agora-term`.

use crate::Graph;
use crate::formats::declared;
use agora_model::agora_json::{self, Value};
use agora_model::{EdgeKind, Fact, NodeId};
use std::collections::{BTreeMap, BTreeSet};

/// A smaller change in lines shows only when nothing else about the crate changed.
pub const LINES: i64 = 50;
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

/// The crates outside the repository `name` that its crates use.
pub fn providers(graph: &Graph, name: &str) -> BTreeSet<NodeId> {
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
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    /// It was not there before.
    pub new: bool,
    /// It is no longer there.
    pub gone: bool,
    /// Public items that came, as `kind name`.
    pub items_in: BTreeSet<String>,
    /// Public items that went.
    pub items_out: BTreeSet<String>,
    /// How many modules came and went.
    pub modules: (usize, usize),
    /// How many used crates came and went.
    pub uses: (usize, usize),
    /// Lines more, or fewer below zero.
    pub lines: i64,
    /// The last part of every other key that changed.
    pub other: BTreeSet<String>,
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
    /// How much changed, to put the largest first; a few lines alone weigh nothing.
    pub fn weight(&self) -> usize {
        let (m, u) = (self.modules, self.uses);
        let size = self.items_in.len() + self.items_out.len() + m.0 + m.1 + u.0 + u.1;
        let lines = usize::try_from(self.lines.unsigned_abs()).unwrap_or(usize::MAX);
        let fresh = if self.new || self.gone { 25 } else { 0 };
        size + lines / LINES as usize + self.other.len() + fresh
    }
}

/// One repository's changes: its own answers, and its crates, largest change first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Repo {
    /// It was not there before.
    pub new: bool,
    /// It is no longer there.
    pub gone: bool,
    /// The commit before and after, when it moved.
    pub head: Option<(Option<String>, Option<String>)>,
    /// The last part of every other key that changed, but Git's running state.
    pub other: Vec<String>,
    /// The answers of `practice` and `health` that moved.
    pub judges: Vec<Judged>,
    /// The crates that changed, by name.
    pub crates: Vec<(String, Change)>,
}

/// How the answers of one judge moved.
#[derive(Clone, Debug, PartialEq)]
pub enum Judged {
    /// The first reading of this judge, and how many rules need a look.
    First(&'static str, usize),
    /// The rules whose answer moved, each before and after.
    Moved(&'static str, Vec<(String, Option<String>, Option<String>)>),
}

impl Repo {
    /// Nothing changed, neither its own answers nor a crate.
    pub fn is_empty(&self) -> bool {
        *self == Repo::default()
    }
}

/// A repository's own facts: its head, and any other key that is not Git's running state.
fn compare_repo(old: Option<&Keys>, new: Option<&Keys>) -> Repo {
    let mut out = Repo {
        new: old.is_none() && new.is_some(),
        gone: old.is_some() && new.is_none(),
        ..Repo::default()
    };
    if old.is_none() || new.is_none() {
        return out;
    }
    let head = |keys| members(keys, &["git.head"]).into_iter().next();
    let (a, b) = (head(old), head(new));
    if a != b {
        out.head = Some((a, b));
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
            out.other.push(tail(key));
        }
    }
    let judges = JUDGES.iter();
    out.judges = judges
        .filter_map(|judge| answers_moved(judge, old, new))
        .collect();
    out
}

/// The answers of one judge that moved, or how many need a look when it is read first.
fn answers_moved(judge: &'static str, old: Option<&Keys>, new: Option<&Keys>) -> Option<Judged> {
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
        return Some(Judged::First(name, b.values().filter(|v| !fine(v)).count()));
    }
    let rules: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    let moved = rules
        .into_iter()
        .filter(|rule| a.get(*rule) != b.get(*rule))
        .map(|rule| (rule.clone(), a.get(rule).cloned(), b.get(rule).cloned()))
        .collect();
    Some(Judged::Moved(name, moved))
}

/// What changed from `old` to `new`, by repository; one that did not change is not there.
pub fn changes(old: &[Fact], new: &[Fact]) -> BTreeMap<String, Repo> {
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
            let crates = std::mem::take(&mut out.entry(repo.to_owned()).or_default().crates);
            let own = compare_repo(a, b);
            out.insert(repo.to_owned(), Repo { crates, ..own });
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

/// The ends of a format: each crate and whether it writes or reads it.
pub type Ends = Vec<(NodeId, &'static str)>;

/// A format whose ends moved, or whose other side changed.
#[derive(Clone, Debug, PartialEq)]
pub struct FormatMove {
    /// The format.
    pub id: NodeId,
    /// It was not there before.
    pub new: bool,
    /// It is no longer there.
    pub gone: bool,
    /// Ends that came.
    pub added: Ends,
    /// Ends that went.
    pub dropped: Ends,
    /// Crates at an end that changed while another end is in the repository asked about, with
    /// what they do.
    pub changed: Vec<(NodeId, Vec<&'static str>, Change)>,
}

/// Formats with an end in `name` whose ends were added or dropped, or whose crate at one end
/// changed while another end sits in `name`: the other side of a boundary moved.
pub fn format_moves(
    before: &Graph,
    current: &Graph,
    all: &BTreeMap<String, Repo>,
    name: &str,
) -> Vec<FormatMove> {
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
        let (added, dropped) = match (&old, &new) {
            (Some(a), Some(b)) => (
                b.difference(a).cloned().collect(),
                a.difference(b).cloned().collect(),
            ),
            _ => (Vec::new(), Vec::new()),
        };
        let mut roles: BTreeMap<&NodeId, Vec<&'static str>> = BTreeMap::new();
        for (c, role) in new.iter().flatten() {
            roles.entry(c).or_default().push(role);
        }
        let across = |c: &NodeId| every.iter().any(|d| *d != c && here(d));
        let moved = FormatMove {
            new: old.is_none(),
            gone: new.is_none(),
            added,
            dropped,
            changed: roles
                .into_iter()
                .filter(|(c, _)| across(c))
                .filter_map(|(c, roles)| Some((c.clone(), roles, (*changed.get(&c.0)?).clone())))
                .collect(),
            id,
        };
        let ends_moved = !moved.added.is_empty() || !moved.dropped.is_empty();
        if moved.new || moved.gone || ends_moved || !moved.changed.is_empty() {
            out.push(moved);
        }
    }
    out
}
