//! The terminal renderer: colour, box drawing, plain and ASCII modes.
#![forbid(unsafe_code)]

use agora_graph::Graph;
use agora_layout::{StackLayout, depth_name};
use agora_model::{Node, NodeId, Vocab};

mod find;
mod matrix;
mod part;
mod screens;
pub use find::render_find;
pub use matrix::render_matrix;
pub use part::{find_parts, near_names, render_parts, render_parts_json};
pub use screens::{
    LogRow, finding_repo, render_change, render_check, render_dupes, render_first_entry, render_log,
};

/// How to draw: colour on or off, ASCII only, and the line width.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    /// Use the terminal's own colour palette.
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
    /// The program version, shown under the wordmark.
    pub version: &'static str,
}

/// The wordmark, drawn from the Confu typeface in half blocks. The font itself is
/// not stored here. It may have any number of lines and any width.
pub const LOGO: [&str; 6] = [
    "     ▄       ▄▄▄█▄▄      ▄▄██▄▄   ████████▄▄      ▄",
    "    ██▄    ▄████████▄  ▄████████▄ ██████████     ██▄",
    "   ████▄   █████       ██████████ █████████▀    ████▄",
    "  ██████▄  █████▄▄███  ██████████ ████▄▄       ██████▄",
    " ████████▄  ████████▀   ▀███████▀ ███████▄    ████████▄",
    "▀▀▀▀▀▀▀▀▀▀    ▀▀▀▀        ▀▀▀▀    ▀▀▀▀▀▀▀▀▀▀ ▀▀▀▀▀▀▀▀▀▀",
];

/// Semantic roles in the terminal palette.
#[derive(Clone, Copy)]
enum Tone {
    Bright,
    Normal,
    Muted,
    Dim,
    Amber,
    Alert,
}

impl Tone {
    fn ansi(self) -> u64 {
        let role = match self {
            Tone::Bright => "accent",
            Tone::Normal => "text",
            Tone::Muted => "muted",
            Tone::Dim => "dim",
            Tone::Amber => "warn",
            Tone::Alert => "fail",
        };
        agora_model::theme("terminal")
            .get(role)
            .and_then(|v| v.as_u64())
            .expect("terminal role")
    }
}

impl Style {
    fn paint(&self, tone: Tone, text: &str) -> String {
        if !self.colour || text.is_empty() {
            return text.to_string();
        }
        format!("\x1b[{}m{text}\x1b[0m", tone.ansi())
    }

    fn sep(&self) -> &'static str {
        if self.ascii { "|" } else { "·" }
    }

    fn bar(&self) -> &'static str {
        if self.ascii { "|" } else { "│" }
    }

    fn arrow(&self) -> &'static str {
        if self.ascii { "->" } else { "→" }
    }

    fn rule_char(&self) -> char {
        if self.ascii { '-' } else { '─' }
    }

    fn rule(&self, width: usize) -> String {
        self.paint(Tone::Dim, &self.rule_char().to_string().repeat(width))
    }
}

/// A piece of text and its tone.
struct Cell(String, Tone);

/// One line of a screen: pieces side by side.
type Line = Vec<Cell>;

fn cell(text: &str, tone: Tone) -> Cell {
    Cell(text.to_string(), tone)
}

fn len(s: &str) -> usize {
    s.chars().count()
}

fn line_len(line: &Line) -> usize {
    line.iter().map(|c| len(&c.0)).sum()
}

/// Paints a line and pads it with plain spaces to `width`.
fn paint_line(style: &Style, line: &Line, width: usize) -> String {
    let mut out: String = line.iter().map(|c| style.paint(c.1, &c.0)).collect();
    out.push_str(&" ".repeat(width.saturating_sub(line_len(line))));
    out
}

/// The ellipsis: `…`, or `...` in ASCII mode.
fn dots(ascii: bool) -> &'static str {
    if ascii { "..." } else { "\u{2026}" }
}

/// Keeps the end of `text` within `room` columns, with an ellipsis in front when cut.
fn cut_left(text: &str, room: usize, ascii: bool) -> String {
    let size = len(text);
    if size <= room {
        return text.to_string();
    }
    let keep = room.saturating_sub(len(dots(ascii))).min(size);
    let tail: String = text.chars().skip(size - keep).collect();
    format!("{}{tail}", dots(ascii))
}

