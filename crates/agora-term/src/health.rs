//! The `agora health` text: a block per repository, what to look at first at the top.

use crate::one_line;
use agora_work::health::{Health, RULES, Size};
use agora_work::measured::Measured;
use agora_work::runs::{Last, Said};

/// How many places of a rule the page of several repositories, or of one, names.
const FEW: usize = 1;
const MORE: usize = 3;

/// What the last CI runs said: none for a repository with no address, or why they were not read.
pub type Ci = Result<Option<Vec<Last>>, String>;

/// What `agora health` shows of one repository.
pub struct HealthPage {
    /// The repository's name.
    pub repo: String,
    /// What the rules found.
    pub health: Health,
    /// The last CI runs.
    pub ci: Ci,
    /// The last saved measurement, if there is one, or why it was not read.
    pub measured: Result<Option<Measured>, String>,
}

/// One block per repository; with `full`, every place. `now` is in seconds since 1970.
pub fn render_health(all: &[HealthPage], full: bool, now: u64) -> String {
    let most = match all.len() {
        _ if full => usize::MAX,
        1 => MORE,
        _ => FEW,
    };
    let mut out = String::new();
    for (at, page) in all.iter().enumerate() {
        if at > 0 {
            out.push('\n');
        }
        let HealthPage { repo, health, .. } = page;
        let t = health.tests;
        out.push_str(&format!(
            "HEALTH  {}  {} tests: {} beside the code, {} in files of their own, {} in tests/\n",
            one_line(repo),
            t.beside + t.own_file + t.folder,
            t.beside,
            t.own_file,
            t.folder
        ));
        out.push_str(&render_size(health.size));
        out.push_str(&render_ci(&page.ci, full, now));
        out.push_str(&render_measured(&page.measured, most > FEW, now));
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

/// How much code ships, and the share of it in long functions.
fn render_size(size: Size) -> String {
    let share = 100.0 * size.in_long as f64 / size.lines.max(1) as f64;
    let lines = size.lines;
    format!(" code  {lines} lines without tests, {share:.1}% of them in long functions\n")
}

/// A line for each workflow that is not green, with the run to open, and one for the green ones:
/// with `full` each by its name.
fn render_ci(ci: &Ci, full: bool, now: u64) -> String {
    let last = match ci {
        Ok(None) => return "       CI: no address on GitHub\n".into(),
        Err(e) => return format!("       CI: cannot be read: {}\n", one_line(e)),
        Ok(Some(last)) if last.is_empty() => return "       CI: no run in two weeks\n".into(),
        Ok(Some(last)) => last,
    };
    let mut out = String::new();
    let mut green = Vec::new();
    let mut oldest = None;
    for run in last {
        match not_green(run, now) {
            Some((word, line)) => out.push_str(&format!("{word:>5}  {line}\n")),
            None => {
                green.push(format!("{} {}", name(run), age(run.at, now)));
                oldest = oldest.into_iter().chain([run.at]).min();
            }
        }
    }
    if full && !green.is_empty() {
        out.push_str(&format!("green  {} ago\n", green.join(", ")));
    } else if let Some(oldest) = oldest {
        let runs = match green.len() {
            1 => "1 last CI run, it ended".into(),
            n => format!("{n} last CI runs, the oldest ended"),
        };
        out.push_str(&format!("green  {runs} {} ago\n", age(oldest, now)));
    }
    out
}

/// The last measurement: its age, commit and file, then its numbers, then with `tests` the slowest
/// tests. A number the file does not hold says so.
fn render_measured(last: &Result<Option<Measured>, String>, tests: bool, now: u64) -> String {
    let last = match last {
        Ok(None) => {
            return "       not measured: scripts/measure.sh in Agora's checkout does it\n".into();
        }
        Err(e) => return format!("       measurements: cannot be read: {}\n", one_line(e)),
        Ok(Some(last)) => last,
    };
    let time = |ms: Option<u64>| ms.map_or("not measured".into(), seconds);
    let old = match last.old(now) {
        true => ", over two weeks: measure again",
        false => "",
    };
    let busy = match last.load_percent {
        Some(load) if last.busy() => format!(", on a busy computer (load {load}%): too long"),
        _ => String::new(),
    };
    let edit = last.rebuild.as_ref().map(|(ms, _)| *ms);
    let failed = match last.failed {
        Some(0) => String::new(),
        Some(n) => format!(" ({n} failed)"),
        None => " (passed or failed: not known)".into(),
    };
    let mut out = format!(
        " time  clean build {}, after one edit {}, tests {}{failed}\n       {} ago{old}{busy}; commit {}, {}\n",
        time(last.clean_build_ms),
        time(edit),
        time(last.tests_ms),
        age(last.at, now),
        one_line(&last.commit),
        one_line(&last.path),
    );
    if tests && !last.slowest.is_empty() {
        out.push_str("       slowest tests:\n");
        for (ms, name) in &last.slowest {
            out.push_str(&format!("       {:>7}  {}\n", seconds(*ms), one_line(name)));
        }
    }
    out
}

/// Milliseconds as seconds with one decimal: `35.2 s`.
fn seconds(ms: u64) -> String {
    let tenths = (ms + 50) / 100;
    format!("{}.{} s", tenths / 10, tenths % 10)
}

/// A workflow and what starts it, in plain words.
fn name(run: &Last) -> String {
    one_line(&format!("{} {}", run.workflow, started_by(&run.event)))
}

/// What started a run, in plain words.
pub fn started_by(event: &str) -> &str {
    match event {
        "push" => "on a push",
        "schedule" => "on a timer",
        "workflow_dispatch" => "by hand",
        "workflow_run" => "after another",
        other => other,
    }
}

/// A run that is not green in one line, after `red` or `none`: its age, how long it has been so
/// or why it says nothing, and the command that opens it.
pub fn not_green(run: &Last, now: u64) -> Option<(&'static str, String)> {
    let (word, how) = match run.said {
        Said::Green => return None,
        Said::Red(0 | 1) => ("red", String::new()),
        Said::Red(n) => ("red", format!(", {n} in a row")),
        Said::Cancelled => ("none", ", stopped by hand or at its time limit".into()),
        Said::NoMachine => ("none", ", GitHub had no computer free".into()),
    };
    let before = match run.green {
        Some(at) => format!("last green {} ago", age(at, now)),
        None => "no green one read".into(),
    };
    let (name, when) = (name(run), age(run.at, now));
    let line = format!("{name}: {when} ago{how}, {before}; gh run view {}", run.id);
    Some((word, line))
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

    fn page(name: &str, count: usize) -> HealthPage {
        HealthPage {
            repo: name.into(),
            health: health(count),
            ci: Ok(None),
            measured: Ok(None),
        }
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
            size: Size {
                lines: 2000,
                in_long: 186,
            },
        }
    }

    #[test]
    fn a_page_names_the_first_places_and_how_many_are_left() {
        let one = render_health(&[page("r", 5)], false, 0);
        assert_eq!(one.matches("src/a.rs:").count(), 3, "{one}");
        assert!(one.contains("    5  unused"), "{one}");
        let code = "\n code  2000 lines without tests, 9.3% of them in long functions\n";
        assert!(one.contains(code), "{one}");
        assert!(one.contains("and 2 more: --full"), "{one}");
        assert!(
            one.contains("    0  debug-only, long-functions, module-loops, long-tests"),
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
    fn a_measurement_names_its_file_and_age_and_says_what_is_missing_or_old() {
        let day = 86_400;
        let mut last = Measured {
            path: "lab/measure/last\x1b.txt".into(),
            at: day,
            commit: "abc".into(),
            clean_build_ms: Some(35_249),
            failed: Some(0),
            tests_ms: Some(950),
            slowest: vec![(1_250, "a b".into())],
            ..Measured::default()
        };
        let show = |last: &Measured, now| render_measured(&Ok(Some(last.clone())), false, now);
        assert_eq!(
            show(&last, 4 * day),
            " time  clean build 35.2 s, after one edit not measured, tests 1.0 s\n       \
             3d ago; commit abc, lab/measure/last\\u{1b}.txt\n"
        );
        assert!(show(&last, 16 * day).contains("15d ago, over two weeks: measure again;"));
        last.load_percent = Some(100);
        assert!(!show(&last, day).contains("busy"));
        last.load_percent = Some(250);
        assert!(show(&last, day).contains("0m ago, on a busy computer (load 250%): too long;"));
        last.failed = Some(2);
        assert!(show(&last, day).contains("tests 1.0 s (2 failed)\n"));
        let tests = render_measured(&Ok(Some(last)), true, day);
        assert!(
            tests.ends_with("       slowest tests:\n         1.3 s  a b\n"),
            "{tests}"
        );
        assert!(render_measured(&Ok(None), true, day).starts_with("       not measured"));
    }

    #[test]
    fn a_red_run_names_its_age_and_the_run_to_open_and_green_ones_share_a_line() {
        let hour = 3600;
        let last = |event: &str, said, at, green| Last {
            workflow: "check\x1b".into(),
            event: event.into(),
            id: 12,
            at,
            said,
            green,
        };
        let runs = Ok(Some(vec![
            last("workflow_dispatch", Said::Red(2), 10 * hour, Some(hour)),
            last("schedule", Said::Red(1), 11 * hour, None),
            last("release", Said::Cancelled, 12 * hour, Some(hour)),
            last("tag", Said::NoMachine, 13 * hour, None),
            last("push", Said::Green, 21 * hour - 300, Some(0)),
            last("workflow_run", Said::Green, 20 * hour, Some(0)),
        ]));
        assert_eq!(
            render_ci(&runs, true, 21 * hour),
            "  red  check\\u{1b} by hand: 11h ago, 2 in a row, last green 20h ago; gh run view 12\n\
             \x20 red  check\\u{1b} on a timer: 10h ago, no green one read; gh run view 12\n\
             \x20none  check\\u{1b} release: 9h ago, stopped by hand or at its time limit, last green 20h ago; gh run view 12\n\
             \x20none  check\\u{1b} tag: 8h ago, GitHub had no computer free, no green one read; gh run view 12\n\
             green  check\\u{1b} on a push 5m, check\\u{1b} after another 1h ago\n"
        );
        let short = render_ci(&runs, false, 21 * hour);
        assert!(short.ends_with("\ngreen  2 last CI runs, the oldest ended 1h ago\n"));
        let why = render_ci(&Err("could not\nrun gh".into()), false, 0);
        assert_eq!(why, "       CI: cannot be read: could not\\nrun gh\n");
        assert_eq!(age(0, 3 * 86_400), "3d");
    }
}
