//! Who a change to one crate reaches, and why.
//!
//! The walk goes backwards over uses with a visited set. Direct users come first, then the
//! others by distance; ties go by id. Each user keeps its shortest path, the count of its other
//! dependencies that also lead to the crate and, for a direct user, how it declared the crate.
//! Git declarations the map could not match to one checkout are kept as "maybe". When nothing is
//! found and a repository went unread, the answer is "unknown", never "none".

use crate::Graph;
use agora_model::{Fact, NodeId, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

/// Who a change to one crate reaches.
pub struct Impact {
    /// The crate that changes.
    pub target: NodeId,
    /// The log entry the walk used, when the crate is gone from the map.
    pub entry: Option<usize>,
    /// Crates that use it, nearest first.
    pub users: Vec<User>,
    /// Additional packages to check. Only their first hop is a development dependency.
    pub test_users: Vec<User>,
    /// Git declarations with no one checkout on the map.
    pub maybe: Vec<Maybe>,
    /// Repositories on the map.
    pub repos: usize,
    /// Repositories whose Cargo or remote source could not read them.
    pub unread: Vec<String>,
    /// One test command per repository: `(repository, command)`.
    pub checks: Vec<(String, String)>,
}

/// A crate that uses the target, directly or through others.
pub struct User {
    /// The crate.
    pub id: NodeId,
    /// The crates between it and the target on its shortest path, nearest to it first.
    pub via: Vec<NodeId>,
    /// Its other dependencies that also lead to the target.
    pub others: usize,
    /// Direct declarations of the target, or the first test hop for a test user.
    pub evidence: Vec<Value>,
}

/// A Git declaration of the target's package that the map could not match to one checkout.
pub struct Maybe {
    /// The crate that declares it.
    pub id: NodeId,
    /// Checkouts on the map with the declared origin; none when the origin is not on the map.
    pub checkouts: Vec<String>,
    /// Its declarations of the target's package.
    pub evidence: Vec<Value>,
}

impl Impact {
    /// What the report concludes: users, maybe, unknown or none.
    pub fn answer(&self) -> &'static str {
        if !self.users.is_empty() || !self.test_users.is_empty() {
            "users"
        } else if !self.maybe.is_empty() {
            "maybe"
        } else if !self.unread.is_empty() {
            "unknown"
        } else {
            "none"
        }
    }
}

/// The crate a word names: `REPO/CRATE`, or a crate name that only one repository holds.
pub fn target(graph: &Graph, word: &str) -> Result<NodeId, String> {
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

/// One state of the map: its graph, the facts it was built from, and where each repository lies.
#[derive(Clone, Copy)]
pub struct State<'a> {
    /// The graph.
    pub graph: &'a Graph,
    /// The facts it was built from.
    pub facts: &'a [Fact],
    /// Each repository with its folder.
    pub roots: &'a [(String, PathBuf)],
}

/// Who a change to the target reaches. The users come from `older`, an entry of the log, when the
/// crate is gone from the map; what is open and what to run come from the map as it is `now`.
pub fn impact(
    now: State,
    older: Option<(usize, State)>,
    target: &NodeId,
    mut unread: Vec<String>,
) -> Impact {
    let held = older.map_or(now, |(_, state)| state);
    let users = users(held, target);
    let test_users = test_users(held, target, &users);
    let maybe = maybe(now.graph, now.facts, target);
    unread.sort();
    unread.dedup();

    let mut tests: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    let on_map = std::iter::once(target)
        .chain(users.iter().map(|u| &u.id))
        .chain(test_users.iter().map(|u| &u.id))
        .chain(maybe.iter().map(|m| &m.id))
        .filter(|id| now.graph.node(id).is_some());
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

    Impact {
        target: target.clone(),
        entry: older.map(|(entry, _)| entry),
        users,
        test_users,
        maybe,
        repos: now.roots.len(),
        unread,
        checks,
    }
}

/// The backward walk: every crate that reaches the target, nearest first, ties by id.
fn users(
    State {
        graph,
        facts,
        roots,
    }: State,
    target: &NodeId,
) -> Vec<User> {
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
    State {
        graph,
        facts,
        roots,
    }: State,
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
pub fn short(id: &NodeId) -> &str {
    id.0.strip_prefix("crate:").unwrap_or(&id.0)
}

/// The crate's own name.
fn name(id: &NodeId) -> &str {
    id.0.rsplit_once('/').map_or(&id.0, |(_, n)| n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_model::agora_json::Object;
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
        users(
            State {
                graph: &graph(facts),
                facts,
                roots: &[],
            },
            &id,
        )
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
        let found = users(
            State {
                graph: &graph,
                facts: &facts,
                roots: &roots,
            },
            &target,
        );
        assert_eq!(found[0].evidence.len(), 1);
        assert_eq!(text(&found[0].evidence[0], "path"), Some("low"));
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
        let found = users(
            State {
                graph: &graph(&facts),
                facts: &facts,
                roots: &roots,
            },
            &id,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].others, 0);
        let kinds: Vec<_> = found[0].evidence.iter().map(|v| text(v, "kind")).collect();
        assert_eq!(kinds, [Some("normal"), Some("build")]);
    }
}