/// Keeps the start of `text` within `room` columns, with an ellipsis after it when cut.
fn cut_right(text: &str, room: usize, ascii: bool) -> String {
    if len(text) <= room {
        return text.to_string();
    }
    let keep = room.saturating_sub(len(dots(ascii)));
    let head: String = text.chars().take(keep).collect();
    format!("{head}{}", dots(ascii))
}

fn pad(s: &str, w: usize) -> String {
    format!("{s}{}", " ".repeat(w.saturating_sub(len(s))))
}

/// Cuts a word into pieces of at most `w` characters. Nothing is dropped.
fn chunks(s: &str, w: usize) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    chars.chunks(w.max(1)).map(|c| c.iter().collect()).collect()
}

/// Cuts a name into pieces of at most `w` characters, after a hyphen when one fits.
fn split_name(name: &str, w: usize) -> Vec<String> {
    let w = w.max(1);
    let mut rest: Vec<char> = name.chars().collect();
    let mut pieces = Vec::new();
    while rest.len() > w {
        let cut = rest[..w]
            .iter()
            .rposition(|c| *c == '-')
            .map_or(w, |i| i + 1);
        pieces.push(rest.drain(..cut).collect());
    }
    pieces.push(rest.into_iter().collect());
    pieces
}

/// Wraps text on spaces into lines of at most `w` characters. A word longer than
/// `w` continues on the next line.
fn wrap_words(s: &str, w: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        let pieces = if len(word) <= w {
            vec![word.to_string()]
        } else {
            chunks(word, w)
        };
        for piece in pieces {
            if cur.is_empty() {
                cur = piece;
            } else if len(&cur) + 1 + len(&piece) <= w {
                cur.push(' ');
                cur.push_str(&piece);
            } else {
                lines.push(std::mem::replace(&mut cur, piece));
            }
        }
    }
    if !cur.is_empty() || lines.is_empty() {
        lines.push(cur);
    }
    lines
}

/// A count and its noun, such as `1 crate` or `2 crates`.
fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", noun(n, one, many))
}

/// The noun that agrees with the count.
fn noun<'a>(n: usize, one: &'a str, many: &'a str) -> &'a str {
    if n == 1 { one } else { many }
}

fn attr_str(n: &Node, key: &str) -> Option<String> {
    n.attrs.get(key)?.as_str().map(str::to_string)
}

fn attr_u64(n: &Node, key: &str) -> Option<u64> {
    n.attrs.get(key)?.as_u64()
}

