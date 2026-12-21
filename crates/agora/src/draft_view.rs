//! `agora draft view`: one view spec, answered as text for agents (gear 2).
//!
//! A spec is a list of `key=value` words. It picks crates (floors, repos, focus,
//! around), sets how the cube page shows them (colour, group, size, names, view)
//! and caps the text (tokens). The text has a header with the spec, one line per
//! crate, a `cut:` line and a `draw:` line with the command that draws the view
//! as a cube page (`agora draw --cube --view`).
//! Token counts are estimates: four characters a token.

use agora_graph::Graph;
use agora_model::{Node, NodeId};
use std::collections::{BTreeSet, HashSet};
use std::fmt;

/// The keys a spec may hold, in the order they are written back.
const KEYS: [&str; 10] = [
    "floors", "repos", "focus", "around", "colour", "group", "size", "names", "view", "tokens",
];

/// The keys that only change how the page shows the view; checked, then passed on.
const PAGE: [(&str, &[&str]); 5] = [
    ("colour", &["repo", "reach", "role", "balance", "mix"]),
    ("group", &["repo", "role"]),
    ("size", &["items", "lines"]),
    ("names", &["lid", "callouts", "off"]),
    ("view", &["iso", "front", "side", "top"]),
];

/// Why a spec cannot be answered.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum SpecError {
    /// A word is not `key=value`.
    NotAPair(String),
    /// The key is not one of [`KEYS`].
    UnknownKey(String),
    /// The key appears twice.
    Twice(String),
    /// The value does not fit the key.
    BadValue {
        key: String,
        value: String,
        expected: String,
    },
    /// `around` was given without `focus`.
    AroundAlone,
    /// No repository has this name.
    UnknownRepo(String),
    /// No crate has this name.
    UnknownCrate(String),
    /// More than one crate has this name; the ids that match.
    Ambiguous(String, Vec<String>),
    /// The budget is below the header, cut and draw lines alone.
    BudgetTooSmall { budget: usize, needed: usize },
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SpecError::NotAPair(w) => write!(f, "{w:?} is not key=value"),
            SpecError::UnknownKey(k) => {
                write!(f, "unknown key {k}: the keys are {}", KEYS.join(", "))
            }
            SpecError::Twice(k) => write!(f, "{k} is given twice"),
            SpecError::BadValue {
                key,
                value,
                expected,
            } => write!(f, "{key}={value}: {key} takes {expected}"),
            SpecError::AroundAlone => write!(f, "around needs focus"),
            SpecError::UnknownRepo(r) => write!(f, "no repository is named {r}"),
            SpecError::UnknownCrate(c) => write!(f, "no crate is named {c}"),
            SpecError::Ambiguous(c, ids) => {
                write!(f, "{c} names {}: write repo/name", ids.join(", "))
            }
            SpecError::BudgetTooSmall { budget, needed } => write!(
                f,
                "tokens={budget} is too small: the answer needs at least {needed}"
            ),
        }
    }
}

/// A parsed spec.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Spec {
    /// The lowest and highest floor, both kept.
    pub floors: Option<(u8, u8)>,
    pub repos: Vec<String>,
    pub focus: Option<String>,
    /// Steps of use, either way, from the focus.
    pub around: Option<usize>,
    /// The page keys, as given.
    pub page: Vec<(&'static str, String)>,
    pub tokens: Option<usize>,
}

impl Spec {
    /// The spec written back in key order, with or without the budget.
    pub(crate) fn text(&self, with_tokens: bool) -> String {
        let mut out: Vec<String> = Vec::new();
        for key in KEYS {
            let value = match key {
                "floors" => self.floors.map(|(a, b)| {
                    if a == b {
                        a.to_string()
                    } else {
                        format!("{a}-{b}")
                    }
                }),
                "repos" => (!self.repos.is_empty()).then(|| self.repos.join(",")),
                "focus" => self.focus.clone(),
                "around" => self.around.map(|n| n.to_string()),
                "tokens" if with_tokens => self.tokens.map(|n| n.to_string()),
                "tokens" => None,
                _ => self
                    .page
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, v)| v.clone()),
            };
            if let Some(v) = value {
                out.push(format!("{key}={v}"));
            }
        }
        out.join(" ")
    }
}

