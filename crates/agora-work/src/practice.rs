//! The rules of `agora practice`: each reads the files `agora-source` hands over and answers
//! ok, fix or unknown. A rule with nothing to read says "unknown", never "ok". The reasons are
//! in `docs/practice.md`.

use agora_model::{Fact, json};
pub use agora_source::practice::Files;

mod ci;
mod features;
use ci::{ci_advice, ci_cancel, ci_deploy_path, ci_pins};
pub use ci::{deploy_workflows, test_workflows};
use features::feature_split;

/// A sweep either runs the usual checks, measures a build change, or also verifies
/// that a file move preserves the code.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// Run the usual checks.
    Check,
    /// Measure the build before and after.
    Measure,
    /// Verify that the move keeps the code.
    Move,
}

/// One row binds the explanation, evidence and sweep instructions to the same id.
pub struct Rule {
    /// The stable name, as `agora sweep` takes it.
    pub id: &'static str,
    /// What the rule keeps, in one line.
    pub keeps: &'static str,
    /// How a sweep checks the change.
    pub change: Change,
    check: fn(&Files) -> (Answer, Option<usize>),
}

/// Every rule, in the order it is shown.
pub const RULES: &[Rule] = &[
    Rule {
        id: "dev-debug",
        keeps: "dev builds keep line tables only: faster links, smaller target",
        change: Change::Measure,
        check: |f| (dev_debug(f.manifest.as_deref()), None),
    },
    Rule {
        id: "toolchain",
        keeps: "one pinned toolchain: the same compiler on every machine",
        change: Change::Measure,
        check: |f| (toolchain(f.manifest.is_some(), f.toolchain), None),
    },
    Rule {
        id: "test-files",
        keeps: "few test binaries: each links alone and is scanned on first run",
        change: Change::Move,
        check: |f| {
            (
                test_files(&f.tests),
                Some(f.tests.iter().map(|(_, n)| n).sum()),
            )
        },
    },
    Rule {
        id: "empty-tests",
        keeps: "no empty test program: a target without a test says test = false",
        change: Change::Measure,
        check: |f| {
            let (answer, count) = empty_tests(&f.targets);
            (answer, Some(count))
        },
    },
    Rule {
        id: "feature-split",
        keeps: "a crate's features turned on in one place: each package set builds it once",
        change: Change::Check,
        check: |f| {
            let (answer, count) = feature_split(&f.members);
            (answer, Some(count))
        },
    },
    Rule {
        id: "quiet-check",
        keeps: "tests in the check command run quietly: failures and totals only",
        change: Change::Check,
        check: |f| (quiet_check(f.agents.as_deref()), None),
    },
    Rule {
        id: "full-run",
        keeps: "the check command runs every test binary, past a failing one",
        change: Change::Check,
        check: |f| (full_run(f.agents.as_deref()), None),
    },
    Rule {
        id: "rules-size",
        keeps: "agent instructions stay small: every request reads them again",
        change: Change::Check,
        check: |f| (rules_size(f.agents.as_deref()), None),
    },
    Rule {
        id: "file-size",
        keeps: "files an agent reads whole: under 1000 lines and 40 KiB",
        change: Change::Move,
        check: |f| {
            (
                file_size(&f.sizes),
                Some(f.sizes.iter().filter(too_big).count()),
            )
        },
    },
    Rule {
        id: "ci-cancel",
        keeps: "a newer push replaces a CI run still going",
        change: Change::Check,
        check: |f| (ci_cancel(&f.workflows), None),
    },
    Rule {
        id: "ci-advice",
        keeps: "lints and supply-chain checks run in their own workflow, where a red shows",
        change: Change::Check,
        check: |f| (ci_advice(&f.workflows), None),
    },
    Rule {
        id: "ci-deploy-path",
        keeps: "a deploy waits on fast checks only; slow suites run beside it",
        change: Change::Check,
        check: |f| (ci_deploy_path(&f.workflows), None),
    },
    Rule {
        id: "ci-pins",
        keeps: "CI actions pinned to a commit, never a movable tag",
        change: Change::Check,
        check: |f| (ci_pins(&f.workflows), None),
    },
];

/// A crate with more integration-test files than this is named.
const MOST_TEST_FILES: usize = 3;
/// The shared rules' cap on agent instructions.
const MOST_RULE_BYTES: usize = 32 * 1024;
/// A hand-written file past either limit is too big for an agent to read whole.
const MOST_LINES: usize = 1000;
const MOST_FILE_BYTES: u64 = 40 * 1024;
/// What a rule answers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    /// The repository keeps the rule.
    Ok,
    /// Something to change.
    Fix,
    /// Nothing to read.
    Unknown,
}

