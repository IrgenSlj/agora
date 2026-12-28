//! Small text helpers: escaping, slugs, wrapping and counts.

use agora_graph::Graph;
use agora_model::{Node, NodeId};
use std::collections::{BTreeMap, BTreeSet};

/// Text safe inside HTML text and quoted attributes.
pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Lower-case letters and digits, with single hyphens between runs of anything else.
pub fn slugify(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() { "x".to_string() } else { out }
}

/// One slug per crate, made of `[a-z0-9-]`, never the same for two crates.
pub fn slugs(nodes: &[&Node]) -> BTreeMap<NodeId, String> {
    let mut taken: BTreeSet<String> = BTreeSet::new();
    let mut out = BTreeMap::new();
    for n in nodes {
        let base = slugify(&format!("{} {}", n.repo, n.name));
        let mut slug = base.clone();
        let mut k = 2;
        while taken.contains(&slug) {
            slug = format!("{base}-{k}");
            k += 1;
        }
        taken.insert(slug.clone());
        out.insert(n.id.clone(), slug);
    }
    out
}

/// A count and the noun that agrees with it.
pub fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Cuts the text to at most `max` characters, ending in an ellipsis when it was cut.
pub fn shorten(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let keep: String = s.chars().take(max.saturating_sub(1)).collect();
    format!("{keep}…")
}

/// Wraps text on spaces into lines of at most `max` characters.
pub fn wrap(s: &str, max: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        let word = shorten(word, max);
        if cur.is_empty() {
            cur = word;
        } else if cur.chars().count() + 1 + word.chars().count() <= max {
            cur.push(' ');
            cur.push_str(&word);
        } else {
            lines.push(std::mem::replace(&mut cur, word));
        }
    }
    if !cur.is_empty() || lines.is_empty() {
        lines.push(cur);
    }
    lines
}

/// The colour slot of a repository among those that hold crates, by name: the same one on every
/// page, whatever order a page or a configuration puts them in. Without crates it is slot 4, grey.
pub(crate) fn slot<'a>(repo: &str, with_crates: impl Iterator<Item = &'a str>) -> usize {
    let names: BTreeSet<&str> = with_crates.collect();
    names.iter().position(|n| *n == repo).map_or(4, |k| k % 4)
}

/// [`slot`] for a repository of the graph.
pub(crate) fn slot_in(graph: &Graph, repo: &str) -> usize {
    let crates = graph.nodes().iter().filter(|n| n.id.is_crate());
    slot(repo, crates.map(|n| n.repo.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(repo: &str, name: &str) -> Node {
        Node {
            id: NodeId(format!("crate:{repo}/{name}")),
            kind: "component".into(),
            name: name.into(),
            repo: repo.into(),
            layer: None,
            description: None,
            attrs: BTreeMap::new(),
        }
    }

    #[test]
    fn a_repository_keeps_its_colour_in_any_order() {
        let one = ["b", "a", "c", "b"];
        let two = ["c", "a", "b"];
        for name in ["a", "b", "c"] {
            assert_eq!(slot(name, one.into_iter()), slot(name, two.into_iter()));
        }
        assert_eq!(slot("a", one.into_iter()), 0);
        assert_eq!(slot("empty", one.into_iter()), 4);
    }

    #[test]
    fn escapes_the_five_characters() {
        assert_eq!(esc("<script>&\"'"), "&lt;script&gt;&amp;&quot;&#39;");
    }

    #[test]
    fn slugs_use_only_safe_characters_and_never_clash() {
        let list = [
            node("a", "My Crate!"),
            node("a", "my-crate"),
            node("a", "my_crate"),
            node("b", "<script>"),
            node("c", "---"),
        ];
        let refs: Vec<&Node> = list.iter().collect();
        let s = slugs(&refs);
        let all: Vec<&String> = refs.iter().map(|n| &s[&n.id]).collect();
        assert_eq!(all[0], "a-my-crate");
        assert_eq!(all[1], "a-my-crate-2");
        assert_eq!(all[2], "a-my-crate-3");
        assert_eq!(all[3], "b-script");
        assert_eq!(all[4], "c");
        for slug in &all {
            assert!(!slug.is_empty());
            assert!(
                slug.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            );
        }
        let unique: BTreeSet<&&String> = all.iter().collect();
        assert_eq!(unique.len(), all.len());
    }

    #[test]
    fn shortening_and_wrapping_keep_lines_in_bounds() {
        assert_eq!(shorten("abcdef", 4), "abc…");
        assert_eq!(shorten("abcd", 4), "abcd");
        assert_eq!(
            wrap("Control, surface, render", 12),
            ["Control,", "surface,", "render"]
        );
        assert_eq!(wrap("", 5), [""]);
        assert_eq!(plural(1, "crate", "crates"), "1 crate");
        assert_eq!(plural(3, "crate", "crates"), "3 crates");
    }
}
