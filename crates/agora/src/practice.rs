//! `agora practice [--json] [REPO...]`: build, test and agent habits read from each repository's
//! own files.
//!
//! Each rule reads text the repository holds: the workspace manifest, the toolchain file, the
//! agent instructions, the CI workflows, each crate's Rust files and the Markdown docs. Nothing is built or
//! run, and nothing is followed through a link. A rule with nothing to read says "unknown",
//! never "ok". The reasons are in `docs/practice.md`.

use crate::{Outcome, Scanned, Setup, cli::Args, print};
use agora_model::{
    Fact, Value,
    agora_json::{self, Object},
    json,
};
pub(crate) use agora_term::one_line;
use std::path::Path;

mod ci;
mod empty;
mod features;
pub(crate) use ci::test_workflows;
use ci::{ci_advice, ci_cancel, ci_deploy_path, ci_pins};
use empty::{empty_tests, may_test, targets};
use features::feature_split;

pub(crate) fn run(args: &Args, _: &Setup, scan: Scanned) -> Outcome {
    let report = answers(&scan);
    print(&if args.json {
        render_json(&report)
    } else {
        render(&report)
    })
}

/// All selected repositories, in configuration order.
pub(crate) fn answers(scan: &Scanned) -> Vec<(String, Vec<Finding>)> {
    scan.repos
        .iter()
        .map(|r| {
            let crates: Vec<(String, String)> = scan
                .graph
                .nodes()
                .iter()
                .filter(|n| n.id.is_crate() && n.id.repository() == Some(r.name.as_str()))
                .filter_map(|n| {
                    let dir = n.attrs.get("cargo.manifest_dir")?.as_str()?;
                    Some((n.name.clone(), dir.to_string()))
                })
                .collect();
            let files = read(&r.path, &crates);
            (r.name.clone(), assess(&files))
        })
        .collect()
}

/// Keep free-form notes and file paths out of the machine report.
fn render_json(all: &[(String, Vec<Finding>)]) -> String {
    let repos: Vec<Value> = all
        .iter()
        .map(|(name, findings)| {
            let findings: Vec<Value> = findings
                .iter()
                .map(|f| {
                    Value::Object(
                        Object::new()
                            .with("rule", f.rule)
                            .with("state", f.state.word())
                            .with("count", f.count),
                    )
                })
                .collect();
            Value::Object(Object::new().with("name", name).with("findings", findings))
        })
        .collect();
    let value = Value::Object(Object::new().with("v", 1u8).with("repos", repos));
    agora_json::to_string_pretty(&value) + "\n"
}

/// A sweep either runs the usual checks, measures a build change, or also verifies
/// that a file move preserves the code.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    Check,
    Measure,
    Move,
}

/// One row binds the explanation, evidence and sweep instructions to the same id.
pub(crate) struct Rule {
    pub id: &'static str,
    pub keeps: &'static str,
    pub change: Change,
    check: fn(&Files) -> (Answer, Option<usize>),
}

pub(crate) const RULES: &[Rule] = &[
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
/// Larger files are not read.
const MOST_BYTES: u64 = 1 << 20;
/// A hand-written file past either limit is too big for an agent to read whole.
const MOST_LINES: usize = 1000;
const MOST_FILE_BYTES: u64 = 40 * 1024;
/// How deep the walk for source files goes below a crate or `docs/`.
const MOST_DEPTH: usize = 8;

/// What one repository holds, read at the edge.
#[derive(Default)]
struct Files {
    manifest: Option<String>,
    toolchain: bool,
    agents: Option<String>,
    /// CI workflows: file name and text.
    workflows: Vec<(String, String)>,
    /// Integration-test files per crate, as Cargo finds them: `tests/*.rs` and `tests/*/main.rs`.
    tests: Vec<(String, usize)>,
    /// Each crate's own manifest: crate name and text.
    members: Vec<(String, String)>,
    /// Each crate's library and programs, and whether a full test starts it for nothing.
    targets: Vec<(String, bool)>,
    /// Hand-written files: each crate's Rust files and the Markdown at the root and in `docs/`,
    /// with their lines and bytes.
    sizes: Vec<(String, usize, u64)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum State {
    Ok,
    Fix,
    Unknown,
}

impl State {
    pub(crate) fn word(self) -> &'static str {
        match self {
            State::Ok => "ok",
            State::Fix => "fix",
            State::Unknown => "unknown",
        }
    }
}

/// One rule's answer for one repository.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Finding {
    pub rule: &'static str,
    pub state: State,
    pub note: String,
    /// Measured test files, empty tests, feature splits or oversized files, where available.
    pub count: Option<usize>,
}

