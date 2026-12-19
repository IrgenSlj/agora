//! The matrix screen: crates in layer order on both axes, one character per use.

use super::{Line, Style, Tone, cell, cut_right, footer, heading, len, pack, paint_line, plural};
use agora_graph::Graph;
use agora_layout::{Mark, Matrix};
use agora_model::NodeId;
use std::collections::BTreeMap;

/// Columns a name keeps at least before it moves to a numbered list under the grid.
const MIN_NAME: usize = 12;

/// The matrix screen. Row crates use column crates; layers rise down the page, so a use
/// that keeps the layer rule lands below the diagonal and one that breaks it above.
/// When every crate does not fit the width, one matrix of repositories comes first,
/// then one matrix per repository.
pub fn render_matrix(graph: &Graph, style: &Style) -> String {
    let all = Matrix::crates(graph, None);
    let note = "rows use columns; a mark above the diagonal points up a layer";
    let mut out = heading(style, "MATRIX", Tone::Bright, note);
    if all.order.is_empty() {
        out.push_str(&style.paint(Tone::Muted, "no crates\n"));
        return out;
    }
    if label_room(&all, true, style.width) >= MIN_NAME {
        out.push('\n');
        out.push_str(&block(graph, &all, true, style));
    } else {
        let repos = Matrix::repos(graph);
        out.push('\n');
        out.push_str(&heading(
            style,
            "REPOSITORIES",
            Tone::Bright,
            "a mark where a crate of the row uses one of the column",
        ));
        out.push_str(&block(graph, &repos, false, style));
        for id in &repos.order {
            let Some(repo) = graph.node(id) else { continue };
            let m = Matrix::crates(graph, Some(&repo.name));
            out.push('\n');
            let count = plural(m.order.len(), "crate", "crates");
            out.push_str(&heading(style, &repo.name, Tone::Bright, &count));
            out.push_str(&block(graph, &m, true, style));
        }
    }
    let violations = graph.layer_violations();
    if !violations.is_empty() {
        out.push('\n');
        out.push_str(&heading(style, "UPWARD USES", Tone::Alert, ""));
        for (a, b) in &violations {
            let describe = |id: &NodeId| {
                graph.node(id).map_or(id.0.clone(), |c| {
                    let layer = c.layer.map_or(String::new(), |l| format!(" (L{l})"));
                    format!("{}{layer}", c.name)
                })
            };
            let line = format!("{} {} {}", describe(a), style.arrow(), describe(b));
            out.push_str(&style.paint(Tone::Alert, &line));
            out.push('\n');
        }
    }
    let up = all.upward();
    out.push('\n');
    out.push_str(&footer(
        style,
        &[
            ("CRATES", all.order.len().to_string(), Tone::Bright),
            ("USES", all.marks.len().to_string(), Tone::Bright),
            (
                "UPWARD",
                up.to_string(),
                if up > 0 { Tone::Alert } else { Tone::Bright },
            ),
        ],
    ));
    out
}

/// Columns left for a name: the width less the layer tag, the number, the gaps and the grid.
fn label_room(m: &Matrix, tags: bool, width: usize) -> usize {
    let n = m.order.len();
    let tag_w = if tags { 3 } else { 0 };
    width.saturating_sub(tag_w + digits(n) + 2 + n)
}

fn digits(n: usize) -> usize {
    n.to_string().len()
}

