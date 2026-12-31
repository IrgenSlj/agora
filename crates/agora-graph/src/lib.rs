//! The graph of parts, built from facts on every run.

#![cfg_attr(not(test), warn(clippy::unwrap_used))]
#![forbid(unsafe_code)]

pub mod catalogue;
pub mod changes;
pub mod formats;
pub mod impact;
pub mod library;

pub use formats::FormatGap;

use agora_model::Value;
use agora_model::{Edge, EdgeKind, Fact, Node, NodeId};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

/// Nodes and edges, with the queries the views need.
#[derive(Debug, Default)]
pub struct Graph {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    index: HashMap<NodeId, usize>,
    outgoing: Vec<Vec<usize>>,
    incoming: Vec<Vec<usize>>,
    depths: Vec<usize>,
    stray: Vec<NodeId>,
    conflicts: Vec<(NodeId, u8, u8)>,
    unresolved_git: Vec<GitUseGap>,
    by_origin: HashMap<String, Vec<NodeId>>,
    format_gaps: Vec<FormatGap>,
}

/// A Git dependency declaration the local graph could not match to one package.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct GitUseGap {
    /// Package that declared the dependency.
    pub from: NodeId,
    /// Requested package as declared in Cargo metadata.
    pub package: String,
    /// Configured checkout ids with a matching origin, sorted.
    pub candidates: Vec<NodeId>,
}

/// Kinds of target that make a crate a library.
const LIB_TARGETS: [&str; 5] = ["lib", "rlib", "cdylib", "staticlib", "dylib"];

impl Graph {
    /// Builds the graph. `repos` lists each repository's name and absolute path, in order.
    pub fn from_facts(facts: &[Fact], repos: &[(String, PathBuf)]) -> Graph {
        let mut g = Graph::default();
        let mut by_subject: BTreeMap<&str, Vec<&Fact>> = BTreeMap::new();
        for f in facts {
            by_subject.entry(&f.subject).or_default().push(f);
        }
        // A repository name may hold slashes and a crate name never does, so the last slash
        // ends the owner's name.
        let mut owned: BTreeMap<&str, Vec<(&str, &str)>> = BTreeMap::new();
        for subject in by_subject.keys() {
            if let Some((owner, name)) = subject
                .strip_prefix("crate:")
                .and_then(|s| s.rsplit_once('/'))
            {
                owned.entry(owner).or_default().push((name, subject));
            }
        }
        let none: Vec<&Fact> = Vec::new();
        let mut crate_dirs: HashMap<PathBuf, NodeId> = HashMap::new();
        let mut pending_paths: Vec<(NodeId, PathBuf)> = Vec::new();
        let mut pending_git: Vec<(NodeId, &str)> = Vec::new();

        for (name, root) in repos {
            let id = NodeId(format!("repo:{name}"));
            let mut node = new_node(id.clone(), "repo", name, name);
            for f in by_subject.get(id.0.as_str()).unwrap_or(&none) {
                node.attrs.insert(f.key.clone(), f.value.clone());
            }
            if let Some(origin) = node.attrs.get("remote.address").and_then(Value::as_str) {
                g.by_origin
                    .entry(origin.to_owned())
                    .or_default()
                    .push(id.clone());
            }
            g.add(node);
            for (crate_name, subject) in owned.get(name.as_str()).into_iter().flatten() {
                let fs = by_subject.get(subject).unwrap_or(&none);
                let cid = NodeId((*subject).to_string());
                if fs.iter().all(|f| f.key.starts_with("plate.")) {
                    g.stray.push(cid);
                    continue;
                }
                let mut node = new_node(cid.clone(), "component", crate_name, name);
                for f in fs {
                    match (f.key.as_str(), &f.value) {
                        ("cargo.uses", Value::String(to)) => {
                            g.edges.push(Edge {
                                from: cid.clone(),
                                to: NodeId(to.clone()),
                                kind: EdgeKind::Uses,
                            });
                        }
                        ("cargo.uses_path", Value::String(p)) => {
                            pending_paths.push((cid.clone(), PathBuf::from(p)));
                        }
                        ("cargo.uses_git", Value::String(dep)) => {
                            pending_git.push((cid.clone(), dep));
                        }
                        // One per declaration: evidence for impact, not an attribute.
                        ("cargo.dep", _) => {}
                        _ => {
                            node.attrs.insert(f.key.clone(), f.value.clone());
                        }
                    }
                }
                let number = |key: &str| {
                    node.attrs
                        .get(key)
                        .and_then(Value::as_u64)
                        .and_then(|n| u8::try_from(n).ok())
                };
                let (own, plated) = (number("cargo.layer"), number("plate.layer"));
                if let (Some(a), Some(b)) = (own, plated)
                    && a != b
                {
                    g.conflicts.push((cid.clone(), a, b));
                }
                node.layer = own.or(plated);
                if node.layer.is_some() {
                    let from = if own.is_some() { "crate" } else { "config" };
                    node.attrs
                        .insert("layer.from".to_string(), Value::from(from));
                }
                node.description = node
                    .attrs
                    .get("cargo.description")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let text = |key: &str| {
                    node.attrs
                        .get(key)
                        .and_then(Value::as_str)
                        .map(str::to_string)
                };
                let (own_kind, plated_kind) = (text("cargo.kind"), text("plate.kind"));
                let from = if own_kind.is_some() {
                    "crate"
                } else {
                    "config"
                };
                let explicit = own_kind.or(plated_kind);
                node.kind = match explicit {
                    Some(k) => {
                        node.attrs
                            .insert("kind.from".to_string(), Value::from(from));
                        k
                    }
                    None => derived_kind(&node),
                };
                if let Some(dir) = node.attrs.get("cargo.manifest_dir").and_then(Value::as_str) {
                    crate_dirs.insert(root.join(dir), cid.clone());
                }
                g.edges.push(Edge {
                    from: NodeId(format!("repo:{name}")),
                    to: cid,
                    kind: EdgeKind::Contains,
                });
                g.add(node);
            }
        }
        g.add_formats(&by_subject);
        for (from, path) in pending_paths {
            if let Some(to) = crate_dirs.get(&path) {
                g.edges.push(Edge {
                    from,
                    to: to.clone(),
                    kind: EdgeKind::Uses,
                });
            }
        }
        g.resolve_git(pending_git);
        g.index_edges();
        g.depths = g.local_depths();
        g
    }

