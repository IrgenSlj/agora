//! The map screen: the stack as a grid, layers down and repositories across.

use super::*;
use agora_model::KindDef;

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
    let label_w = 16;
    let columns = layout.columns.len();
    let map = Map {
        graph,
        layout,
        vocab,
        grid: Grid {
            style,
            label_w,
            col_w: (style.width.saturating_sub(label_w) / columns.max(1))
                .saturating_sub(3)
                .max(6),
            columns,
        },
    };
    let mut out = heading(
        style,
        "STACK MAP",
        Tone::Bright,
        "parts placed by layer, one column per repository",
    );
    out.push('\n');
    out.push_str(&map.on_layers());
    out.push('\n');
    out.push_str(&map.by_depth());
    out.push('\n');
    out.push_str(&map.unresolved());
    out.push_str(&map.violations());
    let notes = plate_notes(graph, style);
    if !notes.is_empty() {
        out.push('\n');
        out.push_str(&notes);
    }
    out.push('\n');
    out.push_str(&map.legend());
    out.push('\n');
    out.push_str(&style.paint(Tone::Muted, "next  agora show <crate>"));
    out.push_str("\n\n");
    out.push_str(&map.totals());
    // Padding leaves spaces at line ends; drop them.
    let mut trimmed: Vec<&str> = out.lines().map(str::trim_end).collect();
    trimmed.push("");
    trimmed.join("\n")
}

/// The map in the making: what it shows and the grid it is drawn on. Each method writes one part of the screen.
struct Map<'a> {
    graph: &'a Graph,
    layout: &'a StackLayout,
    vocab: &'a Vocab,
    grid: Grid<'a>,
}