impl State {
    /// The word shown and logged.
    pub fn word(self) -> &'static str {
        match self {
            State::Ok => "ok",
            State::Fix => "fix",
            State::Unknown => "unknown",
        }
    }
}

/// One rule's answer for one repository.
#[derive(Debug, PartialEq, Eq)]
pub struct Finding {
    /// The rule's id.
    pub rule: &'static str,
    /// Its answer.
    pub state: State,
    /// What it saw, or what to change.
    pub note: String,
    /// Measured test files, empty tests, feature splits or oversized files, where available.
    pub count: Option<usize>,
}

/// Every rule's answer, in the order of `RULES`.
pub fn assess(f: &Files) -> Vec<Finding> {
    RULES
        .iter()
        .map(|rule| {
            let ((state, note), count) = (rule.check)(f);
            Finding {
                rule: rule.id,
                state,
                note,
                count: count.filter(|_| state != State::Unknown),
            }
        })
        .collect()
}

/// Each answer as a fact on its repository, so the log keeps it and `diff` and the brief show a
/// rule that moved. The value is the state, with the count while it is `fix`: `fix 57`.
pub fn facts(repo: &str, findings: &[Finding], at: &str) -> Vec<Fact> {
    findings
        .iter()
        .map(|f| {
            let value = match (f.state, f.count) {
                (State::Fix, Some(n)) => format!("fix {n}"),
                (state, _) => state.word().to_owned(),
            };
            let key = format!("practice.{}", f.rule);
            Fact::new(&format!("repo:{repo}"), &key, json!(value), "practice", at)
        })
        .collect()
}

type Answer = (State, String);

fn dev_debug(manifest: Option<&str>) -> Answer {
    let Some(manifest) = manifest else {
        return (State::Unknown, "no Cargo.toml at the root".into());
    };
    let mut in_dev = false;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            in_dev = line == "[profile.dev]";
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if in_dev && key.trim() == "debug" {
            let value = value.split('#').next().unwrap_or("").trim();
            let low = [
                "\"line-tables-only\"",
                "\"line-directives-only\"",
                "\"limited\"",
                "\"none\"",
                "0",
                "1",
                "false",
            ];
            return if low.contains(&value) {
                (State::Ok, format!("debug = {value}"))
            } else {
                (
                    State::Fix,
                    format!("debug = {value}: use \"line-tables-only\""),
                )
            };
        }
    }
    (
        State::Fix,
        "full debug info: add debug = \"line-tables-only\" under [profile.dev]".into(),
    )
}

fn toolchain(rust: bool, pinned: bool) -> Answer {
    if !rust {
        (State::Unknown, "no Cargo.toml at the root".into())
    } else if pinned {
        (State::Ok, "rust-toolchain.toml".into())
    } else {
        (
            State::Fix,
            "no rust-toolchain.toml: each machine picks its own compiler".into(),
        )
    }
}

fn test_files(tests: &[(String, usize)]) -> Answer {
    if tests.is_empty() {
        return (State::Unknown, "no crates on the map".into());
    }
    let total: usize = tests.iter().map(|(_, n)| n).sum();
    let mut many: Vec<&(String, usize)> =
        tests.iter().filter(|(_, n)| *n > MOST_TEST_FILES).collect();
    many.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    if many.is_empty() {
        return (
            State::Ok,
            format!("{total} in all; none above {MOST_TEST_FILES} in one crate"),
        );
    }
    let named: Vec<String> = many
        .iter()
        .take(3)
        .map(|(c, n)| format!("{c} {n}"))
        .collect();
    let more = match many.len() {
        0..=3 => String::new(),
        n => format!(" and {} more", n - 3),
    };
    (
        State::Fix,
        format!(
            "{total} in all; {}{more}: fold fast ones into tests/<name>/main.rs",
            named.join(", ")
        ),
    )
}

/// The check command is the instruction line that tests the whole workspace; one-crate
/// examples do not count. No such line is an answer of its own.
fn test_runs(agents: Option<&str>) -> Result<Vec<&str>, Answer> {
    let Some(agents) = agents else {
        return Err((State::Unknown, "no AGENTS.md".into()));
    };
    let runs: Vec<&str> = agents
        .lines()
        .filter(|l| l.contains("cargo test") && l.contains("--workspace"))
        .collect();
    if runs.is_empty() {
        return Err((
            State::Unknown,
            "AGENTS.md runs no cargo test --workspace".into(),
        ));
    }
    Ok(runs)
}

/// Whether a command line holds one of these words.
fn has_word(line: &str, words: &[&str]) -> bool {
    line.split(|c: char| c.is_whitespace() || c == '`')
        .any(|w| words.contains(&w))
}