    /// All checkouts of a known origin, in id order. Only a sole checkout can
    /// identify a Git dependency, including one used just for tests.
    pub fn checkouts(&self, origin: &str) -> &[NodeId] {
        self.by_origin.get(origin).map_or(&[], Vec::as_slice)
    }

    fn resolve_git(&mut self, pending: Vec<(NodeId, &str)>) {
        for candidates in self.by_origin.values_mut() {
            candidates.sort();
        }
        for (from, dep) in pending {
            let Some((origin, package)) = dep.rsplit_once('#') else {
                continue;
            };
            let candidates = self.checkouts(origin);
            if let [checkout] = candidates
                && let Some(name) = checkout.repository()
            {
                let to = NodeId(format!("crate:{name}/{package}"));
                if self.index.contains_key(&to) {
                    self.one_less_outside(&from);
                    self.edges.push(Edge {
                        from,
                        to,
                        kind: EdgeKind::Uses,
                    });
                    continue;
                }
            }
            self.unresolved_git.push(GitUseGap {
                from,
                package: package.to_owned(),
                candidates: candidates.to_vec(),
            });
        }
        self.unresolved_git.sort();
        self.unresolved_git.dedup();
    }

    /// Git declarations whose origin or package could not be matched locally.
    pub fn unresolved_git_uses(&self) -> &[GitUseGap] {
        &self.unresolved_git
    }

