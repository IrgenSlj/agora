//! The rules over Markdown pages.

use super::Place;
use agora_source::health::{Page, Tree};
use std::collections::{BTreeMap, BTreeSet};

/// The lines of a page outside its fenced blocks, counted from 1.
fn prose(text: &str) -> impl Iterator<Item = (u32, &str)> {
    let mut fenced = false;
    (1..).zip(text.lines()).filter(move |(_, line)| {
        let fence = line.trim_start().starts_with("```");
        fenced ^= fence;
        !fenced && !fence
    })
}

fn heading(line: &str) -> Option<&str> {
    let title = line.trim_start_matches('#');
    let depth = line.len() - title.len();
    (1..=6).contains(&depth).then_some(())?;
    title.strip_prefix(' ').map(str::trim)
}

/// The anchors of a page as GitHub makes them: a second heading of the same words gets `-1`.
fn anchors(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (_, line) in prose(text) {
        let Some(title) = heading(line) else { continue };
        let base = slug(title);
        let mut anchor = base.clone();
        let mut again = 0;
        while !out.insert(anchor.clone()) {
            again += 1;
            anchor = format!("{base}-{again}");
        }
    }
    out
}

fn slug(title: &str) -> String {
    // A link in a heading counts by its words.
    let mut words = String::new();
    let mut rest = title;
    while let Some(at) = rest.find("](") {
        words.push_str(&rest[..at]);
        rest = rest[at..].find(')').map_or("", |end| &rest[at + end + 1..]);
    }
    words.push_str(rest);
    let kept = words.to_lowercase();
    kept.chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' '))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

/// The targets of the inline links in a line, without what stands in code marks.
fn links(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for plain in line.split('`').step_by(2) {
        let mut rest = plain;
        while let Some(at) = rest.find("](") {
            rest = &rest[at + 2..];
            let end = rest.find([')', ' ']).unwrap_or(rest.len());
            out.push(&rest[..end]);
        }
    }
    // A link around code marks is cut in two by them: `[`a`](b)`.
    let cut = line.match_indices("`](").map(|(at, _)| {
        let target = &line[at + 3..];
        &target[..target.find([')', ' ']).unwrap_or(target.len())]
    });
    out.extend(cut.filter(|t| !t.contains('`')));
    out.sort_unstable();
    out.dedup();
    out
}

