//! The terminal renderer: colour, box drawing, plain and ASCII modes.

#![cfg_attr(not(test), warn(clippy::unwrap_used))]
#![forbid(unsafe_code)]

use agora_graph::Graph;
use agora_layout::{StackLayout, depth_name};
use agora_model::{Node, NodeId, Vocab};

mod brief;
mod find;
mod format;
mod health;
mod health_json;
mod home;
mod impact;
mod matrix;
mod neon;
mod part;
mod practice;
mod screens;
mod sessions;
mod speed;
mod stack;
mod status;
mod sweep;
mod touched;
pub use brief::{Brief, BriefHead};
pub use find::render_find;
pub use health::{Ci, HealthPage, not_green, render_health, started_by};
pub use health_json::render_health_json;
pub use home::render_home;
pub use impact::{render_impact, render_impact_json};
pub use matrix::render_matrix;
pub use part::{find_parts, near_names, render_parts, render_parts_json};
pub use practice::render_practice;
pub use screens::{
    LogRow, finding_repo, render_change, render_check, render_check_json, render_dupes,
    render_first_entry, render_log,
};
pub use sessions::{render_sessions, render_sessions_json, sessions_notice};
pub use speed::{SPEED_LEGEND, one_line, render_speed, render_speed_head};
pub use stack::render_map;
pub use status::render_status;
pub use sweep::render_sweep;
pub use touched::render_touched;

/// How to draw: colour on or off, ASCII only, and the line width.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    /// Use the terminal's own colour palette.
    pub colour: bool,
    /// The terminal takes 24-bit colour, for the neon wordmark. Counts only with `colour`.
    pub truecolor: bool,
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

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use agora_model::Fact;
    use agora_model::{Value, json};
    use std::path::PathBuf;

    pub(crate) const NOW: u64 = 1_700_000_000;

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
            truecolor: false,
            ascii: false,
            width: 100,
        }
    }

    pub(crate) fn golden(name: &str, actual: &str) {
        agora_golden::check(env!("CARGO_MANIFEST_DIR"), name, actual);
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

    pub(crate) fn summary() -> ScanSummary {
        ScanSummary {
            millis: 42,
            now: NOW,
            version: "0.1.0",
        }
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

    pub(crate) fn plated_graph() -> Graph {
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
