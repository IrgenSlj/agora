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

/// Lint and supply-chain steps in a pushed workflow advise: the step or its job sets
/// `continue-on-error`. A push then never waits on a lint; the scheduled run stays strict.
pub(super) fn ci_advice(workflows: &[(String, String)]) -> Answer {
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
}