/// `target` seen from the folder of `page`, as a path from the root; none above the root.
fn resolve(page: &str, target: &str) -> Option<String> {
    let folder = page.rsplit_once('/').map_or("", |(folder, _)| folder);
    let from = if target.starts_with('/') { "" } else { folder };
    let mut parts: Vec<&str> = Vec::new();
    for part in from.split('/').chain(target.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// Relative links whose file is not tracked or whose heading is not there.
pub(super) fn broken_links(tree: &Tree) -> Vec<Place> {
    let headings: BTreeMap<&str, BTreeSet<String>> = tree
        .docs
        .iter()
        .map(|page| (&*page.path, anchors(&page.text)))
        .collect();
    let there = |path: &str| {
        let inside = format!("{path}/");
        let next = tree.paths.range(inside.clone()..).next();
        path.is_empty() || tree.paths.contains(path) || next.is_some_and(|p| p.starts_with(&inside))
    };
    let broken = |page: &Page, link: &str| {
        let (path, anchor) = link.split_once('#').unwrap_or((link, ""));
        let path = path.split('?').next().unwrap_or("").replace("%20", " ");
        let target = if path.is_empty() {
            Some(page.path.clone())
        } else {
            resolve(&page.path, &path)
        };
        // One above the root is a page of the host, such as `../../issues`.
        let Some(target) = target else { return false };
        if !there(&target) {
            return true;
        }
        let known = headings.get(&*target);
        !anchor.is_empty() && known.is_some_and(|all| !all.contains(anchor))
    };
    let mut out = Vec::new();
    for page in &tree.docs {
        for (line, text) in prose(&page.text) {
            for link in links(text) {
                let scheme = link.split_once(':').is_some_and(|(s, _)| {
                    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric())
                });
                if !link.is_empty() && !scheme && broken(page, link) {
                    out.push(Place {
                        path: page.path.clone(),
                        line,
                        what: link.to_string(),
                    });
                }
            }
        }
    }
    out
}

/// Steps of the root `PLAN.md` that do not say when they are done: rows with an empty cell under
/// "Done when", and numbered bold steps without the words, where the plan uses them at all.
pub(super) fn no_done_when(tree: &Tree) -> Vec<Place> {
    let Some(plan) = tree.docs.iter().find(|page| page.path == "PLAN.md") else {
        return Vec::new();
    };
    let says = |text: &str| text.to_lowercase().contains("done when");
    let mut out = Vec::new();
    let mut place = |line, what: &str| {
        out.push(Place {
            path: plan.path.clone(),
            line,
            what: what.trim_matches([' ', '*', '.']).to_string(),
        });
    };
    let cells = |line: &str| -> Option<Vec<String>> {
        let inner = line.trim().strip_prefix('|')?.trim_end_matches('|');
        Some(inner.split('|').map(|c| c.trim().to_string()).collect())
    };
    let mut column = None;
    // The numbered steps under this heading, each with its words on one line, and the lists before.
    let mut steps: Vec<(u32, String, String)> = Vec::new();
    let mut lists: Vec<Vec<(u32, String, String)>> = Vec::new();
    for (line, text) in prose(&plan.text) {
        match cells(text) {
            Some(row) if column.is_none() => {
                column = Some(row.iter().position(|c| says(c)));
            }
            Some(row) => {
                if let Some(Some(at)) = column
                    && row.get(at).is_none_or(String::is_empty)
                {
                    place(line, row.first().map_or("", String::as_str));
                }
            }
            None => column = None,
        }
        if heading(text).is_some() {
            lists.push(std::mem::take(&mut steps));
        }
        let number = text
            .split_once(". **")
            .filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
        if let Some((_, name)) = number {
            let name = name.split("**").next().unwrap_or(name);
            steps.push((line, name.to_string(), text.to_string()));
        } else if let Some(step) = steps.last_mut() {
            step.2.push(' ');
            step.2.push_str(text.trim());
        }
    }
    lists.push(steps);
    for list in lists.iter().filter(|list| list.iter().any(|s| says(&s.2))) {
        for (line, name, _) in list.iter().filter(|s| !says(&s.2)) {
            place(*line, name);
        }
    }
    out.sort_by_key(|p| p.line);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(docs: &[(&str, &str)], others: &[&str]) -> Tree {
        let page = |&(path, text): &(&str, &str)| Page {
            path: path.into(),
            text: text.into(),
        };
        let paths = docs.iter().map(|(path, _)| path).chain(others);
        Tree {
            paths: paths.map(|p| p.to_string()).collect(),
            docs: docs.iter().map(page).collect(),
            ..Tree::default()
        }
    }

    #[test]
    fn a_link_is_broken_without_its_file_or_its_heading() {
        let text = "[a](docs/b.md) [b](docs/b.md#two-words-1) [c](#here) [d](docs) [`e`](src/x.rs)\n\
                    # Here\n[w](https://x.y/z) [m](mailto:a) [up](../../issues) `[no](code.md)`\n\
                    ```\n[no](block.md)\n```\n[1](gone.md) [2](docs/b.md#three) [`3`](lost.rs)\n";
        let b = "## Two *words*\n## Two words\n[back](../README.md#here) [up](x.md)\n";
        let t = tree(&[("README.md", text), ("docs/b.md", b)], &["src/x.rs"]);
        let got = broken_links(&t);
        let got: Vec<(&str, u32, &str)> =
            got.iter().map(|p| (&*p.path, p.line, &*p.what)).collect();
        let want = [
            ("README.md", 7, "docs/b.md#three"),
            ("README.md", 7, "gone.md"),
            ("README.md", 7, "lost.rs"),
            ("docs/b.md", 3, "x.md"),
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn a_plan_step_without_its_end_is_named_where_others_have_one() {
        let plan = "| Step | Done when |\n| --- | --- |\n| **A1** | it runs |\n| **A2** | |\n\n\
                    1. **One.** Do it. *Done\n   when* it runs.\n2. **Two.** Do it.\n   *Done when* \
                    done.\n3. **Three.** Do more.\n\n## Ideas\n1. **Four.** Some day.\n";
        let got = no_done_when(&tree(&[("PLAN.md", plan)], &[]));
        let got: Vec<(u32, &str)> = got.iter().map(|p| (p.line, &*p.what)).collect();
        assert_eq!(got, [(4, "A2"), (10, "Three")]);
    }
}