/// Reads what the rules need from one repository. Links, folders that cannot be listed and
/// files over 1 MiB count as absent.
fn read(root: &Path, crates: &[(String, String)]) -> Files {
    let workflows = workflows(root);
    let crates: Vec<_> = crates
        .iter()
        .filter_map(|(name, dir)| Some((name, directory(root, dir)?)))
        .collect();
    let tests = crates
        .iter()
        .map(|&(name, ref dir)| {
            let folder = dir.join("tests");
            let n = list(&folder)
                .iter()
                .filter(|e| {
                    let p = folder.join(e);
                    (e.ends_with(".rs") && plain(&p))
                        || (is_directory(&p) && plain(&p.join("main.rs")))
                })
                .count();
            (name.clone(), n)
        })
        .collect();
    let members: Vec<(String, String)> = crates
        .iter()
        .filter_map(|&(name, ref dir)| Some((name.clone(), text(&dir.join("Cargo.toml"))?)))
        .collect();
    let mut found = Vec::new();
    for &(name, ref dir) in &crates {
        let Some((_, manifest)) = members.iter().find(|(n, _)| n == name) else {
            continue;
        };
        for t in targets(name, dir, manifest) {
            found.push((format!("{name} {}", t.name), !t.off && !may_test(&t.root)));
        }
    }
    let mut sizes = std::collections::BTreeMap::new();
    for (_, dir) in crates {
        walk(root, &dir, "rs", 0, &mut sizes);
    }
    for name in list(root).iter().filter(|n| n.ends_with(".md")) {
        let path = root.join(name);
        if let Ok(meta) = std::fs::symlink_metadata(&path)
            && meta.is_file()
        {
            measure(root, &path, meta.len(), &mut sizes);
        }
    }
    walk(root, &root.join("docs"), "md", 0, &mut sizes);
    Files {
        manifest: text(&root.join("Cargo.toml")),
        toolchain: plain(&root.join("rust-toolchain.toml")) || plain(&root.join("rust-toolchain")),
        agents: text(&root.join("AGENTS.md")),
        workflows,
        tests,
        members,
        targets: found,
        sizes: sizes.into_iter().map(|(p, (l, b))| (p, l, b)).collect(),
    }
}

type Sizes = std::collections::BTreeMap<String, (usize, u64)>;

/// Adds the files with this extension below `folder`; hidden folders, `target`, `node_modules`
/// and links are skipped.
fn walk(root: &Path, folder: &Path, ext: &str, depth: usize, out: &mut Sizes) {
    if depth > MOST_DEPTH {
        return;
    }
    for name in list(folder) {
        if name.starts_with('.') || name == "target" || name == "node_modules" {
            continue;
        }
        let path = folder.join(&name);
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.is_dir() {
            walk(root, &path, ext, depth + 1, out);
        } else if meta.is_file() && path.extension().is_some_and(|e| e == ext) {
            measure(root, &path, meta.len(), out);
        }
    }
}

/// One file's lines and bytes, under its path from the repository root. Lines are counted
/// only up to 1 MiB; past that the bytes alone are over the limit.
fn measure(root: &Path, path: &Path, bytes: u64, out: &mut Sizes) {
    let lines = match bytes <= MOST_BYTES {
        true => std::fs::read(path).map_or(0, |b| {
            b.iter().filter(|&&c| c == b'\n').count()
                + usize::from(!b.is_empty() && !b.ends_with(b"\n"))
        }),
        false => 0,
    };
    let name = path.strip_prefix(root).unwrap_or(path);
    out.insert(name.to_string_lossy().into_owned(), (lines, bytes));
}

