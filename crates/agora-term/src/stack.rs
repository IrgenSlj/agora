//! The map screen: the stack as a grid, layers down and repositories across.

use super::*;

/// What the map needs to draw its grid.
struct Grid<'a> {
    style: &'a Style,
    label_w: usize,
    col_w: usize,
    columns: usize,
}

impl Grid<'_> {
    fn rule(&self) -> String {
        let cross = if self.style.ascii { "+" } else { "┼" };
        let seg = |w: usize| self.style.rule_char().to_string().repeat(w);
        let mut s = seg(self.label_w);
        for _ in 0..self.columns {
            s.push_str(&format!("{}{cross}{}{}", seg(1), seg(1), seg(self.col_w)));
        }
        self.style.paint(Tone::Dim, &s) + "\n"
    }

    /// One band: the label lines and the cells, as tall as the tallest of them.
    fn band(&self, label: &[Line], cells: &[Vec<Line>]) -> String {
        let height = cells
            .iter()
            .map(Vec::len)
            .chain([label.len()])
            .max()
            .unwrap_or(1)
            .max(1);
        let none: Line = Vec::new();
        let mut out = String::new();
        for i in 0..height {
            out.push_str(&paint_line(
                self.style,
                label.get(i).unwrap_or(&none),
                self.label_w,
            ));
            for c in cells {
                out.push_str(
                    &self
                        .style
                        .paint(Tone::Dim, &format!(" {} ", self.style.bar())),
                );
                out.push_str(&paint_line(
                    self.style,
                    c.get(i).unwrap_or(&none),
                    self.col_w,
                ));
            }
            out.push('\n');
        }
        out
    }

    /// A row label such as `L5` over the wrapped name.
    fn label(&self, id: &str, id_tone: Tone, name: &str) -> Vec<Line> {
        let lead = len(id) + 1;
        wrap_words(name, self.label_w.saturating_sub(lead).max(4))
            .into_iter()
            .enumerate()
            .map(|(i, w)| {
                if i == 0 {
                    vec![
                        cell(id, id_tone),
                        cell(" ", Tone::Normal),
                        cell(&w, Tone::Muted),
                    ]
                } else {
                    vec![cell(&" ".repeat(lead), Tone::Normal), cell(&w, Tone::Muted)]
                }
            })
            .collect()
    }
}

