//! The terminal renderer: colour, box drawing, plain and ASCII modes.
#![forbid(unsafe_code)]

use agora_graph::Graph;
use agora_layout::StackLayout;
use agora_model::{Node, NodeId, Vocab};

/// How to draw: colour on or off, ASCII only, and the line width.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    /// Emit 24-bit colour codes.
    pub colour: bool,
    /// Use `+ - |` and ASCII glyphs.
    pub ascii: bool,
    /// Width in columns.
    pub width: usize,
}

/// What a scan did, for the summary line.
#[derive(Clone, Copy, Debug)]
pub struct ScanSummary {
    /// Milliseconds the scan took.
    pub millis: u128,
    /// The current time as unix seconds, for relative dates.
    pub now: u64,
}

/// The wordmark. Kept in one place so it can be replaced by artwork later.
pub const LOGO: [&str; 3] = [
    "▄▀▀▄ ▄▀▀▀ ▄▀▀▄ █▀▀▄ ▄▀▀▄",
    "█▀▀█ █ ▀█ █  █ █▀▀▄ █▀▀█",
    "▀  ▀ ▀▄▄▀ ▀▄▄▀ ▀  ▀ ▀  ▀",
];

/// The green phosphor palette.
#[derive(Clone, Copy)]
enum Tone {
    Bright,
    Normal,
    Dim,
    Amber,
    Alert,
}

impl Tone {
    fn rgb(self) -> (u8, u8, u8) {
        match self {
            Tone::Bright => (0x33, 0xFF, 0x99),
            Tone::Normal => (0x1F, 0xCC, 0x77),
            Tone::Dim => (0x0F, 0x6B, 0x40),
            Tone::Amber => (0xFF, 0xB0, 0x00),
            Tone::Alert => (0xFF, 0x5A, 0x3C),
        }
    }
}

impl Style {
    fn paint(&self, tone: Tone, text: &str) -> String {
        if !self.colour || text.is_empty() {
            return text.to_string();
        }
        let (r, g, b) = tone.rgb();
        format!("\x1b[38;2;{r};{g};{b}m{text}\x1b[0m")
    }

    fn sep(&self) -> &'static str {
        if self.ascii { "|" } else { "·" }
    }

    fn arrow(&self) -> &'static str {
        if self.ascii { "->" } else { "→" }
    }

    fn rule_char(&self) -> char {
        if self.ascii { '-' } else { '─' }
    }
}

/// A piece of text and its tone.
struct Cell(String, Tone);

fn len(s: &str) -> usize {
    s.chars().count()
}

fn pad(s: &str, w: usize) -> String {
    format!("{s}{}", " ".repeat(w.saturating_sub(len(s))))
}

fn truncate(s: &str, w: usize, ascii: bool) -> String {
    if len(s) <= w {
        return s.to_string();
    }
    let mark = if ascii { '~' } else { '…' };
    let keep: String = s.chars().take(w.saturating_sub(1)).collect();
    format!("{keep}{mark}")
}

fn attr_str(n: &Node, key: &str) -> Option<String> {
    n.attrs.get(key)?.as_str().map(str::to_string)
}

fn attr_u64(n: &Node, key: &str) -> Option<u64> {
    n.attrs.get(key)?.as_u64()
}

/// How long ago, in one short unit: `now`, `5m`, `3h`, `2d`, `5w`.
pub fn relative(then: u64, now: u64) -> String {
    let s = now.saturating_sub(then);
    match s {
        0..60 => "now".to_string(),
        60..3600 => format!("{}m", s / 60),
        3600..86_400 => format!("{}h", s / 3600),
        86_400..604_800 => format!("{}d", s / 86_400),
        _ => format!("{}w", s / 604_800),
    }
}