    /// Cargo counts a Git dependency as outside; one that is on the map is not.
    fn one_less_outside(&mut self, id: &NodeId) {
        let Some(&i) = self.index.get(id) else { return };
        if let Some(n) = self.nodes[i].attrs.get_mut("cargo.third_party")
            && let Some(less) = n
                .as_u64()
                .and_then(|c| u32::try_from(c).ok()?.checked_sub(1))
        {
            *n = Value::from(less);
        }
    }

    fn add(&mut self, node: Node) {
        self.index.insert(node.id.clone(), self.nodes.len());
        self.nodes.push(node);
    }

    /// Every node: each repository then its crates, in order, then the formats by id.
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// Every edge.
    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    /// Looks a node up by id.
    pub fn node(&self, id: &NodeId) -> Option<&Node> {
        self.index.get(id).map(|&i| &self.nodes[i])
    }

    /// The repository nodes, in configuration order.
    pub fn repos(&self) -> Vec<&Node> {
        self.nodes.iter().filter(|n| n.id.is_repo()).collect()
    }

    /// The crates of one repository, sorted by name.
    pub fn crates_in(&self, repo: &str) -> Vec<&Node> {
        let mut v: Vec<&Node> = self
            .nodes
            .iter()
            .filter(|n| n.id.is_crate() && n.repo == repo)
            .collect();
        v.sort_by(|a, b| a.name.cmp(&b.name));
        v
    }

    // A package can declare the same dependency in several roles. Keep one
    // relationship for traversal and checks, in first-declaration order.
    fn index_edges(&mut self) {
        self.outgoing = vec![vec![]; self.nodes.len()];
        self.incoming = vec![vec![]; self.nodes.len()];
        let mut seen = HashSet::new();
        self.edges.retain(|edge| {
            let Some(&to) = self.index.get(&edge.to) else {
                return false;
            };
            if edge.kind == EdgeKind::Uses {
                let from = self.index[&edge.from];
                if !seen.insert((from, to)) {
                    return false;
                }
                self.outgoing[from].push(to);
                self.incoming[to].push(from);
            }
            true
        });
    }

    fn neighbours(&self, id: &NodeId, links: &[Vec<usize>]) -> Vec<&NodeId> {
        self.index
            .get(id)
            .into_iter()
            .flat_map(|&i| links[i].iter())
            .map(|&j| &self.nodes[j].id)
            .collect()
    }

    /// What a node uses.
    pub fn uses(&self, id: &NodeId) -> Vec<&NodeId> {
        self.neighbours(id, &self.outgoing)
    }

    /// What uses a node.
    pub fn used_by(&self, id: &NodeId) -> Vec<&NodeId> {
        self.neighbours(id, &self.incoming)
    }

    fn uses_edges(&self) -> impl Iterator<Item = &Edge> {
        self.edges.iter().filter(|e| e.kind == EdgeKind::Uses)
    }

    /// Longest dependency depth in this repository. A cycle occupies one
    /// shared level, with one step for each additional member.
    pub fn depth(&self, id: &NodeId) -> usize {
        self.index.get(id).map_or(0, |&i| self.depths[i])
    }

    // Two iterative depth-first passes group cycles in dependency-first order.
    // The second pass sees each earlier group's final depth, even in a diamond.
    fn local_depths(&self) -> Vec<usize> {
        let n = self.nodes.len();
        let same = |i: usize, j: usize| self.nodes[i].repo == self.nodes[j].repo;
        let mut seen = vec![false; n];
        let mut order = Vec::with_capacity(n);
        let mut stack = Vec::new();
        for start in 0..n {
            stack.push((start, false));
            while let Some((i, done)) = stack.pop() {
                if done {
                    order.push(i);
                } else if !seen[i] {
                    seen[i] = true;
                    stack.push((i, true));
                    for &j in &self.incoming[i] {
                        if same(i, j) && !seen[j] {
                            stack.push((j, false));
                        }
                    }
                }
            }
        }
        let mut group = vec![usize::MAX; n];
        let mut depth = vec![0; n];
        let mut members = Vec::new();
        for root in order.into_iter().rev() {
            if group[root] != usize::MAX {
                continue;
            }
            members.clear();
            members.push(root);
            group[root] = root;
            let mut base = 0;
            let mut pos = 0;
            while pos < members.len() {
                let i = members[pos];
                pos += 1;
                for &j in &self.outgoing[i] {
                    if !same(i, j) {
                        continue;
                    }
                    if group[j] == usize::MAX {
                        group[j] = root;
                        members.push(j);
                    } else if group[j] != root {
                        base = base.max(depth[j] + 1);
                    }
                }
            }
            for &i in &members {
                depth[i] = base + members.len() - 1;
            }
        }
        depth
    }