fn quiet_check(agents: Option<&str>) -> Answer {
    let runs = match test_runs(agents) {
        Ok(runs) => runs,
        Err(answer) => return answer,
    };
    if runs.iter().all(|l| has_word(l, &["-q", "--quiet"])) {
        (State::Ok, "cargo test -q".into())
    } else {
        (
            State::Fix,
            "cargo test prints a line per test: add -q".into(),
        )
    }
}

/// Cargo stops at the first test binary that fails, so one failing test hides the rest.
fn full_run(agents: Option<&str>) -> Answer {
    let runs = match test_runs(agents) {
        Ok(runs) => runs,
        Err(answer) => return answer,
    };
    if runs.iter().all(|l| has_word(l, &["--no-fail-fast"])) {
        (State::Ok, "cargo test --no-fail-fast".into())
    } else {
        (
            State::Fix,
            "one failing test binary hides the rest: add --no-fail-fast".into(),
        )
    }
}

fn rules_size(agents: Option<&str>) -> Answer {
    let Some(agents) = agents else {
        return (State::Unknown, "no AGENTS.md".into());
    };
    let kib = agents.len().div_ceil(1024);
    let note = format!("AGENTS.md {kib} KiB, about {} tokens", agents.len() / 4);
    if agents.len() <= MOST_RULE_BYTES {
        (State::Ok, note)
    } else {
        (State::Fix, format!("{note}: keep it under 32 KiB"))
    }
}

fn file_size(sizes: &[(String, usize, u64)]) -> Answer {
    if sizes.is_empty() {
        return (State::Unknown, "no Rust or Markdown files".into());
    }
    let mut big: Vec<&(String, usize, u64)> = sizes.iter().filter(too_big).collect();
    let limit = format!("{MOST_LINES} lines or {} KiB", MOST_FILE_BYTES / 1024);
    if big.is_empty() {
        return (
            State::Ok,
            format!("{} read; none over {limit}", sizes.len()),
        );
    }
    big.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    let named: Vec<String> = big
        .iter()
        .take(2)
        .map(|(path, lines, _)| format!("{path} {lines} lines"))
        .collect();
    (
        State::Fix,
        format!(
            "{} of {} over {limit}, largest {}: split by responsibility",
            big.len(),
            sizes.len(),
            named.join(", ")
        ),
    )
}

fn too_big((_, lines, bytes): &&(String, usize, u64)) -> bool {
    *lines > MOST_LINES || *bytes > MOST_FILE_BYTES
}