/// The home screen: logo, summary, status table and next steps.
pub fn render_home(graph: &Graph, summary: &ScanSummary, style: &Style) -> String {
    let mut out = String::new();
    if style.ascii {
        out.push_str(&style.paint(Tone::Bright, "AGORA"));
        out.push('\n');
    } else {
        for line in LOGO {
            out.push_str(&style.paint(Tone::Bright, line));
            out.push('\n');
        }
    }
    out.push('\n');
    let repos = graph.repos().len();
    let crates = graph.nodes().len() - repos;
    let sep = style.paint(Tone::Dim, &format!(" {} ", style.sep()));
    out.push_str(&format!(
        "{}{sep}{}{sep}{}\n\n",
        style.paint(Tone::Normal, &format!("{repos} repos")),
        style.paint(Tone::Normal, &format!("{crates} crates")),
        style.paint(Tone::Normal, &format!("scanned in {} ms", summary.millis)),
    ));
    out.push_str(&render_status(graph, summary.now, style));
    out.push('\n');
    out.push_str(&style.paint(
        Tone::Dim,
        &format!(
            "next: agora map {s} agora status --json {s} agora help",
            s = style.sep()
        ),
    ));
    out.push('\n');
    out
}

/// One row per repository.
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
        if r.attrs.get("repo.missing").and_then(|v| v.as_bool()) == Some(true) {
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
        rows.push(vec![
            name,
            text("git.branch"),
            text("git.head"),
            count("git.changes"),
            count("git.unpushed"),
            Cell(crates.len().to_string(), Tone::Normal),
            Cell(format!("{labelled}/{}", crates.len()), Tone::Normal),
            Cell(format!("{described}/{}", crates.len()), Tone::Normal),
            attr_u64(r, "git.last_commit").map_or(Cell("?".into(), Tone::Dim), |t| {
                Cell(relative(t, now), Tone::Normal)
            }),
        ]);
    }
    let mut widths: Vec<usize> = head.iter().map(|h| len(h)).collect();
    for row in &rows {
        for (w, c) in widths.iter_mut().zip(row) {
            *w = (*w).max(len(&c.0));
        }
    }
    let mut out = String::new();
    let header: Vec<String> = head
        .iter()
        .zip(&widths)
        .map(|(h, w)| style.paint(Tone::Dim, &pad(h, *w)))
        .collect();
    out.push_str(header.join("  ").trim_end());
    out.push('\n');
    let total = widths.iter().sum::<usize>() + 2 * (widths.len() - 1);
    out.push_str(&style.paint(Tone::Dim, &style.rule_char().to_string().repeat(total)));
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
    out
}