/// Reads spec words; a word may itself hold several pairs split by spaces.
pub(crate) fn parse(words: &[String]) -> Result<Spec, SpecError> {
    let mut spec = Spec::default();
    let mut seen: HashSet<String> = HashSet::new();
    for word in words.iter().flat_map(|w| w.split_whitespace()) {
        let (key, value) = word
            .split_once('=')
            .filter(|(k, v)| !k.is_empty() && !v.is_empty())
            .ok_or_else(|| SpecError::NotAPair(word.to_string()))?;
        let Some(&key) = KEYS.iter().find(|k| **k == key) else {
            return Err(SpecError::UnknownKey(key.to_string()));
        };
        if !seen.insert(key.to_string()) {
            return Err(SpecError::Twice(key.to_string()));
        }
        let bad = |expected: &str| SpecError::BadValue {
            key: key.to_string(),
            value: value.to_string(),
            expected: expected.to_string(),
        };
        match key {
            "floors" => spec.floors = Some(floors(value).ok_or_else(|| bad("a floor or a-b"))?),
            "repos" => {
                spec.repos = value.split(',').map(str::to_string).collect();
                if spec.repos.iter().any(|r| r.is_empty() || r.contains('"')) {
                    return Err(bad("names split by commas"));
                }
            }
            "focus" if value.contains('"') => return Err(bad("a crate name")),
            "focus" => spec.focus = Some(value.to_string()),
            "around" => spec.around = Some(value.parse().map_err(|_| bad("a number"))?),
            "tokens" => {
                let n: usize = value.parse().map_err(|_| bad("a number"))?;
                spec.tokens = Some(n);
            }
            _ => {
                let (_, allowed) = PAGE
                    .iter()
                    .find(|(k, _)| *k == key)
                    .expect("every key is in KEYS or PAGE");
                if !allowed.contains(&value) {
                    return Err(bad(&allowed.join(", ")));
                }
                spec.page.push((key, value.to_string()));
            }
        }
    }
    if spec.around.is_some() && spec.focus.is_none() {
        return Err(SpecError::AroundAlone);
    }
    Ok(spec)
}

fn floors(v: &str) -> Option<(u8, u8)> {
    let (a, b) = v.split_once('-').unwrap_or((v, v));
    let (a, b): (u8, u8) = (a.parse().ok()?, b.parse().ok()?);
    (a <= b).then_some((a, b))
}

/// One crate of the answer.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Row {
    pub name: String,
    pub repo: String,
    pub layer: Option<u8>,
    /// How many crates use this one, directly or not.
    pub reach: usize,
    /// What it uses: a name, or repo/name when the repository differs.
    pub uses: Vec<String>,
}

/// The crates the spec picks, in the graph's order.
pub(crate) fn pick<'g>(graph: &'g Graph, spec: &Spec) -> Result<Vec<&'g Node>, SpecError> {
    let crates: Vec<&Node> = graph.nodes().iter().filter(|n| n.id.is_crate()).collect();
    let known: BTreeSet<&str> = graph.repos().iter().map(|n| n.repo.as_str()).collect();
    if let Some(r) = spec.repos.iter().find(|r| !known.contains(r.as_str())) {
        return Err(SpecError::UnknownRepo(r.clone()));
    }
    let near: Option<HashSet<&NodeId>> = match &spec.focus {
        None => None,
        Some(f) => Some(around(graph, find(&crates, f)?, spec.around.unwrap_or(1))),
    };
    Ok(crates
        .into_iter()
        .filter(|n| {
            spec.floors
                .is_none_or(|(a, b)| n.layer.is_some_and(|l| a <= l && l <= b))
        })
        .filter(|n| spec.repos.is_empty() || spec.repos.contains(&n.repo))
        .filter(|n| near.as_ref().is_none_or(|s| s.contains(&n.id)))
        .collect())
}

