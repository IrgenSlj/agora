//! `agora draft practice [REPO...]`: build, test and agent habits read from each repository's
//! own files (gear 2).
//!
//! Each rule reads text the repository holds: the workspace manifest, the toolchain file, the
//! agent instructions, the CI workflows, each crate's Rust files and the Markdown docs. Nothing is built or
//! run, and nothing is followed through a link. A rule with nothing to read says "unknown",
//! never "ok". The reasons are in `docs/practice.md`.

use agora_model::{Fact, json};
use std::path::Path;

/// The rules in print order, each with what it keeps.
pub(crate) const RULES: [(&str, &str); 9] = [
    (
        "dev-debug",
        "dev builds keep line tables only: faster links, smaller target",
    ),
    (
        "toolchain",
        "one pinned toolchain: the same compiler on every machine",
    ),
    (
        "test-files",
        "few test binaries: each links alone and is scanned on first run",
    ),
    (
        "quiet-check",
        "tests in the check command run quietly: failures and totals only",
    ),
    (
        "rules-size",
        "agent instructions stay small: every request reads them again",
    ),
    (
        "file-size",
        "files an agent reads whole: under 1000 lines and 40 KiB",
    ),
    ("ci-cancel", "a newer push replaces a CI run still going"),
    (
        "ci-advice",
        "lints and supply-chain checks advise on a push until a product ships",
    ),
    (
        "ci-pins",
        "CI actions pinned to a commit, never a movable tag",
    ),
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
pub(crate) struct Files {
    pub manifest: Option<String>,
    pub toolchain: bool,
    pub agents: Option<String>,
    /// CI workflows: file name and text.
    pub workflows: Vec<(String, String)>,
    /// Integration-test files per crate, as Cargo finds them: `tests/*.rs` and `tests/*/main.rs`.
    pub tests: Vec<(String, usize)>,
    /// Hand-written files: each crate's Rust files and the Markdown at the root and in `docs/`,
    /// with their lines and bytes.
    pub sizes: Vec<(String, usize, u64)>,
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
    /// What a sweep brings down, for the rules that count: test files in all, files too big.
    pub count: Option<usize>,
}

/// Reads what the rules need from one repository. Links, folders that cannot be listed and
/// files over 1 MiB count as absent.
pub(crate) fn read(root: &Path, crates: &[(String, String)]) -> Files {
    let workflows = list(&root.join(".github/workflows"))
        .into_iter()
        .filter(|n| n.ends_with(".yml") || n.ends_with(".yaml"))
        .filter_map(|n| Some((n.clone(), text(&root.join(".github/workflows").join(&n))?)))
        .collect();
    let tests = crates
        .iter()
        .map(|(name, dir)| {
            let folder = root.join(dir).join("tests");
            let n = list(&folder)
                .iter()
                .filter(|e| {
                    let p = folder.join(e);
                    (e.ends_with(".rs") && plain(&p)) || plain(&p.join("main.rs"))
                })
                .count();
            (name.clone(), n)
        })
        .collect();
    let mut sizes = std::collections::BTreeMap::new();
    for (_, dir) in crates {
        walk(root, &root.join(dir), "rs", 0, &mut sizes);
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
        true => std::fs::read(path).map_or(0, |b| b.iter().filter(|&&c| c == b'\n').count()),
        false => 0,
    };
    let name = path.strip_prefix(root).unwrap_or(path);
    out.insert(name.to_string_lossy().into_owned(), (lines, bytes));
}

/// A regular file, not reached through a link.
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
    if !std::fs::symlink_metadata(folder).is_ok_and(|m| m.is_dir()) {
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
pub(crate) fn assess(f: &Files) -> Vec<Finding> {
    let answers = [
        dev_debug(f.manifest.as_deref()),
        toolchain(f.manifest.is_some(), f.toolchain),
        test_files(&f.tests),
        quiet_check(f.agents.as_deref()),
        rules_size(f.agents.as_deref()),
        file_size(&f.sizes),
        ci_cancel(&f.workflows),
        ci_advice(&f.workflows),
        ci_pins(&f.workflows),
    ];
    let counts = [
        None,
        None,
        Some(f.tests.iter().map(|(_, n)| n).sum()),
        None,
        None,
        Some(f.sizes.iter().filter(too_big).count()),
        None,
        None,
        None,
    ];
    RULES
        .iter()
        .zip(answers)
        .zip(counts)
        .map(|((&(rule, _), (state, note)), count)| Finding {
            rule,
            state,
            note,
            count,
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
/// examples do not count.
fn quiet_check(agents: Option<&str>) -> Answer {
    let Some(agents) = agents else {
        return (State::Unknown, "no AGENTS.md".into());
    };
    let runs: Vec<&str> = agents
        .lines()
        .filter(|l| l.contains("cargo test") && l.contains("--workspace"))
        .collect();
    if runs.is_empty() {
        return (
            State::Unknown,
            "AGENTS.md runs no cargo test --workspace".into(),
        );
    }
    let quiet = |l: &&str| {
        l.split(|c: char| c.is_whitespace() || c == '`')
            .any(|w| w == "-q" || w == "--quiet")
    };
    if runs.iter().all(quiet) {
        (State::Ok, "cargo test -q".into())
    } else {
        (
            State::Fix,
            "cargo test prints a line per test: add -q".into(),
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

/// A workflow that runs on a push or a pull request.
fn on_push(text: &str) -> bool {
    text.lines()
        .any(|l| match l.trim_start().strip_prefix("on:") {
            Some(rest) => rest.contains("push") || rest.contains("pull_request"),
            None => {
                let l = l.trim_start();
                l.starts_with("push") || l.starts_with("pull_request")
            }
        })
}

fn ci_cancel(workflows: &[(String, String)]) -> Answer {
    if workflows.is_empty() {
        return (State::Unknown, "no CI workflows".into());
    }
    let pushed: Vec<&(String, String)> = workflows.iter().filter(|(_, t)| on_push(t)).collect();
    let open: Vec<&str> = pushed
        .iter()
        .filter(|(_, t)| {
            !t.lines()
                .any(|l| l.trim_start().starts_with("concurrency:"))
        })
        .map(|(n, _)| n.as_str())
        .collect();
    match (pushed.len(), open.len()) {
        (0, _) => (State::Ok, "no workflow runs on a push".into()),
        (n, 0) => (State::Ok, format!("{n} of {n} set concurrency")),
        (_, _) => (State::Fix, format!("no concurrency in {}", open.join(", "))),
    }
}

/// Lint and supply-chain steps in a pushed workflow advise: the step or its job sets
/// `continue-on-error`. A push then never waits on a lint; the scheduled run stays strict.
fn ci_advice(workflows: &[(String, String)]) -> Answer {
    if workflows.is_empty() {
        return (State::Unknown, "no CI workflows".into());
    }
    let pushed: Vec<&(String, String)> = workflows.iter().filter(|(_, t)| on_push(t)).collect();
    if pushed.is_empty() {
        return (State::Ok, "no workflow runs on a push".into());
    }
    let mut steps = 0;
    let mut strict = Vec::new();
    for (name, text) in pushed {
        let lines: Vec<&str> = text.lines().collect();
        let mut seen = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            let code = line.split('#').next().unwrap_or("");
            if !["cargo clippy", "cargo deny", "cargo-deny"]
                .iter()
                .any(|w| code.contains(w))
            {
                continue;
            }
            let Some(start) = step_start(&lines, i) else {
                continue;
            };
            if seen.contains(&start) {
                continue;
            }
            seen.push(start);
            steps += 1;
            if !advises(&lines, start) {
                strict.push(format!("{name}:{}", start + 1));
            }
        }
    }
    match (steps, strict.len()) {
        (0, _) => (State::Unknown, "no clippy or deny step on a push".into()),
        (n, 0) => (State::Ok, format!("{n} of {n} advise on a push")),
        (n, k) => (
            State::Fix,
            format!(
                "{k} of {n} block a push: {}; add continue-on-error: ${{{{ github.event_name == 'push' }}}}",
                strict.join(", ")
            ),
        ),
    }
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The line that opens the step holding line `at`: the nearest `- ` at or left of its indent.
fn step_start(lines: &[&str], at: usize) -> Option<usize> {
    let mut most = indent(lines[at]);
    for (i, line) in lines[..=at].iter().enumerate().rev() {
        if line.trim().is_empty() {
            continue;
        }
        if line.trim_start().starts_with("- ") && indent(line) <= most {
            return Some(i);
        }
        if indent(line) < most
            && !line.trim_start().starts_with('-')
            && line.trim_end().ends_with(':')
        {
            if line.trim() == "steps:" {
                return None;
            }
            most = indent(line);
        }
    }
    None
}

/// Whether the step opening at `start`, or the job above its `steps:`, sets
/// `continue-on-error` to anything but false.
fn advises(lines: &[&str], start: usize) -> bool {
    let sets = |line: &str| {
        let line = line.trim_start().trim_start_matches("- ");
        line.strip_prefix("continue-on-error:")
            .is_some_and(|v| v.trim() != "false")
    };
    let own = indent(lines[start]) + 2;
    let step = std::iter::once(lines[start]).chain(
        lines[start + 1..]
            .iter()
            .copied()
            .take_while(|l| l.trim().is_empty() || indent(l) >= own),
    );
    if step.filter(|l| indent(l) <= own).any(sets) {
        return true;
    }
    let Some(steps) = (0..start).rev().find(|&i| lines[i].trim() == "steps:") else {
        return false;
    };
    let key = indent(lines[steps]);
    (0..steps)
        .rev()
        .take_while(|&i| lines[i].trim().is_empty() || indent(lines[i]) >= key)
        .any(|i| indent(lines[i]) == key && sets(lines[i]))
}

fn ci_pins(workflows: &[(String, String)]) -> Answer {
    if workflows.is_empty() {
        return (State::Unknown, "no CI workflows".into());
    }
    let mut uses = 0;
    let mut loose = Vec::new();
    for (name, text) in workflows {
        for (i, line) in text.lines().enumerate() {
            let line = line.trim_start().trim_start_matches("- ");
            let Some(action) = line.strip_prefix("uses:") else {
                continue;
            };
            let action = action
                .split('#')
                .next()
                .unwrap_or("")
                .trim()
                .trim_matches(['"', '\'']);
            if action.starts_with("./") || action.starts_with("docker://") {
                continue;
            }
            uses += 1;
            let pinned = action
                .rsplit_once('@')
                .is_some_and(|(_, r)| r.len() == 40 && r.bytes().all(|b| b.is_ascii_hexdigit()));
            if !pinned {
                loose.push(format!("{name}:{}", i + 1));
            }
        }
    }
    match (uses, loose.len()) {
        (0, _) => (State::Ok, "no actions used".into()),
        (n, 0) => (State::Ok, format!("{n} of {n} pinned")),
        (n, k) => {
            let more = if k > 3 {
                format!(" and {} more", k - 3)
            } else {
                String::new()
            };
            (
                State::Fix,
                format!(
                    "{k} of {n} follow a tag: {}{more}",
                    loose[..k.min(3)].join(", ")
                ),
            )
        }
    }
}

/// One block per repository, the totals, then what each rule keeps.
pub(crate) fn render(all: &[(String, Vec<Finding>)]) -> String {
    let mut out = format!(
        "PRACTICE  {} repositor{}, {} rules\n",
        all.len(),
        if all.len() == 1 { "y" } else { "ies" },
        RULES.len()
    );
    let mut counts = [0usize; 3];
    for (repo, findings) in all {
        out.push_str(repo);
        out.push('\n');
        for f in findings {
            counts[match f.state {
                State::Fix => 0,
                State::Unknown => 1,
                State::Ok => 2,
            }] += 1;
            let word = f.state.word();
            out.push_str(&format!("  {word:7}  {:11}  {}\n", f.rule, f.note));
        }
    }
    out.push_str(&format!(
        "fix {} · unknown {} · ok {}\n",
        counts[0], counts[1], counts[2]
    ));
    for (rule, keeps) in RULES {
        out.push_str(&format!("  {rule:11}  {keeps}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wf(text: &str) -> Vec<(String, String)> {
        vec![("ci.yml".into(), text.into())]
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
    fn ci_cancel_asks_only_pushed_workflows() {
        assert_eq!(ci_cancel(&wf("on:\n  schedule:\n")).0, State::Ok);
        assert_eq!(
            ci_cancel(&wf("on:\n  push:\n")),
            (State::Fix, "no concurrency in ci.yml".into())
        );
        assert_eq!(
            ci_cancel(&wf("on: [push]\nconcurrency:\n  group: x\n")).0,
            State::Ok
        );
        assert_eq!(ci_cancel(&[]).0, State::Unknown);
    }

    #[test]
    fn ci_advice_wants_lints_to_advise_on_a_push() {
        let strict = "on: [push]\njobs:\n  lint:\n    steps:\n      - uses: actions/checkout@v4\n      - name: Clippy\n        run: cargo clippy -- -D warnings\n";
        assert_eq!(
            ci_advice(&wf(strict)),
            (
                State::Fix,
                "1 of 1 block a push: ci.yml:6; add continue-on-error: ${{ github.event_name == 'push' }}".into()
            )
        );
        let step = "on: [push]\njobs:\n  lint:\n    steps:\n      - name: Clippy\n        continue-on-error: ${{ github.event_name == 'push' }}\n        run: |\n          cargo clippy\n          # cargo deny later\n";
        let ok = (State::Ok, "1 of 1 advise on a push".to_string());
        assert_eq!(ci_advice(&wf(step)), ok);
        let job = "on:\n  push:\njobs:\n  deny:\n    continue-on-error: true\n    steps:\n      - uses: x/cargo-deny-action@v2\n  test:\n    steps:\n      - run: cargo test\n";
        assert_eq!(ci_advice(&wf(job)), ok);
        let off = "on: [push]\njobs:\n  lint:\n    continue-on-error: false\n    steps:\n      - run: cargo deny check\n";
        assert_eq!(ci_advice(&wf(off)).0, State::Fix);
        let none = "on: [push]\njobs:\n  t:\n    steps:\n      - run: cargo test\n";
        assert_eq!(ci_advice(&wf(none)).0, State::Unknown);
        assert_eq!(ci_advice(&wf("on:\n  schedule:\n")).0, State::Ok);
        assert_eq!(ci_advice(&[]).0, State::Unknown);
    }

    #[test]
    fn ci_pins_wants_a_full_commit() {
        let text = "steps:\n  - uses: actions/checkout@v4\n  - uses: a/b@0123456789abcdef0123456789abcdef01234567 # v1\n  - uses: ./local\n";
        assert_eq!(
            ci_pins(&wf(text)),
            (State::Fix, "1 of 2 follow a tag: ci.yml:2".into())
        );
        assert_eq!(ci_pins(&wf("steps:\n  - run: true\n")).0, State::Ok);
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
                "PRACTICE  1 repository, 9 rules\nr\n  ok       dev-debug    debug = 0\n"
            ),
            "{out}"
        );
        assert!(out.contains("fix 0 · unknown 6 · ok 3\n"), "{out}");
        let bare = render(&[("r".into(), assess(&Files::default()))]);
        assert!(bare.contains("fix 0 · unknown 9 · ok 0\n"), "{bare}");
        assert!(
            out.ends_with("  ci-pins      CI actions pinned to a commit, never a movable tag\n")
        );
    }
}