impl Map<'_> {
    fn sign<'k>(&self, kind: &'k KindDef) -> &'k str {
        if self.grid.style.ascii {
            &kind.ascii
        } else {
            &kind.glyph
        }
    }

    fn prefix(&self, col: usize) -> Option<&String> {
        self.layout.prefixes.get(col).and_then(Option::as_ref)
    }

    /// The cell for one column: crate names without the shared prefix, packed.
    fn cell(&self, col: usize, ids: &[NodeId]) -> Vec<Line> {
        let entries: Vec<(String, String)> = ids
            .iter()
            .filter_map(|id| self.graph.node(id))
            .map(|c| {
                let name = self
                    .prefix(col)
                    .and_then(|p| c.name.strip_prefix(p.as_str()))
                    .filter(|rest| !rest.is_empty())
                    .unwrap_or(&c.name);
                let sign = self.vocab.kind(&c.kind).map_or("?", |k| self.sign(k));
                (sign.to_string(), name.to_string())
            })
            .collect();
        pack(&entries, self.grid.col_w)
    }

    /// Column heads: the repository, then its shared prefix.
    fn heads(&self) -> Vec<Vec<Line>> {
        let lines = |text: &str, tone: Tone| -> Vec<Line> {
            chunks(text, self.grid.col_w)
                .into_iter()
                .map(|c| vec![cell(&c, tone)])
                .collect()
        };
        self.layout
            .columns
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let mut head = lines(name, Tone::Bright);
                match self.prefix(i) {
                    Some(p) => head.extend(lines(p, Tone::Muted)),
                    None if self.graph.crates_in(name).is_empty() => {
                        head.extend(lines("git only", Tone::Muted));
                    }
                    None => {}
                }
                head
            })
            .collect()
    }

    fn on_layers(&self) -> String {
        let grid = &self.grid;
        let mut out = heading(
            grid.style,
            "ON LAYERS",
            Tone::Bright,
            "from each crate's plate or the configuration",
        );
        out.push_str(&grid.band(&[vec![cell("layer", Tone::Muted)]], &self.heads()));
        out.push_str(&grid.rule());
        for layer in (0..=7u8).rev() {
            let row = self.layout.layered.iter().find(|r| r.layer == layer);
            let cells: Vec<Vec<Line>> = (0..grid.columns)
                .map(|col| row.map_or(Vec::new(), |r| self.cell(col, &r.cells[col])))
                .collect();
            let name = self.vocab.layer(layer).map_or("", |l| l.name.as_str());
            out.push_str(&grid.band(
                &grid.label(&format!("L{layer}"), Tone::Bright, name),
                &cells,
            ));
            out.push_str(&grid.rule());
        }
        out
    }

    fn by_depth(&self) -> String {
        let grid = &self.grid;
        let mut out = heading(
            grid.style,
            "NOT YET LABELLED",
            Tone::Amber,
            "rows by dependency depth: d0 rests on nothing in its repo",
        );
        let rows = &self.layout.unlabelled;
        let Some(max) = rows.iter().flatten().map(|r| r.0).max() else {
            return out + &grid.style.paint(Tone::Muted, "none\n");
        };
        out.push_str(&grid.rule());
        for d in 0..=max {
            let cells: Vec<Vec<Line>> = rows
                .iter()
                .enumerate()
                .map(|(col, rows)| {
                    rows.iter()
                        .find(|r| r.0 == d)
                        .map_or(Vec::new(), |r| self.cell(col, &r.1))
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
        out
    }

    /// Uses by git address that no crate on the map answers; empty when there are none.
    fn unresolved(&self) -> String {
        let gaps = self.graph.unresolved_git_uses();
        if gaps.is_empty() {
            return String::new();
        }
        let ambiguous = gaps.iter().filter(|gap| gap.candidates.len() > 1).count();
        heading(
            self.grid.style,
            "UNRESOLVED GIT USES",
            Tone::Amber,
            &format!(
                "{} total · {ambiguous} ambiguous · details in agora map --json",
                gaps.len()
            ),
        ) + "\n"
    }

    fn violations(&self) -> String {
        let style = self.grid.style;
        let violations = self.graph.layer_violations();
        if violations.is_empty() {
            let checked = plural(totals(self.graph).on_layers, "crate", "crates");
            let note = format!("none ({checked} on layers checked)");
            return heading(style, "LAYER VIOLATIONS", Tone::Bright, &note);
        }
        let describe = |id: &NodeId| {
            self.graph.node(id).map_or(id.0.clone(), |c| {
                let layer = c.layer.map_or(String::new(), |l| format!(" (L{l})"));
                format!("{}{layer}", c.name)
            })
        };
        let mut out = heading(style, "LAYER VIOLATIONS", Tone::Alert, "");
        for (a, b) in &violations {
            out.push_str(&style.paint(
                Tone::Alert,
                &format!("{} {} {}", describe(a), style.arrow(), describe(b)),
            ));
            out.push('\n');
        }
        out
    }

    /// The signs of the kinds on this map, as many to a line as fit.
    fn legend(&self) -> String {
        let style = self.grid.style;
        let on_map = |k: &&KindDef| {
            let mut nodes = self.graph.nodes().iter();
            nodes.any(|c| c.id.is_crate() && c.kind == k.id)
        };
        let mut lines: Vec<Line> = Vec::new();
        for k in self.vocab.kinds.iter().filter(on_map) {
            let item: Line = vec![
                cell(&format!("{} ", self.sign(k)), Tone::Normal),
                cell(&k.label, Tone::Bright),
                cell(&format!(", {}", k.meaning), Tone::Muted),
            ];
            match lines.last_mut() {
                Some(line) if line_len(line) + 3 + line_len(&item) <= style.width => {
                    line.push(cell("   ", Tone::Normal));
                    line.extend(item);
                }
                _ => lines.push(item),
            }
        }
        lines
            .iter()
            .map(|line| paint_line(style, line, 0) + "\n")
            .collect()
    }

    fn totals(&self) -> String {
        let t = totals(self.graph);
        let by_depth = t.crates - t.on_layers;
        footer(
            self.grid.style,
            &[
                ("CRATES", t.crates.to_string(), Tone::Bright),
                ("ON LAYERS", t.on_layers.to_string(), Tone::Bright),
                ("BY DEPTH", by_depth.to_string(), attention(by_depth as u64)),
                (
                    "VIOLATIONS",
                    t.violations.to_string(),
                    violation_tone(t.violations),
                ),
            ],
        )
    }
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
