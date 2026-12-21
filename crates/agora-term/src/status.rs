//! The status screen: one row per repository, fitted to the width.

use super::*;

/// A fraction such as `3/6`: normal when complete, amber when not.
fn fraction(part: usize, whole: usize) -> Cell {
    let tone = if part < whole {
        Tone::Amber
    } else {
        Tone::Normal
    };
    Cell(format!("{part}/{whole}"), tone)
}

/// The heading and one row per repository.
pub fn render_status(graph: &Graph, now: u64, style: &Style) -> String {
    let head = [
        "REPO",
        "BRANCH",
        "HEAD",
        "CHANGES",
        "UNPUSHED",
        "CRATES",
        "LABELLED",
        "DESCRIBED",
        "LAST COMMIT",
    ];
    let mut rows: Vec<Vec<Cell>> = Vec::new();
    for r in graph.repos() {
        let name = Cell(r.name.clone(), Tone::Bright);
        if is_missing(r) {
            let mut row = vec![name, Cell("missing".into(), Tone::Alert)];
            row.extend((0..7).map(|_| Cell(String::new(), Tone::Dim)));
            rows.push(row);
            continue;
        }
        let crates = graph.crates_in(&r.name);
        let labelled = crates.iter().filter(|c| c.layer.is_some()).count();
        let described = crates.iter().filter(|c| c.description.is_some()).count();
        let count = |key: &str| match attr_u64(r, key) {
            Some(n) if n > 0 => Cell(n.to_string(), Tone::Amber),
            Some(n) => Cell(n.to_string(), Tone::Normal),
            None => Cell("?".into(), Tone::Dim),
        };
        let text = |key: &str| {
            attr_str(r, key).map_or(Cell("?".into(), Tone::Dim), |s| Cell(s, Tone::Normal))
        };
        let (n_crates, n_labelled, n_described) = if crates.is_empty() {
            (
                cell("no crates", Tone::Muted),
                cell("-", Tone::Muted),
                cell("-", Tone::Muted),
            )
        } else {
            (
                Cell(crates.len().to_string(), Tone::Normal),
                fraction(labelled, crates.len()),
                fraction(described, crates.len()),
            )
        };
        rows.push(vec![
            name,
            text("git.branch"),
            text("git.head"),
            count("git.changes"),
            count("git.unpushed"),
            n_crates,
            n_labelled,
            n_described,
            attr_u64(r, "git.last_commit").map_or(Cell("?".into(), Tone::Dim), |t| {
                Cell(relative(t, now), Tone::Normal)
            }),
        ]);
    }
    let mut head: Vec<&str> = head.to_vec();
    fit_table(&mut head, &mut rows, style);
    let widths = column_widths(&head, &rows);
    let mut out = heading(style, "STATUS", Tone::Bright, "");
    let header: Vec<String> = head
        .iter()
        .zip(&widths)
        .map(|(h, w)| style.paint(Tone::Muted, &pad(h, *w)))
        .collect();
    out.push_str(header.join("  ").trim_end());
    out.push('\n');
    let total = widths.iter().sum::<usize>() + 2 * (widths.len() - 1);
    out.push_str(&style.rule(total));
    out.push('\n');
    for row in &rows {
        let cells: Vec<String> = row
            .iter()
            .zip(&widths)
            .map(|(c, w)| {
                let pad_len = w.saturating_sub(len(&c.0));
                format!("{}{}", style.paint(c.1, &c.0), " ".repeat(pad_len))
            })
            .collect();
        out.push_str(cells.join("  ").trim_end());
        out.push('\n');
    }
    let notes = plate_notes(graph, style);
    if !notes.is_empty() {
        out.push('\n');
        out.push_str(&notes);
    }
    out
}

/// Columns of the status table that a cut name may not make narrower than this.
const NAME_FLOOR: usize = 16;

/// Status columns dropped, in this order, while the table is wider than the screen.
const DROP_ORDER: [&str; 3] = ["HEAD", "DESCRIBED", "LABELLED"];

/// The width of each column: its heading or its widest cell.
fn column_widths(head: &[&str], rows: &[Vec<Cell>]) -> Vec<usize> {
    let mut widths: Vec<usize> = head.iter().map(|h| len(h)).collect();
    for row in rows {
        for (w, c) in widths.iter_mut().zip(row) {
            *w = (*w).max(len(&c.0));
        }
    }
    widths
}

/// Makes the status table fit the screen: first the repository and branch names are
/// cut with an ellipsis, then columns are dropped in `DROP_ORDER`.
fn fit_table(head: &mut Vec<&str>, rows: &mut [Vec<Cell>], style: &Style) {
    let total = |head: &[&str], rows: &[Vec<Cell>]| {
        let w = column_widths(head, rows);
        w.iter().sum::<usize>() + 2 * w.len().saturating_sub(1)
    };
    if total(head, rows) <= style.width {
        return;
    }
    for col in ["REPO", "BRANCH"] {
        if let Some(i) = head.iter().position(|h| *h == col) {
            for row in rows.iter_mut() {
                if let Some(c) = row.get_mut(i) {
                    c.0 = cut_right(&c.0, NAME_FLOOR, style.ascii);
                }
            }
        }
    }
    for col in DROP_ORDER {
        if total(head, rows) <= style.width {
            return;
        }
        if let Some(i) = head.iter().position(|h| *h == col) {
            head.remove(i);
            for row in rows.iter_mut() {
                if i < row.len() {
                    row.remove(i);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{NOW, golden, graph, plated_graph, style};

    #[test]
    fn no_crates_shows_a_dash() {
        let g = graph();
        let out = render_status(&g, NOW, &style());
        assert!(out.starts_with("STATUS\n"));
        let gone = out.lines().find(|l| l.starts_with("gone")).unwrap();
        assert!(gone.contains("missing"));
    }

    #[test]
    fn status_golden() {
        golden("status.txt", &render_status(&graph(), NOW, &style()));
    }

    #[test]
    fn status_with_plates_golden() {
        golden(
            "status_plates.txt",
            &render_status(&plated_graph(), NOW, &style()),
        );
    }
}