/// Check each component before descending. Checking just the last one would
/// still allow a linked parent to redirect the read outside the repository.
/// The workflow files, as (file name, text), sorted by name.
pub(crate) fn workflows(root: &Path) -> Vec<(String, String)> {
    directory(root, ".github/workflows").map_or_else(Vec::new, |folder| {
        list(&folder)
            .into_iter()
            .filter(|n| n.ends_with(".yml") || n.ends_with(".yaml"))
            .filter_map(|name| text(&folder.join(&name)).map(|body| (name, body)))
            .collect()
    })
}

fn directory(root: &Path, relative: &str) -> Option<std::path::PathBuf> {
    use std::path::Component;
    let mut path = root.to_path_buf();
    for component in Path::new(relative).components() {
        match component {
            Component::CurDir => continue,
            Component::Normal(name) => path.push(name),
            _ => return None,
        }
        if !is_directory(&path) {
            return None;
        }
    }
    Some(path)
}

fn is_directory(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

/// A regular file in a directory already checked above.
fn plain(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file())
}

fn text(path: &Path) -> Option<String> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    (meta.is_file() && meta.len() <= MOST_BYTES)
        .then(|| std::fs::read_to_string(path).ok())
        .flatten()
}

/// The names in a real folder, sorted; none when it is missing or a link.
fn list(folder: &Path) -> Vec<String> {
    if !is_directory(folder) {
        return Vec::new();
    }
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .collect();
    names.sort();
    names
}

/// Every rule's answer, in the order of `RULES`.
fn assess(f: &Files) -> Vec<Finding> {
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
pub(crate) fn facts(repo: &str, findings: &[Finding], at: &str) -> Vec<Fact> {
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

/// One block per repository, the totals, then what each rule keeps.
fn render(all: &[(String, Vec<Finding>)]) -> String {
    let mut out = format!(
        "PRACTICE  {} repositor{}, {} rules\n",
        all.len(),
        if all.len() == 1 { "y" } else { "ies" },
        RULES.len()
    );
    let mut counts = [0usize; 3];
    for (repo, findings) in all {
        out.push_str(&one_line(repo));
        out.push('\n');
        for f in findings {
            counts[match f.state {
                State::Fix => 0,
                State::Unknown => 1,
                State::Ok => 2,
            }] += 1;
            let word = f.state.word();
            out.push_str(&format!(
                "  {word:7}  {:14}  {}\n",
                f.rule,
                one_line(&f.note)
            ));
        }
    }
    out.push_str(&format!(
        "fix {} · unknown {} · ok {}\n",
        counts[0], counts[1], counts[2]
    ));
    for rule in RULES {
        out.push_str(&format!("  {:14}  {}\n", rule.id, rule.keeps));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn practice_keeps_repository_text_on_one_terminal_line() {
        let f = Files {
            workflows: vec![("odd\n\x1b[0m.yml".into(), "on: push".into())],
            ..Files::default()
        };
        let report = render(&[("r".into(), assess(&f))]);
        assert!(!report.contains("odd\n") && !report.contains('\x1b'));
    }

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
    fn render_counts_and_explains() {
        let f = Files {
            manifest: Some("[profile.dev]\ndebug = 0\n".into()),
            toolchain: true,
            tests: vec![("a".into(), 1)],
            ..Files::default()
        };
        let out = render(&[("r".into(), assess(&f))]);
        assert!(
            out.starts_with(
                "PRACTICE  1 repository, 13 rules\nr\n  ok       dev-debug       debug = 0\n"
            ),
            "{out}"
        );
        assert!(out.contains("fix 0 · unknown 10 · ok 3\n"), "{out}");
        let bare = render(&[("r".into(), assess(&Files::default()))]);
        assert!(bare.contains("fix 0 · unknown 13 · ok 0\n"), "{bare}");
        assert!(
            out.ends_with("  ci-pins         CI actions pinned to a commit, never a movable tag\n")
        );
    }
}