/// The crates the spec picks, top floor first.
pub(crate) fn select(graph: &Graph, spec: &Spec) -> Result<Vec<Row>, SpecError> {
    let mut rows: Vec<Row> = pick(graph, spec)?
        .into_iter()
        .map(|n| Row {
            name: n.name.clone(),
            repo: n.repo.clone(),
            layer: n.layer,
            reach: reach(graph, &n.id),
            uses: graph
                .uses(&n.id)
                .into_iter()
                .filter_map(|id| graph.node(id))
                .map(|u| {
                    if u.repo == n.repo {
                        u.name.clone()
                    } else {
                        format!("{}/{}", u.repo, u.name)
                    }
                })
                .collect(),
        })
        .collect();
    rows.sort_by(|a, b| {
        b.layer
            .map(i16::from)
            .unwrap_or(-1)
            .cmp(&a.layer.map(i16::from).unwrap_or(-1))
            .then_with(|| a.repo.cmp(&b.repo))
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok(rows)
}

/// The crate a focus names: `name` or `repo/name`.
fn find<'g>(crates: &[&'g Node], focus: &str) -> Result<&'g NodeId, SpecError> {
    let hits: Vec<&Node> = crates
        .iter()
        .copied()
        .filter(|n| n.name == focus || format!("{}/{}", n.repo, n.name) == focus)
        .collect();
    match hits.as_slice() {
        [] => Err(SpecError::UnknownCrate(focus.to_string())),
        [one] => Ok(&one.id),
        many => Err(SpecError::Ambiguous(
            focus.to_string(),
            many.iter()
                .map(|n| format!("{}/{}", n.repo, n.name))
                .collect(),
        )),
    }
}

/// The crates within `steps` uses of `from`, either way, `from` included.
fn around<'g>(graph: &'g Graph, from: &'g NodeId, steps: usize) -> HashSet<&'g NodeId> {
    let mut seen: HashSet<&NodeId> = HashSet::from([from]);
    let mut edge = vec![from];
    for _ in 0..steps {
        let mut next = Vec::new();
        for id in edge {
            for n in graph.uses(id).into_iter().chain(graph.used_by(id)) {
                if seen.insert(n) {
                    next.push(n);
                }
            }
        }
        edge = next;
    }
    seen
}

/// How many crates use `id`, directly or not.
fn reach(graph: &Graph, id: &NodeId) -> usize {
    let mut seen: HashSet<&NodeId> = HashSet::new();
    let mut todo = graph.used_by(id);
    while let Some(n) = todo.pop() {
        if n != id && seen.insert(n) {
            todo.extend(graph.used_by(n));
        }
    }
    seen.len()
}

/// The estimate: four characters a token, rounded up.
pub(crate) fn tokens(text: &str) -> usize {
    text.chars().count().div_ceil(4)
}

/// The text answer. Under a budget it keeps the crates of most reach and names
/// the rest on the `cut:` line.
pub(crate) fn render(spec: &Spec, rows: &[Row]) -> Result<String, SpecError> {
    let every: Vec<usize> = (0..rows.len()).collect();
    let all = write(spec, rows, &every, "cut: nothing".to_string());
    let Some(budget) = spec.tokens else {
        return Ok(all);
    };
    let mut rank: Vec<usize> = (0..rows.len()).collect();
    rank.sort_by(|&a, &b| rows[b].reach.cmp(&rows[a].reach).then(a.cmp(&b)));
    let needed_all = whole_budget(spec, rows);
    for keep in (0..=rows.len()).rev() {
        let mut kept: Vec<usize> = rank[..keep].to_vec();
        kept.sort_unstable();
        let text = cut_answer(spec, rows, &kept, needed_all);
        if tokens(&text) <= budget {
            return Ok(text);
        }
        if keep == 0 {
            return Err(SpecError::BudgetTooSmall {
                budget,
                needed: tokens(&text),
            });
        }
    }
    unreachable!("the loop returns at keep 0")
}

/// The budget that keeps every crate. The header carries the budget, so the
/// number is found where asking for it gives back the same number.
fn whole_budget(spec: &Spec, rows: &[Row]) -> usize {
    let every: Vec<usize> = (0..rows.len()).collect();
    let mut n = 0;
    loop {
        let ask = Spec {
            tokens: Some(n),
            ..spec.clone()
        };
        let need = tokens(&write(&ask, rows, &every, "cut: nothing".to_string()));
        if need <= n {
            return n;
        }
        n = need;
    }
}