/// One matrix: the numbered column heads, then a row per entry. When names do not fit
/// beside the grid, they follow it as a numbered list.
fn block(graph: &Graph, m: &Matrix, tags: bool, style: &Style) -> String {
    let n = m.order.len();
    let d = digits(n);
    let names = display_names(graph, &m.order);
    let room = label_room(m, tags, style.width);
    let inline = room >= MIN_NAME.min(names.iter().map(|s| len(s)).max().unwrap_or(0));
    let name_w = if inline {
        names.iter().map(|s| len(s)).max().unwrap_or(0).min(room)
    } else {
        0
    };
    let tag_w = if tags { 3 } else { 0 };
    let label_w = tag_w + d + if inline { 1 + name_w } else { 0 };

    let mut out = String::new();
    // Column heads: each number stands upright, its last digit on the last line.
    for row in 0..d {
        let mut line: Line = vec![cell(&" ".repeat(label_w + 1), Tone::Muted)];
        let heads: String = (1..=n)
            .map(|j| {
                let s = format!("{j:>d$}");
                s.chars().nth(row).unwrap_or(' ')
            })
            .collect();
        line.push(cell(&heads, Tone::Muted));
        out.push_str(paint_line(style, &line, 0).trim_end());
        out.push('\n');
    }
    for (i, full) in names.iter().enumerate() {
        let mut line: Line = Vec::new();
        if tags {
            let first = i == 0 || m.layers[i] != m.layers[i - 1];
            let (tag, tone) = match m.layers[i] {
                _ if !first => ("  ".to_string(), Tone::Muted),
                Some(l) => (format!("L{l}"), Tone::Bright),
                None => ("--".to_string(), Tone::Amber),
            };
            line.push(cell(&format!("{tag} "), tone));
        }
        line.push(cell(&format!("{:>d$}", i + 1), Tone::Muted));
        let breaks = (0..n).any(|j| m.marks.get(&(i, j)) == Some(&Mark::Up));
        if inline {
            let name = cut_right(full, name_w, style.ascii);
            let tone = if breaks { Tone::Alert } else { Tone::Normal };
            line.push(cell(" ", Tone::Muted));
            line.push(cell(&format!("{name:<name_w$}"), tone));
        }
        line.push(cell(" ", Tone::Muted));
        for j in 0..n {
            line.push(mark_cell(m, tags, i, j, style.ascii));
        }
        while line.last().is_some_and(|c| c.0 == " ") {
            line.pop();
        }
        out.push_str(&paint_line(style, &line, 0));
        out.push('\n');
    }
    if !inline {
        let entries: Vec<(String, String)> = names
            .iter()
            .enumerate()
            .map(|(i, name)| (format!("{:>d$}", i + 1), name.clone()))
            .collect();
        for line in pack(&entries, style.width) {
            out.push_str(&paint_line(style, &line, 0));
            out.push('\n');
        }
    }
    let up = m.upward();
    if up > 0 {
        let line = format!("{} above the diagonal", plural(up, "use", "uses"));
        out.push_str(&style.paint(Tone::Alert, &line));
        out.push('\n');
    }
    out
}

/// The character for one cell: the diagonal, a use, a dot inside a layer, or a space.
fn mark_cell(m: &Matrix, tags: bool, i: usize, j: usize, ascii: bool) -> super::Cell {
    let pick = |unicode: &str, plain: &str| if ascii { plain } else { unicode }.to_string();
    let (text, tone) = match m.marks.get(&(i, j)) {
        _ if i == j => (pick("╲", "\\"), Tone::Dim),
        Some(Mark::Down) => (pick("●", "*"), Tone::Normal),
        Some(Mark::Open) => (pick("○", "o"), Tone::Amber),
        Some(Mark::Up) => (pick("▲", "^"), Tone::Alert),
        None if tags && m.layers[i] == m.layers[j] => (pick("·", "."), Tone::Dim),
        None => (" ".to_string(), Tone::Dim),
    };
    super::Cell(text, tone)
}

/// Each entry's name; a crate whose name another crate here shares keeps its repository.
fn display_names(graph: &Graph, order: &[NodeId]) -> Vec<String> {
    let nodes: Vec<_> = order.iter().filter_map(|id| graph.node(id)).collect();
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for node in &nodes {
        *seen.entry(node.name.as_str()).or_insert(0) += 1;
    }
    nodes
        .iter()
        .map(|node| {
            if seen[node.name.as_str()] > 1 && node.kind != "repo" {
                format!("{}/{}", node.repo, node.name)
            } else {
                node.name.clone()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{golden, graph, style};

    #[test]
    fn matrix_goldens() {
        golden("matrix.txt", &render_matrix(&graph(), &style()));
        let ascii = Style {
            ascii: true,
            ..style()
        };
        golden("matrix_ascii.txt", &render_matrix(&graph(), &ascii));
        let narrow = Style {
            width: 24,
            ..style()
        };
        golden("matrix_split.txt", &render_matrix(&graph(), &narrow));
    }

    #[test]
    fn the_upward_use_sits_above_the_diagonal() {
        let plain = Style {
            ascii: true,
            ..style()
        };
        let out = render_matrix(&graph(), &plain);
        let row = out
            .lines()
            .find(|l| l.contains("inverted") && l.contains('^'))
            .expect("the inverted row carries an upward mark");
        assert!(row.find('^') > row.find('\\'), "{row}");
    }

    #[test]
    fn names_that_clash_keep_their_repository() {
        use agora_model::{Fact, json};
        use std::path::PathBuf;
        let f = |s: &str| Fact::new(s, "cargo.targets", json!(["lib"]), "t", "t");
        let facts = [f("crate:a/core"), f("crate:b/core"), f("crate:b/solo")];
        let repos = [
            ("a".to_string(), PathBuf::from("/a")),
            ("b".to_string(), PathBuf::from("/b")),
        ];
        let g = Graph::from_facts(&facts, &repos);
        let m = Matrix::crates(&g, None);
        assert_eq!(display_names(&g, &m.order), ["a/core", "b/core", "solo"]);
    }
}
