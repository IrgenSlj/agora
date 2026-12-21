//! Local check times. A shell call that runs the check is timed from the call to its result.
//! The command is matched here and never kept; the call's id stays within its session.

use agora_model::agora_json::Value;
use std::collections::HashMap;

/// One local check: where it ran, when the agent called it, and how long its result took.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Timed {
    /// The mapped repository the call ran in.
    pub repo: String,
    /// When the agent called it, in Unix seconds.
    pub at: u64,
    /// Seconds from the call to its result.
    pub seconds: u64,
}

/// One session's check calls still waiting for a result, and the checks timed so far.
#[derive(Default)]
pub(super) struct Checks {
    waiting: HashMap<String, (String, u64)>,
    pub(super) timed: Vec<Timed>,
}

impl Checks {
    /// Notes a shell call in `repo` when it runs the check in the foreground.
    pub(super) fn call(&mut self, block: &Value, repo: &str, at: Option<u64>) {
        let input = block.get("input");
        let field = |key: &str| input.and_then(|i| i.get(key));
        if field("run_in_background").and_then(Value::as_bool) == Some(true) {
            return;
        }
        let (Some(id), Some(at)) = (block.get("id").and_then(Value::as_str), at) else {
            return;
        };
        if field("command")
            .and_then(Value::as_str)
            .is_some_and(is_check)
        {
            self.waiting.insert(id.to_string(), (repo.to_string(), at));
        }
    }

    /// Times each waiting call whose result is among `blocks`, which arrived at `at`.
    pub(super) fn results(&mut self, blocks: &[Value], at: Option<u64>) {
        let Some(end) = at else { return };
        for b in blocks {
            let Some(id) = b.get("tool_use_id").and_then(Value::as_str) else {
                continue;
            };
            if let Some((repo, start)) = self.waiting.remove(id) {
                let seconds = end.saturating_sub(start);
                self.timed.push(Timed {
                    repo,
                    at: start,
                    seconds,
                });
            }
        }
    }
}

/// True when a shell command runs the check: `xtask check` without `--fast`, or both
/// `cargo clippy` and `cargo test`.
pub fn is_check(command: &str) -> bool {
    let words: Vec<&str> = command
        .split(|c: char| c.is_whitespace() || ";&|()".contains(c))
        .filter(|w| !w.is_empty())
        .collect();
    // `first` then `then`, past any toolchain word such as `+nightly`.
    let runs = |first: &str, then: &str| {
        words.iter().enumerate().any(|(i, w)| {
            *w == first && words[i + 1..].iter().find(|n| !n.starts_with('+')) == Some(&then)
        })
    };
    (runs("xtask", "check") && !words.contains(&"--fast"))
        || (runs("cargo", "clippy") && runs("cargo", "test"))
}

#[cfg(test)]
mod tests {
    use super::super::{Next, Reader, Scan};
    use super::*;
    use crate::RepoConfig;
    use std::path::PathBuf;

    #[test]
    fn a_check_is_the_gate_in_one_call_not_a_part_of_it() {
        for yes in [
            "cargo xtask check",
            "cargo xtask check --strict 2>&1 | tail -5",
            "(cargo fmt --all --check && cargo clippy --workspace -- -D warnings && \
             cargo test --workspace -q) > check.log 2>&1",
            "cargo +nightly clippy && RUSTFLAGS=\"-D warnings\" cargo test",
        ] {
            assert!(is_check(yes), "{yes}");
        }
        for no in [
            "cargo xtask check --fast",
            "cargo test -q -p one",
            "cargo clippy --workspace",
            "grep -n xtask notes.md; echo check",
            "",
        ] {
            assert!(!is_check(no), "{no}");
        }
    }

    fn call(id: &str, cwd: &str, command: &str, at: &str, background: bool) -> String {
        format!(
            r#"{{"type":"assistant","sessionId":"s","cwd":"{cwd}","timestamp":"{at}","message":{{"content":[{{"type":"tool_use","id":"{id}","name":"Bash","input":{{"command":"{command}","run_in_background":{background}}}}}]}}}}"#
        )
    }

    fn result(id: &str, at: &str) -> String {
        format!(
            r#"{{"type":"user","sessionId":"s","cwd":"/w/app","timestamp":"{at}","message":{{"content":[{{"type":"tool_result","tool_use_id":"{id}","content":"ok"}}]}}}}"#
        )
    }

    fn read(lines: &[String], time_checks: bool) -> Scan {
        let repos = vec![
            RepoConfig {
                name: "app".into(),
                path: PathBuf::from("/w/app"),
            },
            RepoConfig {
                name: "lib".into(),
                path: PathBuf::from("/w/lib"),
            },
        ];
        let mut reader = Reader::new(&repos);
        reader.time_checks = time_checks;
        reader.start_file();
        for line in lines {
            assert_eq!(reader.line(line, "f"), Next::More);
        }
        reader.finish()
    }

    #[test]
    fn a_foreground_check_is_timed_from_its_call_to_its_result_in_the_repository_it_ran_in() {
        let lines = [
            call(
                "c1",
                "/w/app",
                "cargo xtask check",
                "2026-12-16T10:00:00Z",
                false,
            ),
            result("c1", "2026-12-16T10:03:07.400Z"),
            call(
                "c2",
                "/w/app",
                "cargo test -q",
                "2026-12-16T10:05:00Z",
                false,
            ),
            result("c2", "2026-12-16T10:05:30Z"),
            call(
                "c3",
                "/w/app",
                "cargo xtask check",
                "2026-12-16T10:06:00Z",
                true,
            ),
            result("c3", "2026-12-16T10:06:01Z"),
            call(
                "c4",
                "/w/lib",
                "cargo clippy && cargo test",
                "2026-12-17T09:00:00Z",
                false,
            ),
            result("c4", "2026-12-17T09:00:41Z"),
            call(
                "c5",
                "/w/app",
                "cargo xtask check",
                "2026-12-17T11:00:00Z",
                false,
            ),
        ];
        let at = |t: &str| agora_model::seconds(t).expect("a time");
        assert_eq!(
            read(&lines, true).checks,
            [
                Timed {
                    repo: "app".into(),
                    at: at("2026-12-16T10:00:00Z"),
                    seconds: 187,
                },
                Timed {
                    repo: "lib".into(),
                    at: at("2026-12-17T09:00:00Z"),
                    seconds: 41,
                },
            ]
        );
        assert_eq!(read(&lines, false).checks, []);
    }
}
