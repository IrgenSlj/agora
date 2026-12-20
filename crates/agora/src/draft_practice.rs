//! `agora draft practice [REPO...]`: build, test and agent habits read from each repository's
//! own files (gear 2).
//!
//! Each rule reads text the repository holds: the workspace manifest, the toolchain file, the
//! agent instructions, the CI workflows and each crate's `tests/` folder. Nothing is built or
//! run, and nothing is followed through a link. A rule with nothing to read says "unknown",
//! never "ok". The reasons are in `docs/practice.md`.

use std::path::Path;

/// The rules in print order, each with what it keeps.
pub(crate) const RULES: [(&str, &str); 7] = [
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
    ("ci-cancel", "a newer push replaces a CI run still going"),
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
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum State {
    Ok,
    Fix,
    Unknown,
}

/// One rule's answer for one repository.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Finding {
    pub rule: &'static str,
    pub state: State,
    pub note: String,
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
    Files {
        manifest: text(&root.join("Cargo.toml")),
        toolchain: plain(&root.join("rust-toolchain.toml")) || plain(&root.join("rust-toolchain")),
        agents: text(&root.join("AGENTS.md")),
        workflows,
        tests,
    }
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
        ci_cancel(&f.workflows),
        ci_pins(&f.workflows),
    ];
    RULES
        .iter()
        .zip(answers)
        .map(|(&(rule, _), (state, note))| Finding { rule, state, note })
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
            let (word, slot) = match f.state {
                State::Fix => ("fix", 0),
                State::Unknown => ("unknown", 1),
                State::Ok => ("ok", 2),
            };
            counts[slot] += 1;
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
                "PRACTICE  1 repository, 7 rules\nr\n  ok       dev-debug    debug = 0\n"
            ),
            "{out}"
        );
        assert!(out.contains("fix 0 · unknown 4 · ok 3\n"), "{out}");
        let bare = render(&[("r".into(), assess(&Files::default()))]);
        assert!(bare.contains("fix 0 · unknown 7 · ok 0\n"), "{bare}");
        assert!(
            out.ends_with("  ci-pins      CI actions pinned to a commit, never a movable tag\n")
        );
    }
}