/// The stack as a grid: layers down, repositories across.
pub fn render_map(graph: &Graph, layout: &StackLayout, vocab: &Vocab, style: &Style) -> String {
    let n = layout.columns.len().max(1);
    let label_w = 14;
    let col_w = (style.width.saturating_sub(label_w) / n)
        .saturating_sub(3)
        .max(6);
    let bar = if style.ascii { "|" } else { "│" };
    let cross = if style.ascii { "+" } else { "┼" };
    let rule = || {
        let seg = |w: usize| style.rule_char().to_string().repeat(w);
        let mut s = seg(label_w);
        for _ in 0..n {
            s.push_str(&format!("{}{cross}{}{}", seg(1), seg(1), seg(col_w)));
        }
        style.paint(Tone::Dim, &s) + "\n"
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
    let crate_text = |id: &NodeId| -> String {
        graph
            .node(id)
            .map_or(String::new(), |c| format!("{} {}", glyph(&c.kind), c.name))
    };
    // Prints one band: a label, then as many lines as the fullest cell needs.
    let band = |label: &str, cells: &[Vec<NodeId>]| -> String {
        let height = cells.iter().map(Vec::len).max().unwrap_or(1).max(1);
        let mut out = String::new();
        for i in 0..height {
            let l = if i == 0 { label } else { "" };
            out.push_str(&style.paint(Tone::Normal, &pad(l, label_w)));
            for cell in cells {
                out.push_str(&style.paint(Tone::Dim, &format!(" {bar} ")));
                let text = cell.get(i).map(&crate_text).unwrap_or_default();
                let text = truncate(&text, col_w, style.ascii);
                let used = len(&text);
                let mut chars = text.chars();
                let g: String = chars.by_ref().take(2).collect();
                out.push_str(&style.paint(Tone::Normal, &g));
                out.push_str(&style.paint(Tone::Bright, chars.as_str()));
                out.push_str(&" ".repeat(col_w.saturating_sub(used)));
            }
            out.push('\n');
        }
        out
    };

    let mut out = String::new();
    out.push_str(&pad("", label_w));
    for name in &layout.columns {
        out.push_str(&style.paint(Tone::Dim, &format!(" {bar} ")));
        let name = truncate(name, col_w, style.ascii);
        out.push_str(&style.paint(Tone::Bright, &name));
        out.push_str(&" ".repeat(col_w.saturating_sub(len(&name))));
    }
    out.push('\n');
    out.push_str(&rule());
    for row in &layout.layered {
        let name = vocab.layer(row.layer).map_or("", |l| l.name.as_str());
        let label = truncate(&format!("L{} {name}", row.layer), label_w, style.ascii);
        out.push_str(&band(&label, &row.cells));
        out.push_str(&rule());
    }

    let depths = layout.unlabelled.iter().flatten().map(|r| r.0).max();
    out.push('\n');
    out.push_str(&style.paint(Tone::Bright, "not yet labelled (rows by dependency depth)"));
    out.push('\n');
    if let Some(max) = depths {
        out.push_str(&rule());
        for d in 0..=max {
            let cells: Vec<Vec<NodeId>> = layout
                .unlabelled
                .iter()
                .map(|col| {
                    col.iter()
                        .find(|r| r.0 == d)
                        .map(|r| r.1.clone())
                        .unwrap_or_default()
                })
                .collect();
            if cells.iter().all(Vec::is_empty) {
                continue;
            }
            out.push_str(&band(&format!("d{d}"), &cells));
            out.push_str(&rule());
        }
    } else {
        out.push_str(&style.paint(Tone::Dim, "none\n"));
    }

    out.push('\n');
    out.push_str(&style.paint(Tone::Bright, "layer violations"));
    out.push('\n');
    let violations = graph.layer_violations();
    if violations.is_empty() {
        out.push_str(&style.paint(Tone::Dim, "none\n"));
    }
    for (a, b) in &violations {
        let name = |id: &NodeId| graph.node(id).map_or(id.0.clone(), |c| c.name.clone());
        out.push_str(&style.paint(
            Tone::Alert,
            &format!("{} {} {}", name(a), style.arrow(), name(b)),
        ));
        out.push('\n');
    }

    out.push('\n');
    let mut legend = Vec::new();
    for k in &vocab.kinds {
        if graph
            .nodes()
            .iter()
            .any(|c| c.kind != "repo" && c.kind == k.id)
        {
            let g = if style.ascii { &k.ascii } else { &k.glyph };
            legend.push(format!(
                "{} {}",
                style.paint(Tone::Normal, g),
                style.paint(Tone::Dim, &k.label)
            ));
        }
    }
    out.push_str(&legend.join("  "));
    out.push('\n');
    // Padding leaves spaces at line ends; drop them.
    let mut trimmed: Vec<&str> = out.lines().map(str::trim_end).collect();
    trimmed.push("");
    trimmed.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_model::Fact;
    use agora_model::serde_json::{Value, json};
    use std::path::{Path, PathBuf};

    const NOW: u64 = 1_700_000_000;

    fn graph() -> Graph {
        let f = |s: &str, k: &str, v: Value| Fact::new(s, k, v, "t", "t");
        let mut facts = vec![
            f("repo:alpha", "git.branch", json!("main")),
            f("repo:alpha", "git.head", json!("abc1234")),
            f("repo:alpha", "git.changes", json!(2)),
            f("repo:alpha", "git.unpushed", json!(0)),
            f("repo:alpha", "git.last_commit", json!(NOW - 3 * 3600)),
            f("repo:beta", "git.branch", json!("dev")),
            f("repo:beta", "git.head", json!("def5678")),
            f("repo:beta", "git.changes", json!(0)),
            f("repo:beta", "git.unpushed", Value::Null),
            f("repo:beta", "git.last_commit", json!(NOW - 2 * 86_400)),
            f("repo:gone", "repo.missing", json!(true)),
        ];
        let krate = |facts: &mut Vec<Fact>, s: &str, extra: Vec<(&str, Value)>| {
            for (k, v) in extra {
                facts.push(f(s, k, v));
            }
        };
        krate(
            &mut facts,
            "crate:alpha/core",
            vec![
                ("cargo.layer", json!(1)),
                ("cargo.kind", json!("component")),
                ("cargo.description", json!("The core")),
                ("cargo.manifest_dir", json!("core")),
            ],
        );
        krate(
            &mut facts,
            "crate:alpha/app",
            vec![
                ("cargo.layer", json!(6)),
                ("cargo.targets", json!(["bin"])),
                ("cargo.uses", json!("crate:alpha/core")),
            ],
        );
        krate(
            &mut facts,
            "crate:alpha/a-rather-long-crate-name",
            vec![("cargo.targets", json!(["lib"]))],
        );
        krate(
            &mut facts,
            "crate:beta/inverted",
            vec![
                ("cargo.layer", json!(0)),
                ("cargo.targets", json!(["lib"])),
                ("cargo.uses", json!("crate:alpha/core")),
            ],
        );
        let repos = [
            ("alpha".to_string(), PathBuf::from("/r/alpha")),
            ("beta".to_string(), PathBuf::from("/r/beta")),
            ("gone".to_string(), PathBuf::from("/r/gone")),
        ];
        Graph::from_facts(&facts, &repos)
    }

    fn style() -> Style {
        Style {
            colour: false,
            ascii: false,
            width: 100,
        }
    }

    fn golden(name: &str, actual: &str) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/golden")
            .join(name);
        if std::env::var("AGORA_BLESS").is_ok_and(|v| v == "1") {
            std::fs::write(&path, actual).expect("write golden");
            return;
        }
        let want =
            std::fs::read_to_string(&path).expect("golden file exists; run with AGORA_BLESS=1");
        assert_eq!(
            actual, want,
            "{name} differs; run with AGORA_BLESS=1 to update"
        );
    }

    #[test]
    fn home_golden() {
        let s = ScanSummary {
            millis: 42,
            now: NOW,
        };
        golden("home.txt", &render_home(&graph(), &s, &style()));
    }

    #[test]
    fn status_golden() {
        golden("status.txt", &render_status(&graph(), NOW, &style()));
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
    fn colour_off_has_no_escapes_and_on_has() {
        let g = graph();
        assert!(!render_status(&g, NOW, &style()).contains('\x1b'));
        let on = Style {
            colour: true,
            ..style()
        };
        assert!(render_status(&g, NOW, &on).contains("\x1b[38;2;255;176;0m"));
    }

    #[test]
    fn relative_times() {
        assert_eq!(relative(NOW, NOW), "now");
        assert_eq!(relative(NOW - 300, NOW), "5m");
        assert_eq!(relative(NOW - 3 * 3600, NOW), "3h");
        assert_eq!(relative(NOW - 2 * 86_400, NOW), "2d");
        assert_eq!(relative(NOW - 5 * 604_800, NOW), "5w");
    }

    #[test]
    fn truncation() {
        assert_eq!(truncate("abcdef", 4, false), "abc…");
        assert_eq!(truncate("abcdef", 4, true), "abc~");
        assert_eq!(truncate("abc", 4, false), "abc");
    }
}
