//! The `agora speed` text: a heading and a table per repository, from the rows that
//! `agora-work` sums. When CI could not be read, its columns show `-`.

use agora_work::speed::{DAYS, Day};

/// The first line: how many repositories and days.
pub fn render_speed_head(repos: usize) -> String {
    let plural = if repos == 1 { "y" } else { "ies" };
    format!("SPEED  {repos} repositor{plural}, the last {DAYS} days in UTC\n")
}

/// What the columns mean, once under the tables.
pub const SPEED_LEGEND: &str = "check: the middle local check, from session records · CI min: wall \
minutes of every finished run\ngreen, red: pushes the test workflow passed or failed · to \
green: the middle wait from a push to green\nlive: the middle wait from a push to its published site\n";

/// A repository's heading, then its table. When CI could not be read, its columns show `-`.
pub fn render_speed(repo: &str, tests: &[String], ci_error: Option<&str>, days: &[Day]) -> String {
    let repo = one_line(repo);
    let names: Vec<String> = tests.iter().map(|t| one_line(t)).collect();
    let mut out = match (ci_error, names.as_slice()) {
        (Some(e), _) => format!("{repo} · cannot read CI: {}\n", one_line(e)),
        (None, [one]) => format!("{repo} · test workflow {one}\n"),
        (None, []) => format!("{repo} · no test workflow: green and red not counted\n"),
        (None, many) => format!(
            "{repo} · {} test workflows ({}): green and red not counted\n",
            many.len(),
            many.join(", ")
        ),
    };
    if days.is_empty() {
        if ci_error.is_none() {
            out.push_str(&format!("  no CI runs or checks in the last {DAYS} days\n"));
        }
        return out;
    }
    let cells =
        |day: &str, check: &str, green: &str, red: &str, ci: &str, wait: &str, live: &str| {
            format!(
                "  {day:<10}  {check:>7}  {green:>5}  {red:>3}  {ci:>6}  {wait:>8}  {live:>7}\n"
            )
        };
    out.push_str(&cells(
        "DAY", "CHECK", "GREEN", "RED", "CI MIN", "TO GREEN", "LIVE",
    ));
    let counted = ci_error.is_none() && names.len() == 1;
    for d in days {
        let count = |n: usize| if counted { n.to_string() } else { "-".into() };
        let ci = match ci_error {
            None => ((d.ci_seconds + 30) / 60).to_string(),
            Some(_) => "-".into(),
        };
        out.push_str(&cells(
            &d.day,
            &minutes(d.check),
            &count(d.green),
            &count(d.red),
            &ci,
            &minutes(d.to_green),
            &minutes(d.live),
        ));
    }
    out
}

/// Seconds as `3m 07s`, or `-`.
fn minutes(seconds: Option<u64>) -> String {
    seconds.map_or_else(|| "-".into(), |s| format!("{}m {:02}s", s / 60, s % 60))
}

/// Show control characters from repository names and file contents as text.
pub fn one_line(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_control() {
            out.extend(c.escape_debug());
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(day: &str, check: Option<u64>, ci_seconds: u64) -> Day {
        Day {
            day: day.into(),
            check,
            ci_seconds,
            ..Day::default()
        }
    }

    /// Every case of the table, its first line and the legend, in one golden file.
    #[test]
    fn the_whole_text_matches_its_golden() {
        let counted = Day {
            green: 2,
            red: 1,
            to_green: Some(100),
            live: Some(230),
            ..row("2026-12-21", Some(190), 515)
        };
        let older = [row("2026-12-20", Some(41), 0), row("2026-12-19", None, 60)];
        let all = [counted, older[0].clone(), older[1].clone()];
        let uncounted = [
            row("2026-12-21", Some(190), 515),
            older[0].clone(),
            older[1].clone(),
        ];
        let local = [
            row("2026-12-21", Some(190), 0),
            row("2026-12-20", Some(41), 0),
        ];
        let two = ["CI".to_string(), "Rust".to_string()];
        let mut out = render_speed_head(1) + &render_speed_head(3);
        out += &render_speed("agora", &["check".into()], None, &all);
        out += &render_speed("x\u{1b}", &two, None, &uncounted);
        out += &render_speed("june", &["check".into()], Some("gh: not logged in"), &local);
        out += &render_speed("june", &[], Some("gh: not logged in"), &[]);
        out += &render_speed("font", &[], None, &[]);
        out += SPEED_LEGEND;
        agora_golden::check(env!("CARGO_MANIFEST_DIR"), "speed.txt", &out);
    }
}
