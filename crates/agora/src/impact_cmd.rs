//! `agora impact REPO/CRATE`: who a change to one crate reaches, and why.
//!
//! The walk goes backwards over uses with a visited set. Direct users come first, then the
//! others by distance; ties go by id. Each user keeps its shortest path, the count of its other
//! dependencies that also lead to the crate and, for a direct user, how it declared the crate.
//! Git declarations the map could not match to one checkout are kept as "maybe". A crate gone
//! from the map is walked in the newest log entry that held it. When nothing is found and a
//! repository went unread, the answer is "unknown", never "none".

use crate::cli::Args;
use crate::{Failure, Outcome, Scanned, Setup, print};
use agora_graph::Graph;
use agora_log::Log;
use agora_model::agora_json::{self, Object};
use agora_model::{Fact, NodeId, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

pub(crate) fn check(args: &Args) -> Result<(), Failure> {
    if args.names.len() != 1 {
        return Err(Failure::Usage("impact takes one crate, REPO/CRATE".into()));
    }
    Ok(())
}

/// Both spellings end with the crate. Only a missing crate needs private history.
pub(crate) fn run(args: &Args, s: &Setup, scan: Scanned) -> Outcome {
    let word = args.names.last().expect("impact arguments checked");
    let id = target(&scan.graph, word).map_err(Failure::Error)?;
    let log = if scan.graph.node(&id).is_some() {
        None
    } else {
        let path = s.history.path(false).map_err(Failure::Error)?;
        Some(Log::open(&path).map_err(|e| Failure::Error(e.to_string()))?)
    };
    let report = report(&scan, &id, log.as_ref()).map_err(Failure::Error)?;
    print(&if args.json {
        render_json(&report)
    } else {
        render(&report)
    })
}

/// Who a change to one crate reaches.
struct Report {
    target: NodeId,
    /// The log entry the walk used, when the crate is gone from the map.
    entry: Option<usize>,
    users: Vec<User>,
    /// Additional packages to check. Only their first hop is a development dependency.
    test_users: Vec<User>,
    maybe: Vec<Maybe>,
    /// Repositories on the map.
    repos: usize,
    /// Repositories whose Cargo or remote source could not read them.
    unread: Vec<String>,
    /// One test command per repository: `(repository, command)`.
    checks: Vec<(String, String)>,
}

/// A crate that uses the target, directly or through others.
struct User {
    id: NodeId,
    /// The crates between it and the target on its shortest path, nearest to it first.
    via: Vec<NodeId>,
    /// Its other dependencies that also lead to the target.
    others: usize,
    /// Direct declarations of the target, or the first test hop for a test user.
    evidence: Vec<Value>,
}

/// A Git declaration of the target's package that the map could not match to one checkout.
struct Maybe {
    id: NodeId,
    /// Checkouts on the map with the declared origin; none when the origin is not on the map.
    checkouts: Vec<String>,
    evidence: Vec<Value>,
}

/// The crate a word names: `REPO/CRATE`, or a crate name that only one repository holds.
fn target(graph: &Graph, word: &str) -> Result<NodeId, String> {
    if word.contains('/') {
        return Ok(NodeId(format!("crate:{word}")));
    }
    let named: Vec<&NodeId> = graph
        .nodes()
        .iter()
        .filter(|n| n.id.is_crate() && n.name == word)
        .map(|n| &n.id)
        .collect();
    match named[..] {
        [id] => Ok((*id).clone()),
        [] => Err(format!(
            "no crate {word} on the map: write REPO/CRATE to look in the log"
        )),
        _ => Err(format!(
            "{word} names {} crates ({}): write REPO/CRATE",
            named.len(),
            named
                .iter()
                .map(|id| short(id))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// The report for a crate on the map, or for one the log still holds.
fn report(scan: &Scanned, target: &NodeId, log: Option<&Log>) -> Result<Report, String> {
    let older = match log {
        None => None,
        Some(log) => {
            let entry = last_held(log, target)
                .ok_or_else(|| format!("{} is not on the map or in the log", short(target)))?;
            let facts = log
                .facts_at(entry)
                .ok_or_else(|| format!("the log has no entry {entry}"))?;
            Some((entry, Graph::from_facts(&facts, &scan.roots), facts))
        }
    };
    let (graph, facts) = older
        .as_ref()
        .map_or((&scan.graph, &scan.facts[..]), |(_, g, f)| (g, &f[..]));
    let users = users(graph, facts, &scan.roots, target);
    let test_users = test_users(graph, facts, &scan.roots, target, &users);
    let maybe = maybe(&scan.graph, &scan.facts, target);

    let mut unread: Vec<String> = scan
        .problems
        .iter()
        .filter(|p| p.source.is_none_or(|s| s == "cargo" || s == "remote"))
        .map(|p| p.repo.clone())
        .collect();
    unread.sort();
    unread.dedup();

    let mut tests: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    let on_map = std::iter::once(target)
        .chain(users.iter().map(|u| &u.id))
        .chain(test_users.iter().map(|u| &u.id))
        .chain(maybe.iter().map(|m| &m.id))
        .filter(|id| scan.graph.node(id).is_some());
    for id in on_map {
        if let Some(repo) = id.repository() {
            tests.entry(repo.to_string()).or_default().insert(name(id));
        }
    }
    let checks = tests
        .into_iter()
        .map(|(repo, crates)| {
            let packages: Vec<String> = crates.iter().map(|c| format!("-p {c}")).collect();
            (repo, format!("cargo test {}", packages.join(" ")))
        })
        .collect();

    Ok(Report {
        target: target.clone(),
        entry: older.map(|(entry, _, _)| entry),
        users,
        test_users,
        maybe,
        repos: scan.repos.len(),
        unread,
        checks,
    })
}

/// The newest state of the log, counted in entries, that held the crate's Cargo facts.
fn last_held(log: &Log, target: &NodeId) -> Option<usize> {
    let held = |f: &Fact| f.subject == target.0 && f.key.starts_with("cargo.");
    if log.facts().iter().any(held) {
        return Some(log.entries().len());
    }
    let gone = log
        .entries()
        .iter()
        .rev()
        .find(|e| e.removed.iter().any(held) && !e.added.iter().any(held))?;
    usize::try_from(gone.seq).ok().map(|seq| seq - 1)
}

/// The backward walk: every crate that reaches the target, nearest first, ties by id.
fn users(graph: &Graph, facts: &[Fact], roots: &[(String, PathBuf)], target: &NodeId) -> Vec<User> {
    let mut next_hop: HashMap<&NodeId, &NodeId> = HashMap::new();
    let mut seen: HashSet<&NodeId> = HashSet::from([target]);
    let mut found: Vec<&NodeId> = Vec::new();
    let mut frontier = vec![target];
    while !frontier.is_empty() {
        let mut next = Vec::new();
        for &hop in &frontier {
            let mut by = graph.used_by(hop);
            by.sort();
            for user in by {
                if seen.insert(user) {
                    next_hop.insert(user, hop);
                    next.push(user);
                }
            }
        }
        next.sort();
        found.extend(&next);
        frontier = next;
    }
    let declared = Declared::of(graph, roots, target);
    found
        .into_iter()
        .map(|id| {
            let mut via = Vec::new();
            let mut hop = next_hop[id];
            while hop != target {
                via.push(hop.clone());
                hop = next_hop[hop];
            }
            let leads: BTreeSet<&NodeId> = graph
                .uses(id)
                .into_iter()
                .filter(|d| seen.contains(d))
                .collect();
            User {
                id: id.clone(),
                others: leads.len().saturating_sub(1),
                evidence: if via.is_empty() {
                    declared.by(facts, id)
                } else {
                    Vec::new()
                },
                via,
            }
        })
        .collect()
}

/// Visit the target and its normal and build users in walk order. A test user
/// never joins the frontier, even when it is itself a library.
fn test_users(
    graph: &Graph,
    facts: &[Fact],
    roots: &[(String, PathBuf)],
    target: &NodeId,
    users: &[User],
) -> Vec<User> {
    let mut by_package: HashMap<&str, Vec<(NodeId, &Value)>> = HashMap::new();
    let reached: HashSet<_> = std::iter::once(target)
        .chain(users.iter().map(|u| &u.id))
        .collect();
    for f in facts {
        if f.key == "cargo.dep"
            && text(&f.value, "kind") == Some("dev")
            && let Some(package) = text(&f.value, "package")
        {
            let id = NodeId(f.subject.clone());
            if !reached.contains(&id) {
                by_package.entry(package).or_default().push((id, &f.value));
            }
        }
    }
    let mut found = BTreeMap::<NodeId, User>::new();
    let hops =
        std::iter::once((target, &[][..])).chain(users.iter().map(|u| (&u.id, u.via.as_slice())));
    for (hop, tail) in hops {
        let Some(deps) = by_package.get(name(hop)) else {
            continue;
        };
        let declared = Declared::of(graph, roots, hop);
        let mut matched = BTreeMap::<&NodeId, Vec<Value>>::new();
        for (id, dep) in deps {
            if declared.matches(id, dep) {
                matched.entry(id).or_default().push((*dep).clone());
            }
        }
        for (id, evidence) in matched {
            found
                .entry(id.clone())
                .and_modify(|u| u.others += 1)
                .or_insert_with(|| User {
                    id: id.clone(),
                    via: if hop == target {
                        vec![]
                    } else {
                        std::iter::once(hop.clone())
                            .chain(tail.iter().cloned())
                            .collect()
                    },
                    others: 0,
                    evidence,
                });
        }
    }
    let mut result: Vec<_> = found.into_values().collect();
    result.sort_by_key(|u| u.via.len());
    result
}

/// Group live declarations by origin as well as package. The same package name
/// can refer to unrelated Git repositories. Test declarations have no map edge.
fn maybe(graph: &Graph, facts: &[Fact], target: &NodeId) -> Vec<Maybe> {
    let repo = NodeId(format!("repo:{}", target.repository().unwrap_or_default()));
    let package = name(target);
    let mut gaps = BTreeMap::new();
    for f in facts {
        if f.key != "cargo.dep" || text(&f.value, "package") != Some(package) {
            continue;
        }
        let Some(git) = text(&f.value, "git") else {
            continue;
        };
        let candidates = graph.checkouts(git);
        if !candidates.is_empty()
            && (!candidates.contains(&repo)
                || (candidates.len() == 1 && graph.node(target).is_some()))
        {
            continue;
        }
        gaps.entry((&f.subject, git))
            .or_insert_with(|| Maybe {
                id: NodeId(f.subject.clone()),
                checkouts: candidates
                    .iter()
                    .filter_map(NodeId::repository)
                    .map(str::to_string)
                    .collect(),
                evidence: vec![],
            })
            .evidence
            .push(f.value.clone());
    }
    gaps.into_values().collect()
}

/// Where the target can be declared from: its folder and its repository's Git address.
struct Declared<'a> {
    roots: &'a [(String, PathBuf)],
    package: String,
    dir: Option<PathBuf>,
    origin: Option<String>,
}

impl<'a> Declared<'a> {
    fn of(graph: &Graph, roots: &'a [(String, PathBuf)], target: &NodeId) -> Declared<'a> {
        let repo = target.repository().unwrap_or_default();
        let dir = graph
            .node(target)
            .and_then(|n| n.attrs.get("cargo.manifest_dir")?.as_str())
            .and_then(|dir| folder(roots, repo, dir));
        let origin = graph
            .node(&NodeId(format!("repo:{repo}")))
            .and_then(|r| r.attrs.get("remote.address")?.as_str())
            .filter(|origin| graph.checkouts(origin).len() == 1)
            .map(str::to_string);
        Declared {
            roots,
            package: name(target).to_string(),
            dir,
            origin,
        }
    }

    /// The declarations by which `user` asked for the target.
    fn by(&self, facts: &[Fact], user: &NodeId) -> Vec<Value> {
        declarations(facts, user)
            .filter(|v| text(v, "kind") != Some("dev") && self.matches(user, v))
            .cloned()
            .collect()
    }

    fn matches(&self, user: &NodeId, v: &Value) -> bool {
        let repo = user.repository().unwrap_or_default();
        match (text(v, "path"), text(v, "git")) {
            (Some(path), _) => self.dir.is_some() && folder(self.roots, repo, path) == self.dir,
            (None, Some(git)) => {
                text(v, "package") == Some(&self.package) && Some(git) == self.origin.as_deref()
            }
            _ => false,
        }
    }
}

/// A folder written from a repository's root, with `..` resolved by hand: it may be gone.
fn folder(roots: &[(String, PathBuf)], repo: &str, written: &str) -> Option<PathBuf> {
    let mut out = roots.iter().find(|(name, _)| name == repo)?.1.clone();
    for part in written.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            part => out.push(part),
        }
    }
    Some(out)
}

fn declarations<'a>(facts: &'a [Fact], user: &'a NodeId) -> impl Iterator<Item = &'a Value> {
    facts
        .iter()
        .filter(move |f| f.subject == user.0 && f.key == "cargo.dep")
        .map(|f| &f.value)
}

fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

/// `repo/crate`, as a person writes it.
fn short(id: &NodeId) -> &str {
    id.0.strip_prefix("crate:").unwrap_or(&id.0)
}

/// The crate's own name.
fn name(id: &NodeId) -> &str {
    id.0.rsplit_once('/').map_or(&id.0, |(_, n)| n)
}

/// What the report concludes: users, maybe, unknown or none.
fn answer(r: &Report) -> &'static str {
    if !r.users.is_empty() || !r.test_users.is_empty() {
        "users"
    } else if !r.maybe.is_empty() {
        "maybe"
    } else if !r.unread.is_empty() {
        "unknown"
    } else {
        "none"
    }
}

/// One declaration in words: how it comes, then build, optional, condition and local name.
fn declared(v: &Value) -> String {
    let mut parts = Vec::new();
    match (text(v, "path"), text(v, "git")) {
        (Some(_), _) => parts.push("path".to_string()),
        (None, Some(git)) => match text(v, "pin") {
            Some(pin) => parts.push(format!("git {git} {pin}")),
            None => parts.push(format!("git {git}")),
        },
        _ => {}
    }
    if let Some(kind @ ("build" | "dev")) = text(v, "kind") {
        parts.push(kind.into());
    }
    if v.get("optional") == Some(&Value::from(true)) {
        parts.push("optional".into());
    }
    if let Some(when) = text(v, "when") {
        parts.push(when.into());
    }
    if let (Some(name), Some(package)) = (text(v, "name"), text(v, "package"))
        && name != package
    {
        parts.push(format!("as {name}"));
    }
    parts.join(" · ")
}

/// The report as text for agents.
fn render(r: &Report) -> String {
    let mut out = format!("IMPACT  {}", short(&r.target));
    if let Some(entry) = r.entry {
        out.push_str(&format!("  gone from the map; users as of entry {entry}"));
    }
    out.push('\n');
    let width = r
        .users
        .iter()
        .chain(&r.test_users)
        .map(|u| short(&u.id).len())
        .chain(r.maybe.iter().map(|m| short(&m.id).len()))
        .max()
        .unwrap_or(0);
    let direct = r.users.iter().filter(|u| u.via.is_empty()).count();
    match answer(r) {
        "unknown" => out.push_str(&format!(
            "users    unknown: {} could not be read\n",
            r.unread.join(", ")
        )),
        "none" | "maybe" => out.push_str("users    none\n"),
        _ => out.push_str(&format!(
            "users    {}: {direct} direct, {} through others\n",
            r.users.len(),
            r.users.len() - direct
        )),
    }
    for u in &r.users {
        out.push_str(&user_line(u, width));
    }
    if !r.test_users.is_empty() {
        let count = r.test_users.len();
        let s = if count == 1 { "" } else { "s" };
        out.push_str(&format!("tests    {count} additional package{s}\n"));
        for u in &r.test_users {
            out.push_str(&user_line(u, width));
        }
    }
    if !r.maybe.is_empty() {
        out.push_str(&format!("maybe    {}\n", r.maybe.len()));
    }
    for m in &r.maybe {
        let said: Vec<String> = m.evidence.iter().map(declared).collect();
        let origin = match &m.checkouts[..] {
            [] => "its origin is not on the map".to_string(),
            [one] => format!("its origin is {one}, which no longer has it"),
            many => format!(
                "its origin has {} checkouts: {}",
                many.len(),
                many.join(", ")
            ),
        };
        let said = if said.is_empty() {
            "git".to_string()
        } else {
            said.join("; ")
        };
        out.push_str(&format!("  {:width$}  {said} · {origin}\n", short(&m.id)));
    }
    let read = r.repos - r.unread.len().min(r.repos);
    out.push_str(&format!("read     {read} of {} repositories", r.repos));
    if !r.unread.is_empty() {
        out.push_str(&format!("; unread: {}", r.unread.join(", ")));
    }
    out.push('\n');
    for (i, (repo, run)) in r.checks.iter().enumerate() {
        let head = if i == 0 { "run" } else { "" };
        out.push_str(&format!("{head:9}{repo}: {run}\n"));
    }
    out
}

fn user_line(u: &User, width: usize) -> String {
    let mut why = u
        .evidence
        .iter()
        .map(declared)
        .collect::<Vec<_>>()
        .join("; ");
    if !u.via.is_empty() {
        let hops: Vec<&str> = u.via.iter().map(short).collect();
        if !why.is_empty() {
            why.push(' ');
        }
        why.push_str(&format!("via {}", hops.join(" → ")));
    } else if why.is_empty() {
        why.push_str("declared");
    }
    if u.others > 0 {
        let s = if u.others == 1 { "" } else { "s" };
        why.push_str(&format!(" · {} other route{s}", u.others));
    }
    format!("  {:width$}  {why}\n", short(&u.id))
}

/// The report as JSON with a final newline. A path is written from the declaring
/// repository's root.
fn render_json(r: &Report) -> String {
    let evidence = |list: &[Value]| -> Vec<Value> {
        list.iter()
            .map(|v| {
                let field = |k| v.get(k).cloned().unwrap_or(Value::Null);
                let from = if v.get("path").is_some() {
                    "path"
                } else {
                    "git"
                };
                Value::Object(
                    Object::new()
                        .with("package", field("package"))
                        .with("name", field("name"))
                        .with("kind", field("kind"))
                        .with("optional", field("optional"))
                        .with("when", field("when"))
                        .with("from", from)
                        .with("path", field("path"))
                        .with("git", field("git"))
                        .with("pin", field("pin")),
                )
            })
            .collect()
    };
    let rows = |users: &[User]| -> Vec<Value> {
        users
            .iter()
            .map(|u| {
                Value::Object(
                    Object::new()
                        .with("crate", short(&u.id))
                        .with("distance", u.via.len() + 1)
                        .with("via", u.via.iter().map(short).collect::<Vec<_>>())
                        .with("others", u.others)
                        .with("evidence", evidence(&u.evidence)),
                )
            })
            .collect()
    };
    let maybe: Vec<Value> = r
        .maybe
        .iter()
        .map(|m| {
            Value::Object(
                Object::new()
                    .with("crate", short(&m.id))
                    .with("checkouts", m.checkouts.clone())
                    .with("evidence", evidence(&m.evidence)),
            )
        })
        .collect();
    let checks: Vec<Value> = r
        .checks
        .iter()
        .map(|(repo, run)| Value::Object(Object::new().with("repo", repo).with("run", run)))
        .collect();
    let v = Value::Object(
        Object::new()
            .with("v", 1u8)
            .with("crate", short(&r.target))
            .with("entry", r.entry)
            .with("answer", answer(r))
            .with("users", rows(&r.users))
            .with("test_users", rows(&r.test_users))
            .with("maybe", maybe)
            .with(
                "coverage",
                Object::new()
                    .with("repos", r.repos)
                    .with("unread", r.unread.clone()),
            )
            .with("checks", checks),
    );
    let mut s = agora_json::to_string_pretty(&v);
    s.push('\n');
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_model::json;

    fn f(subject: &str, key: &str, value: Value) -> Fact {
        Fact::new(subject, key, value, "t", "2026-01-01T00:00:00Z")
    }

    fn krate(repo: &str, name: &str) -> Fact {
        f(
            &format!("crate:{repo}/{name}"),
            "cargo.targets",
            json!(["lib"]),
        )
    }

    fn uses(from: &str, to: &str) -> Fact {
        f(
            &format!("crate:{from}"),
            "cargo.uses",
            json!(format!("crate:{to}")),
        )
    }

    fn graph(facts: &[Fact]) -> Graph {
        Graph::from_facts(facts, &[("r".into(), PathBuf::from("/r"))])
    }

    fn walk(facts: &[Fact], target: &str) -> Vec<(String, Vec<String>, usize)> {
        let id = NodeId(format!("crate:{target}"));
        users(&graph(facts), facts, &[], &id)
            .into_iter()
            .map(|u| {
                let via = u.via.iter().map(|v| short(v).to_string()).collect();
                (short(&u.id).to_string(), via, u.others)
            })
            .collect()
    }

    #[test]
    fn a_diamond_counts_the_other_route_and_a_cycle_ends() {
        let mut facts: Vec<Fact> = ["low", "left", "right", "top", "loop"]
            .iter()
            .map(|n| krate("r", n))
            .collect();
        facts.extend([
            uses("r/left", "r/low"),
            uses("r/right", "r/low"),
            uses("r/top", "r/left"),
            uses("r/top", "r/right"),
            uses("r/low", "r/loop"),
            uses("r/loop", "r/low"),
        ]);
        let got = walk(&facts, "r/low");
        let want = [
            ("r/left", vec![], 0),
            ("r/loop", vec![], 0),
            ("r/right", vec![], 0),
            ("r/top", vec!["r/left"], 1),
        ];
        let want: Vec<(String, Vec<String>, usize)> = want
            .into_iter()
            .map(|(id, via, n)| (id.into(), via.into_iter().map(Into::into).collect(), n))
            .collect();
        assert_eq!(got, want);
    }

    #[test]
    fn a_path_user_does_not_confirm_a_second_ambiguous_git_declaration() {
        let origin = "example.invalid/team/kit";
        let facts = [
            krate("r", "low"),
            krate("r", "app"),
            f("repo:r", "remote.address", json!(origin)),
            f("repo:copy", "remote.address", json!(origin)),
            f("crate:r/low", "cargo.manifest_dir", json!("low")),
            uses("r/app", "r/low"),
            f(
                "crate:r/app",
                "cargo.dep",
                Value::Object(Object::new().with("package", "low").with("path", "low")),
            ),
            f(
                "crate:r/app",
                "cargo.dep",
                Value::Object(Object::new().with("package", "low").with("git", origin)),
            ),
        ];
        let roots = [
            ("r".into(), PathBuf::from("/r")),
            ("copy".into(), PathBuf::from("/copy")),
        ];
        let graph = Graph::from_facts(&facts, &roots);
        let target = NodeId("crate:r/low".into());
        let found = users(&graph, &facts, &roots, &target);
        assert_eq!(found[0].evidence.len(), 1);
        assert_eq!(declared(&found[0].evidence[0]), "path");
        let gaps = maybe(&graph, &facts, &target);
        assert_eq!(gaps[0].checkouts, ["copy", "r"]);
    }

    #[test]
    fn a_crate_used_to_build_and_to_run_is_one_user_with_two_declarations() {
        let dep = |kind: &str| {
            let v = Object::new()
                .with("package", "low")
                .with("name", "low")
                .with("kind", kind)
                .with("optional", false)
                .with("when", Value::Null)
                .with("path", "low");
            f("crate:r/top", "cargo.dep", Value::Object(v))
        };
        let mut facts = vec![krate("r", "low"), krate("r", "top")];
        facts.push(f("crate:r/low", "cargo.manifest_dir", json!("low")));
        facts.extend([uses("r/top", "r/low"), uses("r/top", "r/low")]);
        facts.extend([dep("normal"), dep("build")]);
        let id = NodeId("crate:r/low".into());
        let roots = [("r".to_string(), PathBuf::from("/r"))];
        let found = users(&graph(&facts), &facts, &roots, &id);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].others, 0);
        let said: Vec<String> = found[0].evidence.iter().map(declared).collect();
        assert_eq!(said, ["path", "path · build"]);
    }

    #[test]
    fn the_newest_state_that_held_a_removed_crate_is_found() {
        let dir = std::env::temp_dir().join(format!("agora-impact-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("log.jsonl");
        let _ = std::fs::remove_file(&path);
        let mut log = Log::open(&path).expect("log");
        let gone = krate("r", "gone");
        let stays = krate("r", "stays");
        for (added, removed) in [
            (vec![gone.clone(), stays.clone()], vec![]),
            (vec![f("crate:r/stays", "rust.lines", json!(3))], vec![]),
            (vec![], vec![gone]),
        ] {
            let change = agora_log::Change { added, removed };
            log.append(change, "2026-01-01T00:00:00Z").expect("append");
        }
        assert_eq!(last_held(&log, &NodeId("crate:r/gone".into())), Some(2));
        assert_eq!(last_held(&log, &NodeId("crate:r/stays".into())), Some(3));
        assert_eq!(last_held(&log, &NodeId("crate:r/never".into())), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