/// The stack as a grid: layers down, repositories across.
pub fn render_map(graph: &Graph, layout: &StackLayout, vocab: &Vocab, style: &Style) -> String {
    let t = totals(graph);
    let n = layout.columns.len().max(1);
    let label_w = 16;
    let col_w = (style.width.saturating_sub(label_w) / n)
        .saturating_sub(3)
        .max(6);
    let grid = Grid {
        style,
        label_w,
        col_w,
        columns: layout.columns.len(),
    };
    let glyph = |kind: &str| -> String {
        vocab.kind(kind).map_or("?".to_string(), |k| {
            if style.ascii {
                k.ascii.clone()
            } else {
                k.glyph.clone()
            }
        })
    };
    let prefix_of = |col: usize| layout.prefixes.get(col).and_then(Option::as_ref);
    // The cell for one column: crate names without the shared prefix, packed.
    let cell_lines = |col: usize, ids: &[NodeId]| -> Vec<Line> {
        let entries: Vec<(String, String)> = ids
            .iter()
            .filter_map(|id| graph.node(id))
            .map(|c| {
                let name = prefix_of(col)
                    .and_then(|p| c.name.strip_prefix(p.as_str()))
                    .filter(|rest| !rest.is_empty())
                    .unwrap_or(&c.name);
                (glyph(&c.kind), name.to_string())
            })
            .collect();
        pack(&entries, col_w)
    };

    let mut out = String::new();
    out.push_str(&heading(
        style,
        "STACK MAP",
        Tone::Bright,
        "parts placed by layer, one column per repository",
    ));
    out.push('\n');
    out.push_str(&heading(
        style,
        "ON LAYERS",
        Tone::Bright,
        "from each crate's plate or the configuration",
    ));

    // Column heads: the repository, then its shared prefix.
    let heads: Vec<Vec<Line>> = layout
        .columns
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let mut lines: Vec<Line> = chunks(name, col_w)
                .into_iter()
                .map(|c| vec![cell(&c, Tone::Bright)])
                .collect();
            let has_crates = !graph.crates_in(name).is_empty();
            let note = match prefix_of(i) {
                Some(p) => p.clone(),
                None if !has_crates => "git only".to_string(),
                None => String::new(),
            };
            if !note.is_empty() {
                lines.extend(
                    chunks(&note, col_w)
                        .into_iter()
                        .map(|c| vec![cell(&c, Tone::Muted)]),
                );
            }
            lines
        })
        .collect();
    out.push_str(&grid.band(&[vec![cell("layer", Tone::Muted)]], &heads));
    out.push_str(&grid.rule());
    for layer in (0..=7u8).rev() {
        let row = layout.layered.iter().find(|r| r.layer == layer);
        let cells: Vec<Vec<Line>> = (0..layout.columns.len())
            .map(|col| row.map_or(Vec::new(), |r| cell_lines(col, &r.cells[col])))
            .collect();
        let name = vocab.layer(layer).map_or("", |l| l.name.as_str());
        out.push_str(&grid.band(
            &grid.label(&format!("L{layer}"), Tone::Bright, name),
            &cells,
        ));
        out.push_str(&grid.rule());
    }

    out.push('\n');
    out.push_str(&heading(
        style,
        "NOT YET LABELLED",
        Tone::Amber,
        "rows by dependency depth: d0 rests on nothing in its repo",
    ));
    let max_depth = layout.unlabelled.iter().flatten().map(|r| r.0).max();
    if let Some(max) = max_depth {
        out.push_str(&grid.rule());
        for d in 0..=max {
            let cells: Vec<Vec<Line>> = layout
                .unlabelled
                .iter()
                .enumerate()
                .map(|(col, rows)| {
                    rows.iter()
                        .find(|r| r.0 == d)
                        .map_or(Vec::new(), |r| cell_lines(col, &r.1))
                })
                .collect();
            if cells.iter().all(Vec::is_empty) {
                continue;
            }
            out.push_str(&grid.band(
                &grid.label(&format!("d{d}"), Tone::Amber, &depth_name(d)),
                &cells,
            ));
            out.push_str(&grid.rule());
        }
    } else {
        out.push_str(&style.paint(Tone::Muted, "none\n"));
    }

    out.push('\n');
    let gaps = graph.unresolved_git_uses();
    if !gaps.is_empty() {
        let ambiguous = gaps.iter().filter(|gap| gap.candidates.len() > 1).count();
        out.push_str(&heading(
            style,
            "UNRESOLVED GIT USES",
            Tone::Amber,
            &format!(
                "{} total · {ambiguous} ambiguous · details in agora map --json",
                gaps.len()
            ),
        ));
        out.push('\n');
    }
    let violations = graph.layer_violations();
    if violations.is_empty() {
        out.push_str(&heading(
            style,
            "LAYER VIOLATIONS",
            Tone::Bright,
            &format!(
                "none ({} on layers checked)",
                plural(t.on_layers, "crate", "crates")
            ),
        ));
    } else {
        out.push_str(&heading(style, "LAYER VIOLATIONS", Tone::Alert, ""));
        for (a, b) in &violations {
            let describe = |id: &NodeId| {
                graph.node(id).map_or(id.0.clone(), |c| {
                    let layer = c.layer.map_or(String::new(), |l| format!(" (L{l})"));
                    format!("{}{layer}", c.name)
                })
            };
            out.push_str(&style.paint(
                Tone::Alert,
                &format!("{} {} {}", describe(a), style.arrow(), describe(b)),
            ));
            out.push('\n');
        }
    }

    let notes = plate_notes(graph, style);
    if !notes.is_empty() {
        out.push('\n');
        out.push_str(&notes);
    }

    out.push('\n');
    let mut legend: Vec<Line> = Vec::new();
    let mut cur: Line = Vec::new();
    for k in &vocab.kinds {
        if !graph
            .nodes()
            .iter()
            .any(|c| !c.id.is_repo() && c.kind == k.id)
        {
            continue;
        }
        let g = if style.ascii { &k.ascii } else { &k.glyph };
        let item: Line = vec![
            cell(&format!("{g} "), Tone::Normal),
            cell(&k.label, Tone::Bright),
            cell(&format!(", {}", k.meaning), Tone::Muted),
        ];
        if !cur.is_empty() && line_len(&cur) + 3 + line_len(&item) > style.width {
            legend.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(cell("   ", Tone::Normal));
        }
        cur.extend(item);
    }
    legend.extend((!cur.is_empty()).then_some(cur));
    for line in &legend {
        out.push_str(&paint_line(style, line, 0));
        out.push('\n');
    }
    out.push('\n');
    out.push_str(&style.paint(Tone::Muted, "next  agora show <crate>"));
    out.push_str("\n\n");
    out.push_str(&footer(
        style,
        &[
            ("CRATES", t.crates.to_string(), Tone::Bright),
            ("ON LAYERS", t.on_layers.to_string(), Tone::Bright),
            (
                "BY DEPTH",
                (t.crates - t.on_layers).to_string(),
                attention((t.crates - t.on_layers) as u64),
            ),
            (
                "VIOLATIONS",
                t.violations.to_string(),
                violation_tone(t.violations),
            ),
        ],
    ));
    // Padding leaves spaces at line ends; drop them.
    let mut trimmed: Vec<&str> = out.lines().map(str::trim_end).collect();
    trimmed.push("");
    trimmed.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{golden, graph, plated_graph, style};

    #[test]
    fn map_names_are_never_cut() {
        let g = graph();
        let l = StackLayout::build(&g);
        for width in [40, 60, 80] {
            let st = Style { width, ..style() };
            let out = render_map(&g, &l, &Vocab::builtin(), &st);
            assert!(!out.contains('…'), "width {width}");
        }
    }

    #[test]
    fn map_narrow_golden() {
        let g = graph();
        let l = StackLayout::build(&g);
        let st = Style {
            width: 60,
            ..style()
        };
        golden(
            "map_narrow.txt",
            &render_map(&g, &l, &Vocab::builtin(), &st),
        );
    }

    #[test]
    fn map_golden() {
        let g = graph();
        let l = StackLayout::build(&g);
        golden("map.txt", &render_map(&g, &l, &Vocab::builtin(), &style()));
    }

    #[test]
    fn map_ascii_golden() {
        let g = graph();
        let l = StackLayout::build(&g);
        let st = Style {
            ascii: true,
            ..style()
        };
        let out = render_map(&g, &l, &Vocab::builtin(), &st);
        assert!(out.is_ascii());
        golden("map_ascii.txt", &out);
    }

    #[test]
    fn map_with_plates_golden() {
        let g = plated_graph();
        let l = StackLayout::build(&g);
        let out = render_map(&g, &l, &Vocab::builtin(), &style());
        assert!(out.contains("PLATES  1 stray: crate:alpha/ghost names no crate"));
        assert!(out.contains("1 conflict: core crate L1, config L5"));
        golden("map_plates.txt", &out);
    }
}
