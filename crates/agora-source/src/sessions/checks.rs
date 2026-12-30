//! Local check times. A shell call that runs the check is timed from the call to its result, or, in
//! the background, to the notice of its end; so the time holds any wait for its turn.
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

/// The one command that is a repository's whole check, as the configuration names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gate {
    /// The mapped repository it checks, wherever it is called.
    pub repo: String,
    /// Its first words, such as `gate.sh app`; the program is named without its folder.
    pub command: String,
}

/// One session's check calls still waiting for a result, and the checks timed so far.
#[derive(Default)]
pub(super) struct Checks {
    waiting: HashMap<String, (String, u64)>,
    /// Those in the background: their result comes at once, a notice tells their end.
    behind: HashMap<String, (String, u64)>,
    pub(super) timed: Vec<Timed>,
}

impl Checks {
    /// Notes a shell call in `repo` when it runs the check, or a gate named for a repository.
    pub(super) fn call(&mut self, block: &Value, repo: &str, at: Option<u64>, gates: &[Gate]) {
        let input = block.get("input");
        let field = |key: &str| input.and_then(|i| i.get(key));
        let (Some(id), Some(at), Some(command)) = (
            block.get("id").and_then(Value::as_str),
            at,
            field("command").and_then(Value::as_str),
        ) else {
            return;
        };
        let repo = match gates.iter().find(|g| starts(command, &g.command)) {
            Some(gate) => gate.repo.as_str(),
            // A repository that names its check has no other: a line that only quotes one is no check.
            None if is_check(command) && gates.iter().all(|g| g.repo != repo) => repo,
            None => return,
        };
        let map = match field("run_in_background").and_then(Value::as_bool) {
            Some(true) => &mut self.behind,
            _ => &mut self.waiting,
        };
        map.insert(id.to_string(), (repo.to_string(), at));
    }

    /// Times each background check that a notice says has ended by itself, green or red.
    pub(super) fn notices(&mut self, content: &str, at: Option<u64>) {
        let Some(end) = at else { return };
        for notice in content.split("<task-notification>").skip(1) {
            let field = |name: &str| {
                let (_, rest) = notice.split_once(&format!("<{name}>"))?;
                Some(rest.split_once("</")?.0)
            };
            let Some((repo, start)) = field("tool-use-id").and_then(|id| self.behind.remove(id))
            else {
                continue;
            };
            if matches!(field("status"), Some("completed" | "failed")) {
                self.timed.push(Timed {
                    repo,
                    at: start,
                    seconds: end.saturating_sub(start),
                });
            }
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

/// True when one of the commands in a shell line starts with the words of `gate`.
fn starts(line: &str, gate: &str) -> bool {
    let gate: Vec<&str> = gate.split_whitespace().collect();
    let Some((program, rest)) = gate.split_first() else {
        return false;
    };
    line.split([';', '&', '|', '(', ')', '\n']).any(|command| {
        let mut words = command.split_whitespace();
        words
            .next()
            .is_some_and(|w| w.rsplit('/').next() == Some(program))
            && rest.iter().all(|r| words.next() == Some(r))
    })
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
        read_with(lines, time_checks.then_some(&[]))
    }

    fn read_with(lines: &[String], time_checks: Option<&[Gate]>) -> Scan {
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

    fn notice(ids: &[&str], status: &str, at: &str) -> String {
        let content: String = ids
            .iter()
            .map(|id| {
                format!("<task-notification>\\n<tool-use-id>{id}</tool-use-id>\\n<status>{status}</status>\\n</task-notification>")
            })
            .collect();
        format!(
            r#"{{"type":"queue-operation","operation":"enqueue","timestamp":"{at}","sessionId":"s","content":"{content}"}}"#
        )
    }

    /// A long check runs in the background: its result comes at once and says nothing of its length.
    #[test]
    fn a_background_check_is_timed_to_the_notice_of_its_end() {
        let check = |id: &str, at: &str| call(id, "/w/app", "cargo xtask check", at, true);
        let lines = [
            check("b1", "2026-12-16T10:00:00Z"),
            result("b1", "2026-12-16T10:00:01Z"),
            check("b2", "2026-12-16T10:00:10Z"),
            check("b3", "2026-12-16T11:00:00Z"),
            notice(&["other", "b1", "b2"], "completed", "2026-12-16T10:04:10Z"),
            // Said again when the agent wakes: counted once.
            notice(&["b1"], "completed", "2026-12-16T10:09:00Z"),
            // One that was stopped has no length.
            notice(&["b3"], "killed", "2026-12-16T11:00:30Z"),
        ];
        let seconds: Vec<u64> = read(&lines, true)
            .checks
            .iter()
            .map(|c| c.seconds)
            .collect();
        assert_eq!(seconds, [250, 240]);
    }

    /// One script checks every repository, from any folder: it counts for the one it is named for.
    #[test]
    fn a_named_gate_counts_for_its_own_repository_wherever_it_was_called() {
        let gate =
            |id: &str, command: &str| call(id, "/w/app", command, "2026-12-16T10:00:00Z", false);
        let lines = [
            gate(
                "g1",
                "git checkout -q main && ~/tools/gate.sh lib /w/tree 2>&1 | tail -3",
            ),
            gate("g2", "pgrep -fl gate.sh lib; cat ~/tools/gate.sh lib"),
            gate("g3", "~/tools/gate.sh library"),
            result("g1", "2026-12-16T10:02:00Z"),
            result("g2", "2026-12-16T10:00:02Z"),
            result("g3", "2026-12-16T10:00:03Z"),
        ];
        let mut lines = lines.to_vec();
        // `lib` names its check, so its other commands are parts of one.
        lines.push(call(
            "g4",
            "/w/lib",
            "cargo clippy && cargo test",
            "2026-12-16T11:00:00Z",
            false,
        ));
        lines.push(result("g4", "2026-12-16T11:00:05Z"));
        let gates = [Gate {
            repo: "lib".into(),
            command: "gate.sh lib".into(),
        }];
        let checks = read_with(&lines, Some(&gates)).checks;
        assert_eq!(checks.len(), 1, "{checks:?}");
        assert_eq!((checks[0].repo.as_str(), checks[0].seconds), ("lib", 120));
    }
}
