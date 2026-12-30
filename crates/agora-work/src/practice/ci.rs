//! The CI rules: each reads the workflow files as text.

use super::{Answer, State};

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

pub(super) fn ci_cancel(workflows: &[(String, String)]) -> Answer {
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

/// Lint and supply-chain steps that a push runs stand in `advice.yml` alone, with no
/// `continue-on-error`: a red shows there, and the run that must be green holds no lint.
pub(super) fn ci_advice(workflows: &[(String, String)]) -> Answer {
    if workflows.is_empty() {
        return (State::Unknown, "no CI workflows".into());
    }
    let pushed: Vec<&(String, String)> = workflows.iter().filter(|(_, t)| on_push(t)).collect();
    if pushed.is_empty() {
        return (State::Ok, "no workflow runs on a push".into());
    }
    let mut steps = 0;
    let mut outside = Vec::new();
    let mut hidden = Vec::new();
    for (name, text) in pushed {
        let own = matches!(name.as_str(), "advice.yml" | "advice.yaml");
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
            if skips_a_push(&lines, start) {
                continue;
            }
            steps += 1;
            let at = format!("{name}:{}", start + 1);
            if !own {
                outside.push(at);
            } else if says(&lines, start, "continue-on-error:", |v| v != "false") {
                hidden.push(at);
            }
        }
    }
    match (steps, outside.len(), hidden.len()) {
        (0, _, _) => (State::Unknown, "no clippy or deny step on a push".into()),
        (n, 0, 0) => (State::Ok, format!("{n} of {n} in advice.yml")),
        (n, 0, k) => (
            State::Fix,
            format!(
                "{k} of {n} hide a red: {}; drop continue-on-error",
                hidden.join(", ")
            ),
        ),
        (n, k, _) => (
            State::Fix,
            format!(
                "{k} of {n} run outside advice.yml: {}; move them to a workflow of their own",
                outside.join(", ")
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

/// Whether a push leaves the step out, by an `if:` of its own or of its job.
fn skips_a_push(lines: &[&str], start: usize) -> bool {
    says(lines, start, "if:", |v| {
        v.contains("github.event_name != 'push'") && !v.contains("||")
    })
}

/// Whether the step opening at `start`, or the job above its `steps:`, has the
/// key with a value that `is` so.
fn says(lines: &[&str], start: usize, key: &str, is: fn(&str) -> bool) -> bool {
    let sets = |line: &str| {
        let line = line.trim_start().trim_start_matches("- ");
        line.strip_prefix(key).is_some_and(|v| is(v.trim()))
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
    let level = indent(lines[steps]);
    (0..steps)
        .rev()
        .take_while(|&i| lines[i].trim().is_empty() || indent(lines[i]) >= level)
        .any(|i| indent(lines[i]) == level && sets(lines[i]))
}

pub(super) fn ci_pins(workflows: &[(String, String)]) -> Answer {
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

/// A deploy that waits on a workflow (`workflow_run`) waits on every job in it, advice or not:
/// slow suites (browsers, phones, release builds, mutation, model checking, fuzzing) belong in
/// their own workflow, beside it.
pub(super) fn ci_deploy_path(workflows: &[(String, String)]) -> Answer {
    let waits: Vec<(&str, String)> = workflows
        .iter()
        .flat_map(|(file, text)| awaited(text).into_iter().map(move |n| (file.as_str(), n)))
        .collect();
    if waits.is_empty() {
        return (State::Unknown, "no deploy waits on a workflow".into());
    }
    let mut ok = Vec::new();
    let mut slow = Vec::new();
    for (deploy, name) in waits {
        let Some((file, text)) = workflows
            .iter()
            .find(|(_, t)| top_name(t).as_deref() == Some(name.as_str()))
        else {
            return (
                State::Unknown,
                format!("{deploy} waits on {name}, which is not here"),
            );
        };
        let hits: Vec<String> = text
            .lines()
            .enumerate()
            .filter_map(|(i, l)| Some(format!("{file}:{} {}", i + 1, slow_word(l)?)))
            .collect();
        if hits.is_empty() {
            ok.push(format!("{deploy} waits on {name} ({file}): no slow step"));
        } else {
            let more = match hits.len() {
                n if n > 3 => format!(" and {} more", n - 3),
                _ => String::new(),
            };
            slow.push(format!(
                "{deploy} waits on {name} ({file}), which runs slow steps: {}{more}; give them their own workflow",
                hits[..hits.len().min(3)].join(", ")
            ));
        }
    }
    if slow.is_empty() {
        (State::Ok, ok.join("; "))
    } else {
        (State::Fix, slow.join("; "))
    }
}

/// The workflows a `workflow_run` trigger names: `workflows: [A, B]` or a list below it.
fn awaited(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let Some(run) = lines.iter().position(|l| l.trim() == "workflow_run:") else {
        return Vec::new();
    };
    let clean = |s: &str| s.trim().trim_matches(['"', '\'']).to_string();
    for (i, line) in lines.iter().enumerate().skip(run + 1) {
        let Some(value) = line.trim().strip_prefix("workflows:") else {
            continue;
        };
        let value = value.split('#').next().unwrap_or("").trim();
        if let Some(inner) = value.strip_prefix('[') {
            let inner = inner.split(']').next().unwrap_or("");
            return inner
                .split(',')
                .map(clean)
                .filter(|n| !n.is_empty())
                .collect();
        }
        return lines[i + 1..]
            .iter()
            .map(|l| l.trim())
            .take_while(|l| l.starts_with("- "))
            .map(|l| clean(&l[2..]))
            .collect();
    }
    Vec::new()
}

/// The names of the workflows that run the tests on a push or a pull request, as the CI
/// reports them: the `name:`, else the file's path. Advice workflows and comments don't count.
pub fn test_workflows(workflows: &[(String, String)]) -> Vec<String> {
    const RUNS: [&str; 3] = ["cargo test", "cargo nextest", "cargo xtask check"];
    workflows
        .iter()
        .filter(|(name, text)| {
            let tests = text.lines().any(|l| {
                let code = l.split('#').next().unwrap_or("");
                RUNS.iter().any(|run| code.contains(run))
            });
            !name.starts_with("advice.") && on_push(text) && tests
        })
        .map(|(name, text)| top_name(text).unwrap_or_else(|| format!(".github/workflows/{name}")))
        .collect()
}

/// The names of the workflows that publish: a job of theirs has an `environment:`, where GitHub
/// notes what is live.
pub fn deploy_workflows(workflows: &[(String, String)]) -> Vec<String> {
    let publishes = |l: &str| l.starts_with(' ') && l.trim_start().starts_with("environment:");
    workflows
        .iter()
        .filter(|(_, text)| text.lines().any(publishes))
        .map(|(name, text)| top_name(text).unwrap_or_else(|| format!(".github/workflows/{name}")))
        .collect()
}

/// A workflow's own `name:`, at the top level.
fn top_name(text: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let v = l.strip_prefix("name:")?.split('#').next()?;
        Some(v.trim().trim_matches(['"', '\'']).to_string())
    })
}

/// The slow-suite word on this line of a workflow, if any: the commands, runners and settings,
/// never a step's name, a comment or a key that only opens a block.
fn slow_word(line: &str) -> Option<&'static str> {
    const SLOW: [&str; 13] = [
        "browser",
        "playwright",
        "webdriver",
        "chromedriver",
        "geckodriver",
        "safaridriver",
        "macos",
        "release",
        "mutants",
        "kani",
        "miri",
        "loom",
        "fuzz",
    ];
    let code = line.split('#').next().unwrap_or("").trim();
    let code = code.trim_start_matches("- ");
    if code.is_empty() || code.starts_with("name:") || code.ends_with(':') {
        return None;
    }
    let lower = code.to_lowercase();
    lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .find_map(|w| SLOW.iter().copied().find(|s| *s == w))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wf(text: &str) -> Vec<(String, String)> {
        vec![("ci.yml".into(), text.into())]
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
    fn ci_advice_wants_lints_in_their_own_workflow_where_a_red_shows() {
        let advice = |text: &str| vec![("advice.yml".to_string(), text.to_string())];
        let lint = "on: [push]\njobs:\n  lint:\n    steps:\n      - uses: actions/checkout@v4\n      - name: Clippy\n        run: cargo clippy -- -D warnings\n";
        assert_eq!(
            ci_advice(&wf(lint)),
            (
                State::Fix,
                "1 of 1 run outside advice.yml: ci.yml:6; move them to a workflow of their own"
                    .into()
            )
        );
        let ok = (State::Ok, "1 of 1 in advice.yml".to_string());
        assert_eq!(ci_advice(&advice(lint)), ok);
        // An advisory flag outside advice.yml no longer passes: the run stays green and hides it.
        let step = "on: [push]\njobs:\n  lint:\n    steps:\n      - name: Clippy\n        continue-on-error: ${{ github.event_name == 'push' }}\n        run: |\n          cargo clippy\n          # cargo deny later\n";
        assert_eq!(ci_advice(&wf(step)).0, State::Fix);
        assert_eq!(
            ci_advice(&advice(step)),
            (
                State::Fix,
                "1 of 1 hide a red: advice.yml:5; drop continue-on-error".into()
            )
        );
        let job = "on:\n  push:\njobs:\n  deny:\n    continue-on-error: true\n    steps:\n      - uses: x/cargo-deny-action@v2\n  test:\n    steps:\n      - run: cargo test\n";
        assert_eq!(ci_advice(&advice(job)).0, State::Fix);
        let off = "on: [push]\njobs:\n  lint:\n    continue-on-error: false\n    steps:\n      - run: cargo deny check\n";
        assert_eq!(ci_advice(&advice(off)), ok);
        let none = "on: [push]\njobs:\n  t:\n    steps:\n      - run: cargo test\n";
        assert_eq!(ci_advice(&wf(none)).0, State::Unknown);
        assert_eq!(ci_advice(&wf("on:\n  schedule:\n")).0, State::Ok);
        // A step or a job that a push skips is the night's, wherever it stands.
        let night = "on: [push, schedule]\njobs:\n  t:\n    steps:\n      - run: cargo test\n      - run: cargo clippy -- -D warnings\n        if: github.event_name != 'push' && !cancelled()\n";
        assert_eq!(ci_advice(&wf(night)).0, State::Unknown);
        let job = "on: [push, schedule]\njobs:\n  lint:\n    if: ${{ github.event_name != 'push' }}\n    steps:\n      - run: cargo deny check\n";
        assert_eq!(ci_advice(&wf(job)).0, State::Unknown);
        let pushed = night.replace("!= 'push' &&", "== 'push' ||");
        assert_eq!(ci_advice(&wf(&pushed)).0, State::Fix);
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
    fn ci_deploy_path_wants_no_slow_step_before_a_deploy() {
        let deploy = (
            "pages.yml".to_string(),
            "name: Deploy\non:\n  workflow_run:\n    workflows: [CI]\n    types: [completed]\n"
                .to_string(),
        );
        let ci = |body: &str| {
            (
                "ci.yml".to_string(),
                format!("name: CI\non: [push]\njobs:\n  check:\n{body}"),
            )
        };
        let fast = ci(
            "    runs-on: ubuntu-latest\n    steps:\n      - name: Run the browser host's tests\n        run: cargo xtask check # not --release\n",
        );
        assert_eq!(
            ci_deploy_path(&[deploy.clone(), fast]),
            (
                State::Ok,
                "pages.yml waits on CI (ci.yml): no slow step".into()
            )
        );
        let slow = ci(
            "    runs-on: ubuntu-latest\n    steps:\n      - run: cargo xtask ledger verify debug\n        env:\n          CONFU_BROWSER: x\n  phone:\n    runs-on: macos-latest\n    continue-on-error: true\n    steps:\n      - run: cargo test --release\n",
        );
        assert_eq!(
            ci_deploy_path(&[deploy.clone(), slow]),
            (
                State::Fix,
                "pages.yml waits on CI (ci.yml), which runs slow steps: ci.yml:9 browser, ci.yml:11 macos, ci.yml:14 release; give them their own workflow".into()
            )
        );
        let multi = (
            "pages.yml".to_string(),
            "on:\n  workflow_run:\n    workflows:\n      - \"Build\"\n".to_string(),
        );
        assert_eq!(ci_deploy_path(&[multi]).0, State::Unknown);
        assert_eq!(ci_deploy_path(&wf("on: [push]\n")).0, State::Unknown);
    }

    #[test]
    fn a_deploy_workflow_has_a_job_in_an_environment() {
        let file = |name: &str, text: &str| (name.to_string(), text.to_string());
        let workflows = [
            file("ci.yml", "name: CI\non: push\n# environment: none\n"),
            file(
                "site.yml",
                "name: Test site\njobs:\n  deploy:\n    environment:\n      name: pages\n",
            ),
            file("p.yml", "jobs:\n  deploy:\n    environment: live\n"),
        ];
        assert_eq!(
            deploy_workflows(&workflows),
            ["Test site", ".github/workflows/p.yml"]
        );
    }

    #[test]
    fn the_test_workflow_runs_the_tests_on_a_push_and_is_not_advice() {
        let file = |name: &str, text: &str| (name.to_string(), text.to_string());
        let workflows = [
            file(
                "advice.yml",
                "name: advice\non: push\n  - run: cargo test --target x\n",
            ),
            file(
                "ci.yml",
                "name: \"check\"\non:\n  push:\n      - run: cargo test -q\n",
            ),
            file(
                "ledger.yml",
                "name: Ledger\non: push\n# not `cargo xtask check`\n",
            ),
            file("nightly.yml", "on:\n  schedule:\n      - run: cargo test\n"),
            file(
                "x.yml",
                "on: [push]\n      - run: cargo xtask check --strict\n",
            ),
        ];
        assert_eq!(
            test_workflows(&workflows),
            ["check", ".github/workflows/x.yml"]
        );
        assert!(test_workflows(&workflows[2..4]).is_empty());
    }
}