fn cut_answer(spec: &Spec, rows: &[Row], kept: &[usize], needed_all: usize) -> String {
    let left: Vec<&str> = (0..rows.len())
        .filter(|i| !kept.contains(i))
        .map(|i| rows[i].name.as_str())
        .collect();
    if left.is_empty() {
        return write(spec, rows, kept, "cut: nothing".to_string());
    }
    let named = left.iter().take(3).copied().collect::<Vec<_>>().join(", ");
    let more = match left.len() {
        n if n > 3 => format!(" and {} more", n - 3),
        _ => String::new(),
    };
    let whole = Spec {
        tokens: Some(needed_all),
        ..spec.clone()
    };
    let cut = format!(
        "cut: {} crates of less reach ({named}{more}); all of them: agora draft view \"{}\"",
        left.len(),
        whole.text(true)
    );
    write(spec, rows, kept, cut)
}

/// Writes the answer; the header's token count includes the header itself.
fn write(spec: &Spec, rows: &[Row], kept: &[usize], cut: String) -> String {
    let mut body = String::new();
    for &i in kept {
        let r = &rows[i];
        let layer = r.layer.map_or("L?".to_string(), |l| format!("L{l}"));
        let uses = if r.uses.is_empty() {
            "nothing".to_string()
        } else {
            r.uses.join(", ")
        };
        body.push_str(&format!(
            "{layer} {} [{}] reach {} uses {uses}\n",
            r.name, r.repo, r.reach
        ));
    }
    let page = spec.text(false);
    let draw = if page.is_empty() {
        "draw: agora draw --cube".to_string()
    } else {
        format!("draw: agora draw --cube --view \"{page}\"")
    };
    let shown = spec.text(true);
    let shown = if shown.is_empty() { "all" } else { &shown };
    let tail = format!("{cut}\n{draw}\n");
    let mut estimate = 0;
    loop {
        let head = format!(
            "view: {shown} · {} of {} crates · about {estimate} tokens (4 characters a token)\n",
            kept.len(),
            rows.len()
        );
        let text = format!("{head}{body}{tail}");
        let now = tokens(&text);
        if now == estimate {
            return text;
        }
        estimate = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_model::{Fact, Value, json};
    use std::path::PathBuf;

    fn words(s: &str) -> Vec<String> {
        vec![s.to_string()]
    }

    fn f(subject: &str, key: &str, value: Value) -> Fact {
        Fact::new(subject, key, value, "test", "t")
    }

    /// Repository one: top (2) uses mid (1) uses low (0); side (0) alone.
    /// Repository two: far (no floor) uses one/low.
    fn graph() -> Graph {
        let mut facts = Vec::new();
        for (repo, name, layer) in [
            ("one", "low", Some(0)),
            ("one", "mid", Some(1)),
            ("one", "top", Some(2)),
            ("one", "side", Some(0)),
            ("two", "far", None),
        ] {
            let s = format!("crate:{repo}/{name}");
            facts.push(f(&s, "cargo.manifest_dir", json!(name)));
            facts.push(f(&s, "cargo.targets", json!(["lib"])));
            if let Some(l) = layer {
                facts.push(f(&s, "cargo.layer", json!(l)));
            }
        }
        facts.push(f("crate:one/mid", "cargo.uses", json!("crate:one/low")));
        facts.push(f("crate:one/top", "cargo.uses", json!("crate:one/mid")));
        facts.push(f("crate:two/far", "cargo.uses_path", json!("/r/one/low")));
        let repos = [
            ("one".to_string(), PathBuf::from("/r/one")),
            ("two".to_string(), PathBuf::from("/r/two")),
        ];
        Graph::from_facts(&facts, &repos)
    }

    fn names(spec: &str) -> Vec<String> {
        let spec = parse(&words(spec)).expect("spec");
        select(&graph(), &spec)
            .expect("select")
            .into_iter()
            .map(|r| r.name)
            .collect()
    }

    #[test]
    fn specs_pick_the_expected_crates() {
        assert_eq!(names(""), ["top", "mid", "low", "side", "far"]);
        assert_eq!(names("floors=0"), ["low", "side"]);
        assert_eq!(names("floors=1-2"), ["top", "mid"]);
        assert_eq!(names("repos=two"), ["far"]);
        assert_eq!(names("focus=low"), ["mid", "low", "far"]);
        assert_eq!(names("focus=low around=2"), ["top", "mid", "low", "far"]);
        assert_eq!(names("focus=one/top around=0"), ["top"]);
        assert_eq!(names("focus=low repos=one floors=1-2"), ["mid"]);
    }

    #[test]
    fn reach_counts_every_user_and_uses_name_other_repositories() {
        let spec = parse(&words("focus=low")).expect("spec");
        let rows = select(&graph(), &spec).expect("select");
        let low = rows.iter().find(|r| r.name == "low").expect("low");
        assert_eq!(low.reach, 3);
        let far = rows.iter().find(|r| r.name == "far").expect("far");
        assert_eq!(far.uses, ["one/low"]);
    }

    #[test]
    fn bad_specs_are_refused() {
        let err = |s: &str| parse(&words(s)).expect_err(s);
        assert_eq!(err("colr=repo"), SpecError::UnknownKey("colr".into()));
        assert_eq!(err("floors"), SpecError::NotAPair("floors".into()));
        assert_eq!(err("floors=1 floors=2"), SpecError::Twice("floors".into()));
        assert!(matches!(err("floors=3-1"), SpecError::BadValue { .. }));
        assert!(matches!(err("colour=pink"), SpecError::BadValue { .. }));
        assert_eq!(err("around=1"), SpecError::AroundAlone);
        let g = graph();
        let sel = |s: &str| select(&g, &parse(&words(s)).expect("spec")).expect_err(s);
        assert_eq!(sel("repos=three"), SpecError::UnknownRepo("three".into()));
        assert_eq!(sel("focus=nope"), SpecError::UnknownCrate("nope".into()));
    }

    #[test]
    fn the_spec_is_written_back_in_key_order() {
        let spec = parse(&[
            "tokens=900 view=top".to_string(),
            "repos=one,two floors=2-2".to_string(),
        ])
        .expect("spec");
        assert_eq!(
            spec.text(true),
            "floors=2 repos=one,two view=top tokens=900"
        );
        assert_eq!(spec.text(false), "floors=2 repos=one,two view=top");
    }

    #[test]
    fn a_budget_keeps_the_most_reach_and_names_the_cut() {
        let g = graph();
        let whole = render(
            &parse(&[]).expect("spec"),
            &select(&g, &Spec::default()).expect("all"),
        )
        .expect("render");
        assert!(whole.contains("\ncut: nothing\n"));
        let full = tokens(&whole);
        let budget = full - 8;
        let spec = parse(&words(&format!("tokens={budget}"))).expect("spec");
        let text = render(&spec, &select(&g, &spec).expect("select")).expect("render");
        assert!(tokens(&text) <= budget, "{text}");
        assert!(text.contains("L0 low"), "low has the most reach: {text}");
        assert!(text.contains("cut: "), "{text}");
        let cut = text.lines().find(|l| l.starts_with("cut: ")).expect("cut");
        let asked = cut.split('"').nth(1).expect("the spec that asks for all");
        let spec = parse(&words(asked)).expect("spec");
        let again = render(&spec, &select(&g, &spec).expect("select")).expect("render");
        assert!(again.contains("\ncut: nothing\n"), "{again}");
        let head = text.lines().next().expect("header");
        assert!(
            head.contains(&format!("about {} tokens", tokens(&text))),
            "{head}"
        );
    }

    #[test]
    fn a_budget_below_the_frame_is_refused() {
        let spec = parse(&words("tokens=3")).expect("spec");
        let err = render(&spec, &select(&graph(), &spec).expect("select")).expect_err("small");
        assert!(matches!(err, SpecError::BudgetTooSmall { budget: 3, .. }));
    }

    #[test]
    fn the_draw_line_carries_the_page_keys_but_not_the_budget() {
        let spec = parse(&words("floors=0 colour=reach tokens=500")).expect("spec");
        let text = render(&spec, &select(&graph(), &spec).expect("select")).expect("render");
        assert!(text.ends_with("draw: agora draw --cube --view \"floors=0 colour=reach\"\n"));
    }
}
