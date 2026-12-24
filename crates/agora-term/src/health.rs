//! The `agora health` text: a block per repository, what to look at first at the top.

use crate::one_line;
use agora_work::health::{Health, RULES};
use agora_work::runs::Last;

/// How many places of a rule the page of several repositories, or of one, names.
const FEW: usize = 1;
const MORE: usize = 3;

/// What the last CI runs said: none for a repository with no address, or why they were not read.
pub type Ci = Result<Option<Vec<Last>>, String>;

/// One block per repository; with `full`, every place. `now` is in seconds since 1970.
pub fn render_health(all: &[(String, Health, Ci)], full: bool, now: u64) -> String {
    let most = match all.len() {
        _ if full => usize::MAX,
        1 => MORE,
        _ => FEW,
    };
    let mut out = String::new();
    for (at, (repo, health, ci)) in all.iter().enumerate() {
        if at > 0 {
            out.push('\n');
        }
        let t = health.tests;
        out.push_str(&format!(
            "HEALTH  {}  {} tests: {} beside the code, {} in files of their own, {} in tests/\n",
            one_line(repo),
            t.beside + t.own_file + t.folder,
            t.beside,
            t.own_file,
            t.folder
        ));
        out.push_str(&render_ci(ci, full, now));
        let mut fine = Vec::new();
        for (rule, line) in RULES.iter().zip(&health.lines) {
            if line.places.is_empty() {
                fine.push(rule.id);
                continue;
            }
            let count = line.places.len();
            out.push_str(&format!("{count:5}  {:14}  {}\n", rule.id, rule.says));
            for p in line.places.iter().take(most) {
                let place = format!("{}:{}  {}", p.path, p.line, p.what);
                out.push_str(&format!("       {}\n", one_line(&place)));
            }
            if count > most && most == MORE {
                out.push_str(&format!("       and {} more: --full\n", count - most));
            }
        }
        if !fine.is_empty() {
            out.push_str(&format!("    0  {}\n", fine.join(", ")));
        }
    }
    out.push_str("\nmore: agora practice (settings), agora check (structure), agora dupes (copies), agora speed (days)\n");
    out
}

/// A line for each red workflow, with the run to open, and one for the green ones: with `full`
/// each by its name.
fn render_ci(ci: &Ci, full: bool, now: u64) -> String {
    let last = match ci {
        Ok(None) => return "       CI: no address on GitHub\n".into(),
        Err(e) => return format!("       CI: cannot be read: {}\n", one_line(e)),
        Ok(Some(last)) if last.is_empty() => return "       CI: no run in two weeks\n".into(),
        Ok(Some(last)) => last,
    };
    let mut out = String::new();
    let mut green = Vec::new();
    for run in last {
        let when = age(run.at, now);
        if run.red == 0 {
            green.push(format!("{} {when}", name(run)));
            continue;
        }
        out.push_str(&format!("  red  {}\n", red_run(run, now)));
    }
    let ages = last.iter().filter(|run| run.red == 0).map(|run| run.at);
    if full && !green.is_empty() {
        out.push_str(&format!("green  {} ago\n", green.join(", ")));
    } else if let Some(oldest) = ages.min() {
        let runs = match green.len() {
            1 => "1 last CI run, it ended".into(),
            n => format!("{n} last CI runs, the oldest ended"),
        };
        out.push_str(&format!("green  {runs} {} ago\n", age(oldest, now)));
    }
    out
}

/// A workflow and what starts it, in plain words.
fn name(run: &Last) -> String {
    let start = match &*run.event {
        "push" => "on a push",
        "schedule" => "on a timer",
        "workflow_dispatch" => "by hand",
        "workflow_run" => "after another",
        other => other,
    };
    one_line(&format!("{} {start}", run.workflow))
}

/// A red run in one line: its age, how long it has been red and the command that opens it.
pub fn red_run(run: &Last, now: u64) -> String {
    let row = match run.red {
        0 | 1 => String::new(),
        n => format!(", {n} in a row"),
    };
    let before = match run.green {
        Some(at) => format!("last green {} ago", age(at, now)),
        None => "no green one read".into(),
    };
    let (name, when) = (name(run), age(run.at, now));
    format!("{name}: {when} ago{row}, {before}; gh run view {}", run.id)
}

/// The time since `at` in its largest whole unit: `40m`, `11h`, `3d`.
fn age(at: u64, now: u64) -> String {
    match now.saturating_sub(at) / 60 {
        m @ 0..60 => format!("{m}m"),
        m @ 60..2880 => format!("{}h", m / 60),
        m => format!("{}d", m / 1440),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_work::health::{Line, Place, Tests};

    fn page(name: &str, count: usize) -> (String, Health, Ci) {
        (name.into(), health(count), Ok(None))
    }

    fn health(count: usize) -> Health {
        let place = |n: usize| Place {
            path: "src/a.rs".into(),
            line: n as u32,
            what: "odd\n\x1b[0m".into(),
        };
        let lines = RULES.iter().map(|rule| Line {
            rule: rule.id,
            places: match rule.id {
                "unused" => (1..=count).map(place).collect(),
                _ => Vec::new(),
            },
        });
        Health {
            lines: lines.collect(),
            tests: Tests::default(),
        }
    }

    #[test]
    fn a_page_names_the_first_places_and_how_many_are_left() {
        let one = render_health(&[page("r", 5)], false, 0);
        assert_eq!(one.matches("src/a.rs:").count(), 3, "{one}");
        assert!(one.contains("    5  unused"), "{one}");
        assert!(one.contains("and 2 more: --full"), "{one}");
        assert!(
            one.contains("    0  debug-only, long-functions, long-tests"),
            "{one}"
        );
        assert!(
            !one.contains('\x1b'),
            "a file's text gives no orders to the screen"
        );
        let full = render_health(&[page("r", 5)], true, 0);
        assert_eq!(full.matches("src/a.rs:").count(), 5);
        let two = render_health(&[page("r", 5), page("s", 1)], false, 0);
        assert_eq!(two.matches("src/a.rs:").count(), 2, "{two}");
        assert!(!two.contains("--full"));
    }

    #[test]
    fn a_red_run_names_its_age_and_the_run_to_open_and_green_ones_share_a_line() {
        let hour = 3600;
        let last = |event: &str, red, at, green| Last {
            workflow: "check\x1b".into(),
            event: event.into(),
            id: 12,
            at,
            red,
            green,
        };
        let runs = Ok(Some(vec![
            last("workflow_dispatch", 2, 10 * hour, Some(hour)),
            last("schedule", 1, 11 * hour, None),
            last("push", 0, 21 * hour - 300, Some(0)),
            last("workflow_run", 0, 20 * hour, Some(0)),
        ]));
        assert_eq!(
            render_ci(&runs, true, 21 * hour),
            "  red  check\\u{1b} by hand: 11h ago, 2 in a row, last green 20h ago; gh run view 12\n\
             \x20 red  check\\u{1b} on a timer: 10h ago, no green one read; gh run view 12\n\
             green  check\\u{1b} on a push 5m, check\\u{1b} after another 1h ago\n"
        );
        let short = render_ci(&runs, false, 21 * hour);
        assert!(short.ends_with("\ngreen  2 last CI runs, the oldest ended 1h ago\n"));
        let why = render_ci(&Err("could not\nrun gh".into()), false, 0);
        assert_eq!(why, "       CI: cannot be read: could not\\nrun gh\n");
        assert_eq!(age(0, 3 * 86_400), "3d");
    }
}
