//! The `agora practice` text: a block per repository, the totals, then what each rule keeps.

use crate::one_line;
use agora_work::practice::{Finding, RULES, State};

/// One block per repository, the totals, then what each rule keeps.
pub fn render_practice(all: &[(String, Vec<Finding>)]) -> String {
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
    use super::render_practice as render;
    use agora_work::practice::{Files, assess};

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