    /// Configuration plates that name no crate.
    pub fn stray_plates(&self) -> Vec<NodeId> {
        self.stray.clone()
    }

    /// Crates whose own layer and configured layer differ: the id, the crate's, the plate's.
    pub fn plate_conflicts(&self) -> Vec<(NodeId, u8, u8)> {
        self.conflicts.clone()
    }

    /// Uses edges that depend upward: both layers known and the user sits lower.
    pub fn layer_violations(&self) -> Vec<(NodeId, NodeId)> {
        self.uses_edges()
            .filter_map(|e| {
                let (a, b) = (self.node(&e.from)?, self.node(&e.to)?);
                (a.layer? < b.layer?).then(|| (e.from.clone(), e.to.clone()))
            })
            .collect()
    }
}

fn new_node(id: NodeId, kind: &str, name: &str, repo: &str) -> Node {
    Node {
        id,
        kind: kind.to_string(),
        name: name.to_string(),
        repo: repo.to_string(),
        layer: None,
        description: None,
        attrs: BTreeMap::new(),
    }
}

/// Library targets make a component; a binary alone makes a tool.
fn derived_kind(node: &Node) -> String {
    let targets: Vec<&str> = node
        .attrs
        .get("cargo.targets")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let is_lib = targets
        .iter()
        .any(|t| LIB_TARGETS.contains(t) || *t == "proc-macro");
    if !is_lib && targets.contains(&"bin") {
        "tool".to_string()
    } else {
        "component".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_model::json;

    fn f(subject: &str, key: &str, value: Value) -> Fact {
        Fact::new(subject, key, value, "test", "t")
    }

    fn krate(repo: &str, name: &str, dir: &str, layer: Option<u8>, targets: Value) -> Vec<Fact> {
        let s = format!("crate:{repo}/{name}");
        let mut v = vec![
            f(&s, "cargo.manifest_dir", json!(dir)),
            f(&s, "cargo.targets", targets),
        ];
        if let Some(l) = layer {
            v.push(f(&s, "cargo.layer", json!(l)));
        }
        v
    }

    fn id(s: &str) -> NodeId {
        NodeId(s.to_string())
    }

    fn sample() -> Graph {
        let mut facts = Vec::new();
        facts.extend(krate("one", "low", "low", Some(1), json!(["lib"])));
        facts.extend(krate("one", "mid", "mid", None, json!(["lib"])));
        facts.extend(krate("one", "top", "top", Some(0), json!(["bin"])));
        facts.push(f("crate:one/mid", "cargo.uses", json!("crate:one/low")));
        facts.push(f("crate:one/top", "cargo.uses", json!("crate:one/mid")));
        facts.push(f("crate:one/top", "cargo.uses", json!("crate:one/low")));
        facts.extend(krate("two", "far", "far", None, json!(["lib"])));
        facts.push(f("crate:two/far", "cargo.uses_path", json!("/r/one/low")));
        let repos = [
            ("one".to_string(), PathBuf::from("/r/one")),
            ("two".to_string(), PathBuf::from("/r/two")),
        ];
        Graph::from_facts(&facts, &repos)
    }

    #[test]
    fn nodes_and_kinds() {
        let g = sample();
        assert_eq!(g.repos().len(), 2);
        assert_eq!(g.crates_in("one").len(), 3);
        assert_eq!(g.node(&id("crate:one/top")).expect("top").kind, "tool");
        assert_eq!(g.node(&id("crate:one/low")).expect("low").kind, "component");
    }

    #[test]
    fn depth_counts_the_longest_chain() {
        let g = sample();
        assert_eq!(g.depth(&id("crate:one/low")), 0);
        assert_eq!(g.depth(&id("crate:one/mid")), 1);
        assert_eq!(g.depth(&id("crate:one/top")), 2);
        assert_eq!(g.depth(&id("crate:two/far")), 0);
    }

    #[test]
    fn shared_paths_are_indexed_once_even_in_a_deep_graph() {
        let mut facts = vec![];
        for i in 0..500usize {
            let name = format!("p{i}");
            facts.extend(krate("r", &name, &name, None, json!(["lib"])));
            for j in i.saturating_sub(2)..i {
                let rel = f(
                    &format!("crate:r/p{i}"),
                    "cargo.uses",
                    json!(format!("crate:r/p{j}")),
                );
                facts.extend([rel.clone(), rel]);
            }
        }
        let g = Graph::from_facts(&facts, &[("r".into(), PathBuf::from("/r"))]);
        assert_eq!(g.depth(&id("crate:r/p499")), 499);
        assert_eq!(g.uses(&id("crate:r/p499")).len(), 2);
        assert_eq!(g.used_by(&id("crate:r/p0")).len(), 2);
        assert_eq!(g.uses_edges().count(), 997);
    }

    #[test]
    fn depth_survives_a_cycle() {
        let mut facts = krate("c", "a", "a", None, json!(["lib"]));
        facts.extend(krate("c", "b", "b", None, json!(["lib"])));
        facts.push(f("crate:c/a", "cargo.uses", json!("crate:c/b")));
        facts.push(f("crate:c/b", "cargo.uses", json!("crate:c/a")));
        let g = Graph::from_facts(&facts, &[("c".to_string(), PathBuf::from("/c"))]);
        assert_eq!(g.depth(&id("crate:c/a")), 1);
    }

    #[test]
    fn cross_repo_edge_by_path() {
        let g = sample();
        assert_eq!(g.uses(&id("crate:two/far")), [&id("crate:one/low")]);
        assert_eq!(g.used_by(&id("crate:one/low")).len(), 3);
        assert_eq!(g.depth(&id("crate:two/far")), 0);
    }

    #[test]
    fn a_longer_repository_name_keeps_its_own_crates() {
        let mut facts = krate("ex", "core", "core", Some(1), json!(["lib"]));
        facts.extend(krate("ex/in", "core", "core", None, json!(["lib"])));
        facts.push(plate("ex", "core", "plate.layer", json!(1)));
        let repos = [
            ("ex".to_string(), PathBuf::from("/a")),
            ("ex/in".to_string(), PathBuf::from("/b")),
        ];
        let g = Graph::from_facts(&facts, &repos);
        let ids = |repo: &str| -> Vec<String> {
            g.crates_in(repo).iter().map(|n| n.id.0.clone()).collect()
        };
        assert_eq!(ids("ex"), ["crate:ex/core"]);
        assert_eq!(ids("ex/in"), ["crate:ex/in/core"]);
        let inner = g.node(&id("crate:ex/in/core")).expect("inner");
        assert_eq!((inner.name.as_str(), inner.layer), ("core", None));
    }

    #[test]
    fn a_git_dependency_on_a_mapped_repository_is_an_edge() {
        let mut facts = krate("app", "top", "top", Some(1), json!(["lib"]));
        facts.push(f("crate:app/top", "cargo.third_party", json!(3)));
        for dep in ["host/o/parts#low", "host/o/parts#gone", "host/o/else#low"] {
            facts.push(f("crate:app/top", "cargo.uses_git", json!(dep)));
        }
        facts.extend(krate("parts", "low", "low", Some(2), json!(["lib"])));
        facts.extend(krate("twin", "low", "low", None, json!(["lib"])));
        facts.push(f("repo:parts", "remote.address", json!("host/o/parts")));
        let repos = ["app", "parts", "twin"].map(|r| (r.to_string(), PathBuf::from(r)));
        let (top, low) = (id("crate:app/top"), id("crate:parts/low"));

        let g = Graph::from_facts(&facts, &repos);
        assert_eq!(g.uses(&top), [&low]);
        assert_eq!(g.layer_violations(), [(top.clone(), low)]);
        let outside = |g: &Graph| g.node(&top).expect("top").attrs["cargo.third_party"].clone();
        assert_eq!(outside(&g), json!(2));

        facts.push(f("repo:twin", "remote.address", json!("host/o/parts")));
        let g = Graph::from_facts(&facts, &repos);
        assert!(g.uses(&top).is_empty(), "two homes: no guess");
        assert_eq!(outside(&g), json!(3));
    }

    #[test]
    fn upward_dependency_is_a_violation() {
        let g = sample();
        assert_eq!(
            g.layer_violations(),
            [(id("crate:one/top"), id("crate:one/low"))]
        );
    }

    fn plate(repo: &str, name: &str, key: &str, value: Value) -> Fact {
        Fact::new(&format!("crate:{repo}/{name}"), key, value, "config", "t")
    }

    fn one_repo(facts: &[Fact]) -> Graph {
        Graph::from_facts(facts, &[("c".to_string(), PathBuf::from("/c"))])
    }

    #[test]
    fn a_plate_fills_a_gap() {
        let mut facts = krate("c", "a", "a", None, json!(["lib"]));
        facts.push(plate("c", "a", "plate.layer", json!(3)));
        facts.push(plate("c", "a", "plate.kind", json!("machine")));
        let g = one_repo(&facts);
        let n = g.node(&id("crate:c/a")).expect("a");
        assert_eq!(n.layer, Some(3));
        assert_eq!(n.kind, "machine");
        assert_eq!(n.attrs.get("layer.from"), Some(&json!("config")));
        assert_eq!(n.attrs.get("kind.from"), Some(&json!("config")));
        assert!(g.plate_conflicts().is_empty());
    }

    #[test]
    fn the_crate_wins_and_the_conflict_is_listed() {
        let mut facts = krate("c", "a", "a", Some(1), json!(["lib"]));
        facts.push(f("crate:c/a", "cargo.kind", json!("tool")));
        facts.push(plate("c", "a", "plate.layer", json!(5)));
        facts.push(plate("c", "a", "plate.kind", json!("machine")));
        let g = one_repo(&facts);
        let n = g.node(&id("crate:c/a")).expect("a");
        assert_eq!((n.layer, n.kind.as_str()), (Some(1), "tool"));
        assert_eq!(n.attrs.get("layer.from"), Some(&json!("crate")));
        assert_eq!(g.plate_conflicts(), [(id("crate:c/a"), 1, 5)]);
    }

    #[test]
    fn a_matching_plate_is_no_conflict() {
        let mut facts = krate("c", "a", "a", Some(2), json!(["lib"]));
        facts.push(plate("c", "a", "plate.layer", json!(2)));
        assert!(one_repo(&facts).plate_conflicts().is_empty());
    }

    #[test]
    fn a_stray_plate_makes_no_node() {
        let mut facts = krate("c", "a", "a", None, json!(["lib"]));
        facts.push(plate("c", "ghost", "plate.layer", json!(2)));
        let g = one_repo(&facts);
        assert!(g.node(&id("crate:c/ghost")).is_none());
        assert_eq!(g.crates_in("c").len(), 1);
        assert_eq!(g.stray_plates(), [id("crate:c/ghost")]);
    }

    #[test]
    fn a_plate_can_cause_a_violation() {
        let mut facts = krate("c", "low", "low", Some(1), json!(["lib"]));
        facts.extend(krate("c", "up", "up", None, json!(["lib"])));
        facts.push(f("crate:c/low", "cargo.uses", json!("crate:c/up")));
        assert!(one_repo(&facts).layer_violations().is_empty());
        facts.push(plate("c", "up", "plate.layer", json!(4)));
        assert_eq!(
            one_repo(&facts).layer_violations(),
            [(id("crate:c/low"), id("crate:c/up"))]
        );
    }
}