fn is_missing(n: &Node) -> bool {
    n.attrs.get("repo.missing").and_then(|v| v.as_bool()) == Some(true)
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

/// The numbers shown in the counts line and the footer bars.
struct Totals {
    repos: usize,
    crates: usize,
    labelled: usize,
    described: usize,
    on_layers: usize,
    violations: usize,
    missing: usize,
    changes: u64,
    unpushed: u64,
}

fn totals(graph: &Graph) -> Totals {
    let repos = graph.repos();
    let crates: Vec<&Node> = repos
        .iter()
        .flat_map(|r| graph.crates_in(&r.name))
        .collect();
    Totals {
        repos: repos.len(),
        crates: crates.len(),
        labelled: crates.iter().filter(|c| c.layer.is_some()).count(),
        described: crates.iter().filter(|c| c.description.is_some()).count(),
        on_layers: crates
            .iter()
            .filter(|c| c.layer.is_some_and(|l| l <= 7))
            .count(),
        violations: graph.layer_violations().len(),
        missing: repos.iter().filter(|r| is_missing(r)).count(),
        changes: repos
            .iter()
            .filter_map(|r| attr_u64(r, "git.changes"))
            .sum(),
        unpushed: repos
            .iter()
            .filter_map(|r| attr_u64(r, "git.unpushed"))
            .sum(),
    }
}

/// Bright when nothing needs attention, amber when something does.
fn attention(n: u64) -> Tone {
    if n > 0 { Tone::Amber } else { Tone::Bright }
}

/// Bright when `part` is complete, amber when it falls short of `whole`.
fn complete(part: usize, whole: usize) -> Tone {
    if part < whole {
        Tone::Amber
    } else {
        Tone::Bright
    }
}

fn violation_tone(n: usize) -> Tone {
    if n > 0 { Tone::Alert } else { Tone::Bright }
}

/// A heading with its note beside it.
fn heading(style: &Style, title: &str, tone: Tone, note: &str) -> String {
    let mut line = style.paint(tone, title);
    if !note.is_empty() {
        line.push_str("  ");
        line.push_str(&style.paint(Tone::Muted, note));
    }
    line.push('\n');
    line
}

/// The footer bar: a rule, then fields as `NAME value` split by a dim bar.
/// Fields that do not fit on one line continue on the next.
fn footer(style: &Style, fields: &[(&str, String, Tone)]) -> String {
    let sep_width = 3;
    let mut lines: Vec<Vec<String>> = vec![Vec::new()];
    let mut used = 0;
    for (name, value, tone) in fields {
        let size = len(name) + 1 + len(value);
        if used > 0 && used + sep_width + size > style.width {
            lines.push(Vec::new());
            used = 0;
        }
        if used > 0 {
            used += sep_width;
        }
        used += size;
        let text = format!(
            "{} {}",
            style.paint(Tone::Muted, name),
            style.paint(*tone, value)
        );
        lines.last_mut().expect("one line exists").push(text);
    }
    let sep = style.paint(Tone::Dim, &format!(" {} ", style.bar()));
    let mut out = format!("{}\n", style.rule(style.width));
    for line in lines {
        out.push_str(&line.join(&sep));
        out.push('\n');
    }
    out
}

/// The home screen: wordmark, counts, status table, next steps and footer.
pub fn render_home(graph: &Graph, summary: &ScanSummary, style: &Style) -> String {
    render_home_with(graph, summary, style, &LOGO)
}

fn render_home_with(graph: &Graph, summary: &ScanSummary, style: &Style, logo: &[&str]) -> String {
    let t = totals(graph);
    let mut out = String::new();

    let logo_lines: Vec<&str> = if style.ascii {
        vec!["AGORA"]
    } else {
        logo.to_vec()
    };
    let logo_w = logo_lines.iter().map(|l| len(l)).max().unwrap_or(0);
    let side: Vec<Cell> = vec![
        cell(
            &format!("MAP {s} CHECK {s} DRAW", s = style.sep()),
            Tone::Bright,
        ),
        cell("Rust workspaces across repositories.", Tone::Muted),
        cell("Reads every repo, changes none.", Tone::Muted),
        cell(&format!("version {}", summary.version), Tone::Muted),
    ];
    let side_w = side.iter().map(|c| len(&c.0)).max().unwrap_or(0);
    if logo_w + 4 + side_w <= style.width {
        let rows = logo_lines.len().max(side.len());
        let logo_top = (rows - logo_lines.len()) / 2;
        let side_top = (rows - side.len()) / 2;
        for row in 0..rows {
            let l = row
                .checked_sub(logo_top)
                .and_then(|i| logo_lines.get(i))
                .copied()
                .unwrap_or("");
            let mut line = style.paint(Tone::Bright, &pad(l, logo_w));
            if let Some(c) = row.checked_sub(side_top).and_then(|i| side.get(i)) {
                line.push_str("    ");
                line.push_str(&style.paint(c.1, &c.0));
            }
            out.push_str(line.trim_end());
            out.push('\n');
        }
    } else {
        for l in &logo_lines {
            out.push_str(&style.paint(Tone::Bright, l));
            out.push('\n');
        }
        for c in &side {
            out.push_str(&style.paint(c.1, &c.0));
            out.push('\n');
        }
    }
    out.push('\n');

    let word = |s: &str| style.paint(Tone::Normal, s);
    let count = |n: usize, tone: Tone| style.paint(tone, &n.to_string());
    out.push_str(&format!(
        "{} {}   {} {}   {} {}   {} {}   {} {}\n\n",
        count(t.repos, Tone::Bright),
        word(noun(t.repos, "repo", "repos")),
        count(t.crates, Tone::Bright),
        word(noun(t.crates, "crate", "crates")),
        count(t.labelled, complete(t.labelled, t.crates)),
        word("labelled"),
        count(t.described, complete(t.described, t.crates)),
        word("described"),
        count(t.violations, violation_tone(t.violations)),
        word(noun(t.violations, "layer violation", "layer violations")),
    ));

    out.push_str(&render_status(graph, summary.now, style));
    out.push('\n');
    // The next commands, on as many lines as the width needs, under one label.
    let lead = "next   ";
    let mut lines: Vec<Vec<&str>> = vec![Vec::new()];
    let mut used = len(lead);
    for c in [
        "agora map",
        "agora show <crate>",
        "agora status --json",
        "agora help",
    ] {
        let last = lines.last_mut().expect("one line exists");
        if !last.is_empty() && used + 3 + len(c) > style.width {
            lines.push(Vec::new());
            used = len(lead);
        } else if !last.is_empty() {
            used += 3;
        }
        used += len(c);
        lines.last_mut().expect("one line exists").push(c);
    }
    for (i, line) in lines.iter().enumerate() {
        let label = if i == 0 {
            format!("{}   ", style.paint(Tone::Muted, "next"))
        } else {
            " ".repeat(len(lead))
        };
        let cmds: Vec<String> = line.iter().map(|c| style.paint(Tone::Normal, c)).collect();
        out.push_str(&format!("{label}{}\n", cmds.join("   ")));
    }
    out.push('\n');

    let (scan_value, scan_tone) = if t.missing == 0 {
        (
            format!("ok, read only, {} ms", summary.millis),
            Tone::Bright,
        )
    } else {
        (
            format!("{} missing, read only, {} ms", t.missing, summary.millis),
            Tone::Alert,
        )
    };
    out.push_str(&footer(
        style,
        &[
            ("SCAN", scan_value, scan_tone),
            ("CHANGES", t.changes.to_string(), attention(t.changes)),
            ("UNPUSHED", t.unpushed.to_string(), attention(t.unpushed)),
            (
                "VIOLATIONS",
                t.violations.to_string(),
                violation_tone(t.violations),
            ),
            (
                "LABELLED",
                format!("{} of {}", t.labelled, t.crates),
                complete(t.labelled, t.crates),
            ),
        ],
    ));
    out
}

/// A fraction such as `3/6`: normal when complete, amber when not.
fn fraction(part: usize, whole: usize) -> Cell {
    let tone = if part < whole {
        Tone::Amber
    } else {
        Tone::Normal
    };
    Cell(format!("{part}/{whole}"), tone)
}

/// Amber notes on configuration plates that name no crate or disagree with the crate.
/// Empty when there is nothing to say.
fn plate_notes(graph: &Graph, style: &Style) -> String {
    let stray = graph.stray_plates();
    let conflicts = graph.plate_conflicts();
    let mut lines: Vec<String> = Vec::new();
    if !stray.is_empty() {
        let ids: Vec<&str> = stray.iter().map(|id| id.0.as_str()).collect();
        lines.push(format!(
            "{}: {} {} no crate",
            plural(stray.len(), "stray", "strays"),
            ids.join(", "),
            noun(stray.len(), "names", "name")
        ));
    }
    if !conflicts.is_empty() {
        let items: Vec<String> = conflicts
            .iter()
            .map(|(id, own, plate)| {
                let name = graph.node(id).map_or(id.0.as_str(), |n| n.name.as_str());
                format!("{name} crate L{own}, config L{plate}")
            })
            .collect();
        lines.push(format!(
            "{}: {}",
            plural(conflicts.len(), "conflict", "conflicts"),
            items.join("; ")
        ));
    }
    if lines.is_empty() {
        return String::new();
    }
    let lead = len("PLATES") + 2;
    let w = style.width.saturating_sub(lead).max(12);
    let mut out = String::new();
    let mut first = true;
    for line in lines {
        for piece in wrap_words(&line, w) {
            let head = if first {
                pad("PLATES", lead)
            } else {
                " ".repeat(lead)
            };
            first = false;
            out.push_str(&style.paint(Tone::Amber, &format!("{head}{piece}")));
            out.push('\n');
        }
    }
    out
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

/// Packs `glyph name` entries into lines of at most `w` characters. An entry that
/// is too long for a line continues on the next lines, indented under its name.
fn pack(entries: &[(String, String)], w: usize) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    let mut cur: Line = Vec::new();
    for (glyph, name) in entries {
        let size = 2 + len(name);
        if size > w {
            if !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
            }
            for (i, piece) in split_name(name, w.saturating_sub(2))
                .into_iter()
                .enumerate()
            {
                let lead = if i == 0 {
                    cell(&format!("{glyph} "), Tone::Normal)
                } else {
                    cell("  ", Tone::Normal)
                };
                lines.push(vec![lead, cell(&piece, Tone::Bright)]);
            }
            continue;
        }
        if !cur.is_empty() && line_len(&cur) + 2 + size > w {
            lines.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(cell("  ", Tone::Normal));
        }
        cur.push(cell(&format!("{glyph} "), Tone::Normal));
        cur.push(cell(name, Tone::Bright));
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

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
pub(crate) mod tests {
    use super::*;
    use agora_model::Fact;
    use agora_model::{Value, json};
    use std::path::{Path, PathBuf};

    const NOW: u64 = 1_700_000_000;

    pub(crate) fn graph() -> Graph {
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
        for name in ["beta-one", "beta-two"] {
            krate(
                &mut facts,
                &format!("crate:beta/{name}"),
                vec![("cargo.targets", json!(["lib"]))],
            );
        }
        krate(
            &mut facts,
            "crate:alpha/render-surface-with-a-long-name",
            vec![("cargo.layer", json!(5)), ("cargo.targets", json!(["lib"]))],
        );
        let repos = [
            ("alpha".to_string(), PathBuf::from("/r/alpha")),
            ("beta".to_string(), PathBuf::from("/r/beta")),
            ("gone".to_string(), PathBuf::from("/r/gone")),
        ];
        Graph::from_facts(&facts, &repos)
    }

    pub(crate) fn style() -> Style {
        Style {
            colour: false,
            ascii: false,
            width: 100,
        }
    }

    pub(crate) fn golden(name: &str, actual: &str) {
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

    /// Every screen at 80 columns, in Unicode and in ASCII: no line is longer.
    #[test]
    fn every_screen_fits_80_columns() {
        use crate::{find, part, screens};
        let mut long = Vec::new();
        for ascii in [false, true] {
            let st = Style {
                width: 80,
                ascii,
                ..style()
            };
            let g = graph();
            let l = StackLayout::build(&g);
            let screens = [
                ("home", render_home(&g, &summary(), &st)),
                ("status", render_status(&g, NOW, &st)),
                ("map", render_map(&g, &l, &Vocab::builtin(), &st)),
                ("matrix", render_matrix(&g, &st)),
                ("show", part::tests::show(&part::tests::graph(), &st)),
                (
                    "diff",
                    render_change(
                        &screens::tests::added(),
                        &screens::tests::removed(),
                        Some(2),
                        &st,
                    ),
                ),
                ("log", render_log(&screens::tests::rows(), &st)),
                ("check", screens::tests::check_with(&st)),
                ("dupes", render_dupes(&screens::tests::twins(), &st)),
                (
                    "find",
                    render_find(&find::tests::hits(), &find::tests::words(), &st),
                ),
            ];
            for (name, out) in screens {
                for line in out.lines() {
                    if len(line) > 80 {
                        long.push(format!("{name} (ascii {ascii}): {line}"));
                    }
                }
            }
        }
        assert!(long.is_empty(), "lines over 80:\n{}", long.join("\n"));
    }

    #[test]
    fn home_golden() {
        let s = ScanSummary {
            millis: 42,
            now: NOW,
            version: "0.1.0",
        };
        golden("home.txt", &render_home(&graph(), &s, &style()));
    }

    fn summary() -> ScanSummary {
        ScanSummary {
            millis: 42,
            now: NOW,
            version: "0.1.0",
        }
    }

    #[test]
    fn home_narrow_golden() {
        let st = Style {
            width: 60,
            ..style()
        };
        golden("home_narrow.txt", &render_home(&graph(), &summary(), &st));
    }

    #[test]
    fn home_ascii_golden() {
        let st = Style {
            ascii: true,
            ..style()
        };
        let out = render_home(&graph(), &summary(), &st);
        assert!(out.is_ascii());
        golden("home_ascii.txt", &out);
    }

    #[test]
    fn home_takes_a_logo_of_any_size() {
        let tall: Vec<String> = (0..6).map(|_| "#".repeat(50)).collect();
        let tall: Vec<&str> = tall.iter().map(String::as_str).collect();
        let wide = Style {
            width: 100,
            ..style()
        };
        let out = render_home_with(&graph(), &summary(), &wide, &tall);
        assert!(out.lines().take(6).all(|l| l.starts_with(&"#".repeat(50))));
        assert!(out.lines().nth(1).unwrap().contains("MAP · CHECK · DRAW"));
        let narrow = Style {
            width: 60,
            ..style()
        };
        let out = render_home_with(&graph(), &summary(), &narrow, &tall);
        assert_eq!(out.lines().nth(6), Some("MAP · CHECK · DRAW"));
        let one = render_home_with(&graph(), &summary(), &wide, &["AB"]);
        assert!(one.lines().any(|l| l.starts_with("AB ")));
        assert!(one.contains("version 0.1.0"));
    }

    #[test]
    fn no_crates_shows_a_dash() {
        let g = graph();
        let out = render_status(&g, NOW, &style());
        assert!(out.starts_with("STATUS\n"));
        let gone = out.lines().find(|l| l.starts_with("gone")).unwrap();
        assert!(gone.contains("missing"));
    }

    #[test]
    fn wrapping_cuts_nothing() {
        assert_eq!(
            wrap_words("Control, surface, render", 13),
            ["Control,", "surface,", "render"]
        );
        assert_eq!(wrap_words("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        assert_eq!(wrap_words("", 4), [""]);
    }

    #[test]
    fn packing_fits_several_per_line() {
        let e = |n: &str| ("■".to_string(), n.to_string());
        let text = |lines: Vec<Line>| -> Vec<String> {
            lines
                .iter()
                .map(|l| l.iter().map(|c| c.0.as_str()).collect())
                .collect()
        };
        assert_eq!(
            text(pack(&[e("a"), e("b"), e("cc")], 14)),
            ["■ a  ■ b  ■ cc"]
        );
        assert_eq!(
            text(pack(&[e("a"), e("b"), e("cc")], 9)),
            ["■ a  ■ b", "■ cc"]
        );
        assert_eq!(text(pack(&[e("abcdefgh")], 6)), ["■ abcd", "  efgh"]);
        assert_eq!(text(pack(&[e("ab-cd-ef")], 7)), ["■ ab-", "  cd-ef"]);
    }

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

    fn plated_graph() -> Graph {
        let f = |s: &str, k: &str, v: Value| Fact::new(s, k, v, "t", "t");
        let facts = vec![
            f("crate:alpha/core", "cargo.layer", json!(1)),
            f("crate:alpha/core", "cargo.targets", json!(["lib"])),
            f("crate:alpha/core", "plate.layer", json!(5)),
            f("crate:alpha/engine", "cargo.targets", json!(["lib"])),
            f("crate:alpha/engine", "plate.layer", json!(3)),
            f("crate:alpha/engine", "plate.kind", json!("machine")),
            f("crate:alpha/ghost", "plate.layer", json!(2)),
            f("crate:alpha/bare", "cargo.targets", json!(["lib"])),
        ];
        Graph::from_facts(&facts, &[("alpha".to_string(), PathBuf::from("/r/alpha"))])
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

    #[test]
    fn status_with_plates_golden() {
        golden(
            "status_plates.txt",
            &render_status(&plated_graph(), NOW, &style()),
        );
    }

    #[test]
    fn no_plate_notes_when_there_are_none() {
        assert_eq!(plate_notes(&graph(), &style()), "");
    }

    #[test]
    fn counts_agree_with_their_noun() {
        assert_eq!(plural(1, "crate", "crates"), "1 crate");
        assert_eq!(plural(0, "crate", "crates"), "0 crates");
        assert_eq!(plural(2, "crate", "crates"), "2 crates");
        let out = render_map(
            &plated_graph(),
            &StackLayout::build(&plated_graph()),
            &Vocab::builtin(),
            &style(),
        );
        assert!(out.contains("none (2 crates on layers checked)"), "{out}");
    }

    #[test]
    fn colour_off_has_no_escapes_and_on_has() {
        let g = graph();
        assert!(!render_status(&g, NOW, &style()).contains('\x1b'));
        let on = Style {
            colour: true,
            ..style()
        };
        assert!(render_status(&g, NOW, &on).contains(&format!("\x1b[{}m", Tone::Amber.ansi())));
    }

    #[test]
    fn relative_times() {
        assert_eq!(relative(NOW, NOW), "now");
        assert_eq!(relative(NOW - 300, NOW), "5m");
        assert_eq!(relative(NOW - 3 * 3600, NOW), "3h");
        assert_eq!(relative(NOW - 2 * 86_400, NOW), "2d");
        assert_eq!(relative(NOW - 5 * 604_800, NOW), "5w");
    }
}
