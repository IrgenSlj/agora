//! The home screen: wordmark, counts, status table, next steps.

use super::*;

/// The home screen: wordmark, counts, status table, next steps and footer. The wordmark is
/// neon on a truecolor terminal wide enough for it, solid blocks on other colour terminals,
/// and the name as text in plain output.
pub fn render_home(graph: &Graph, summary: &ScanSummary, style: &Style) -> String {
    if !style.colour || style.ascii {
        return render_home_with(graph, summary, style, &["AGORA"]);
    }
    if style.truecolor && neon::width() <= style.width {
        return home_screen(graph, summary, style, &neon::board(), neon::width());
    }
    render_home_with(graph, summary, style, &LOGO)
}

/// The home screen with a logo of plain lines, painted bright.
fn render_home_with(graph: &Graph, summary: &ScanSummary, style: &Style, logo: &[&str]) -> String {
    let logo_w = logo.iter().map(|l| len(l)).max().unwrap_or(0);
    let painted: Vec<String> = logo
        .iter()
        .map(|l| style.paint(Tone::Bright, &pad(l, logo_w)))
        .collect();
    home_screen(graph, summary, style, &painted, logo_w)
}

/// The home screen around a painted logo whose lines are `logo_w` columns wide.
fn home_screen(
    graph: &Graph,
    summary: &ScanSummary,
    style: &Style,
    logo: &[String],
    logo_w: usize,
) -> String {
    let t = totals(graph);
    let mut out = String::new();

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
        let rows = logo.len().max(side.len());
        let logo_top = (rows - logo.len()) / 2;
        let side_top = (rows - side.len()) / 2;
        for row in 0..rows {
            let mut line = row
                .checked_sub(logo_top)
                .and_then(|i| logo.get(i))
                .cloned()
                .unwrap_or_else(|| " ".repeat(logo_w));
            if let Some(c) = row.checked_sub(side_top).and_then(|i| side.get(i)) {
                line.push_str("    ");
                line.push_str(&style.paint(c.1, &c.0));
            }
            out.push_str(line.trim_end());
            out.push('\n');
        }
    } else {
        for l in logo {
            out.push_str(l.trim_end());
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{NOW, golden, graph, style, summary};

    #[test]
    fn home_golden() {
        let s = ScanSummary {
            millis: 42,
            now: NOW,
            version: "0.1.0",
        };
        golden("home.txt", &render_home(&graph(), &s, &style()));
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
    fn home_neon_golden() {
        let st = Style {
            colour: true,
            truecolor: true,
            ..style()
        };
        golden("home_neon.txt", &render_home(&graph(), &summary(), &st));
    }

    #[test]
    fn home_picks_its_wordmark_by_terminal() {
        let s = summary();
        let home = |st: Style| render_home(&graph(), &s, &st);
        let first = |st: Style| home(st).lines().next().unwrap_or("").to_string();
        // Plain output gives the name as text.
        assert!(
            home(style())
                .lines()
                .any(|l| l.starts_with("AGORA    Rust"))
        );
        let colour = Style {
            colour: true,
            ..style()
        };
        assert!(first(colour).contains(LOGO[0]));
        // Truecolor draws the neon board, unless it does not fit.
        let neon = Style {
            truecolor: true,
            ..colour
        };
        assert!(first(neon).contains("\x1b[38;2;") && first(neon).contains('▀'));
        let narrow = Style { width: 80, ..neon };
        assert!(first(narrow).contains(LOGO[0]));
        // Wide enough, the side text sits beside the board.
        let wide = Style { width: 130, ..neon };
        let out = home(wide);
        let beside = out.lines().find(|l| l.contains("MAP")).unwrap_or("");
        assert!(beside.contains('▀'));
        // Without colour, truecolor changes nothing.
        let off = Style {
            colour: false,
            truecolor: true,
            ..style()
        };
        assert_eq!(home(off), home(style()));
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
}