/// The answer for the targets read, each with whether it needs the line, and their count.
fn empty_tests(targets: &[(String, bool)]) -> (Answer, usize) {
    if targets.is_empty() {
        return ((State::Unknown, "no crates on the map".into()), 0);
    }
    let empty: Vec<&str> = targets
        .iter()
        .filter(|(_, empty)| *empty)
        .map(|(name, _)| name.as_str())
        .collect();
    let answer = if empty.is_empty() {
        let note = format!("{} targets; none starts an empty test", targets.len());
        (State::Ok, note)
    } else {
        let named = empty[..empty.len().min(3)].join(", ");
        let more = match empty.len() {
            0..=3 => String::new(),
            n => format!(" and {} more", n - 3),
        };
        let note = format!("{named}{more}: no test inside, so say test = false");
        (State::Fix, note)
    };
    (answer, empty.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_ids_are_unique_and_missing_evidence_has_no_count() {
        let missing = assess(&Files::default());
        let names: std::collections::BTreeSet<_> = missing.iter().map(|f| f.rule).collect();
        assert_eq!(names.len(), RULES.len());
        assert!(
            missing
                .iter()
                .all(|f| f.state == State::Unknown && f.count.is_none())
        );
        let files = Files {
            tests: vec![("app".into(), 0)],
            ..Files::default()
        };
        let findings = assess(&files);
        let tests = findings.iter().find(|f| f.rule == "test-files").unwrap();
        assert_eq!((tests.state, tests.count), (State::Ok, Some(0)));
    }

    #[test]
    fn facts_keep_each_state_and_the_count_while_it_is_fix() {
        let files = Files {
            tests: vec![("a".into(), 5)],
            ..Files::default()
        };
        let facts = facts("r", &assess(&files), "t");
        assert_eq!(facts.len(), RULES.len());
        let value = |rule: &str| {
            let f = facts.iter().find(|f| f.key == format!("practice.{rule}"));
            f.and_then(|f| f.value.as_str()).map(str::to_owned)
        };
        assert!(facts.iter().all(|f| f.subject == "repo:r"));
        assert_eq!(value("test-files").as_deref(), Some("fix 5"));
        assert_eq!(value("dev-debug").as_deref(), Some("unknown"));
        assert_eq!(value("ci-pins").as_deref(), Some("unknown"));
    }

    #[test]
    fn dev_debug_reads_only_the_dev_profile() {
        let m = "[profile.release]\ndebug = 0\n[profile.dev]\nopt-level = 0\n";
        assert_eq!(dev_debug(Some(m)).0, State::Fix);
        let m = "[profile.dev]\ndebug = \"line-tables-only\" # panics keep lines\n";
        assert_eq!(
            dev_debug(Some(m)),
            (State::Ok, "debug = \"line-tables-only\"".into())
        );
        assert_eq!(
            dev_debug(Some("[profile.dev]\ndebug = true\n")).0,
            State::Fix
        );
        assert_eq!(dev_debug(None).0, State::Unknown);
    }

    #[test]
    fn test_files_names_the_crates_with_most() {
        let t = |v: &[(&str, usize)]| {
            v.iter()
                .map(|(c, n)| (c.to_string(), *n))
                .collect::<Vec<_>>()
        };
        assert_eq!(test_files(&t(&[("a", 3), ("b", 1)])).0, State::Ok);
        let (state, note) = test_files(&t(&[("a", 4), ("b", 9), ("c", 5), ("d", 6), ("e", 7)]));
        assert_eq!(state, State::Fix);
        assert!(
            note.starts_with("31 in all; b 9, e 7, d 6 and 2 more"),
            "{note}"
        );
    }

    #[test]
    fn quiet_check_needs_every_test_run_quiet() {
        let loud = "**Check:** `cargo test --workspace`\n";
        assert_eq!(quiet_check(Some(loud)).0, State::Fix);
        let quiet = "`cargo clippy -q && cargo test --workspace -q`\n";
        assert_eq!(quiet_check(Some(quiet)).0, State::Ok);
        assert_eq!(quiet_check(Some("`cargo xtask check`")).0, State::Unknown);
        let example = "cargo test -p one --test loop   # one file\n";
        assert_eq!(quiet_check(Some(example)).0, State::Unknown);
    }

    #[test]
    fn full_run_needs_every_test_run_to_finish() {
        let stops = "**Check:** `cargo test --workspace -q`\n";
        assert_eq!(full_run(Some(stops)).0, State::Fix);
        let full = "`cargo clippy -q && cargo test --workspace -q --no-fail-fast`\n";
        assert_eq!(full_run(Some(full)).0, State::Ok);
        assert_eq!(full_run(Some("`cargo xtask check`")).0, State::Unknown);
        assert_eq!(full_run(None).0, State::Unknown);
    }

    #[test]
    fn rules_size_counts_bytes() {
        assert_eq!(
            rules_size(Some(&"x".repeat(2048))),
            (State::Ok, "AGENTS.md 2 KiB, about 512 tokens".into())
        );
        assert_eq!(
            rules_size(Some(&"x".repeat(MOST_RULE_BYTES + 1))).0,
            State::Fix
        );
    }

    #[test]
    fn file_size_names_the_largest() {
        assert_eq!(file_size(&[]).0, State::Unknown);
        let fits = ("a.rs".to_string(), MOST_LINES, MOST_FILE_BYTES);
        assert_eq!(
            file_size(std::slice::from_ref(&fits)),
            (State::Ok, "1 read; none over 1000 lines or 40 KiB".into())
        );
        let long = ("b.rs".to_string(), MOST_LINES + 1, 10);
        let wide = ("docs/c.md".to_string(), 10, MOST_FILE_BYTES + 1);
        assert_eq!(
            file_size(&[fits, long, wide]),
            (
                State::Fix,
                "2 of 3 over 1000 lines or 40 KiB, largest docs/c.md 10 lines, b.rs 1001 lines: \
                 split by responsibility"
                    .into()
            )
        );
    }

    #[test]
    fn the_answer_names_three_and_counts_the_rest() {
        assert_eq!(empty_tests(&[]).0.0, State::Unknown);
        let t = |n: usize| -> Vec<(String, bool)> {
            (0..5).map(|i| (format!("c{i} lib"), i < n)).collect()
        };
        assert_eq!(
            empty_tests(&t(0)),
            (
                (State::Ok, "5 targets; none starts an empty test".into()),
                0
            )
        );
        let ((state, note), count) = empty_tests(&t(4));
        assert_eq!((state, count), (State::Fix, 4));
        assert_eq!(
            note,
            "c0 lib, c1 lib, c2 lib and 1 more: no test inside, so say test = false"
        );
    }
}
