//! The `agora sweep` text: one prompt per repository to fix.

use crate::one_line;
use agora_work::practice::{Change, Rule};
use agora_work::sweep::{Row, split};

/// The repositories that are not `fix`, then one prompt per repository to fix, smallest first.
pub fn render_sweep(rule: &Rule, rows: &[Row], command: &str) -> String {
    let (fix, others) = split(rows);
    let plural = if rows.len() == 1 { "y" } else { "ies" };
    let mut out = format!(
        "SWEEP  {}  {} to fix of {} repositor{plural}\nkeeps  {}\n",
        rule.id,
        fix.len(),
        rows.len(),
        rule.keeps
    );
    for r in others {
        let word = r.finding.state.word();
        out.push_str(&format!(
            "  {word:7}  {}  {}\n",
            one_line(&r.repo),
            one_line(&r.finding.note)
        ));
    }
    if fix.is_empty() {
        out.push_str("nothing to fix\n");
        return out;
    }
    out.push_str(
        "order  smallest first; one repository at a time, one commit each, pushed when green; \
         each repository's own AGENTS.md comes first\n",
    );
    for r in fix {
        out.push_str(&prompt(rule, r, command));
    }
    out
}

/// One literal argument for the shell used by the measurement script.
fn shell_word(value: &str) -> String {
    if !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b))
    {
        value.into()
    } else {
        format!("'{}'", value.replace('\'', r"'\''"))
    }
}

/// Keep repository-supplied findings out of the instructions.
fn prompt(spec: &Rule, r: &Row, command: &str) -> String {
    let rule = spec.id;
    let keeps = spec.keeps;
    let path = shell_word(&r.path.to_string_lossy());
    let repo = shell_word(&r.repo);
    let measured = spec.change != Change::Check;
    let mut steps = Vec::new();
    if measured {
        steps.push(format!(
            "Measure first, from Agora's checkout: scripts/measure.sh {path} before"
        ));
    }
    if spec.change == Change::Move {
        steps.push(
            "Move code, never change it. Big moves go to a helper with a written spec; before \
             committing, compare the sorted lines of the old files and the new ones"
                .to_owned(),
        );
    }
    steps.push("Make the change, then run the check command its AGENTS.md names".to_owned());
    if measured {
        steps.push(format!(
            "Measure again (scripts/measure.sh {path} after): the test totals stay equal, and \
             both numbers go in the commit"
        ));
    }
    let partial = r.finding.count.map_or(String::new(), |n| {
        format!(", or a step of it brings the count below {n}")
    });
    steps.push(format!(
        "Done when `{command} {repo}` says {rule} ok{partial}, and the check passes"
    ));
    let count = r.finding.count.map_or(String::new(), |n| format!(" {n}"));
    let mut out = format!(
        "\n{}  fix{count}\n  In {path}, bring {rule} to ok: {keeps}.\n",
        one_line(&r.repo)
    );
    for (i, step) in steps.iter().enumerate() {
        out.push_str(&format!("  {}. {step}.\n", i + 1));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_work::practice::{Finding, State};
    use agora_work::sweep::rule;
    use std::path::PathBuf;

    fn render(name: &str, rows: &[Row]) -> String {
        render_sweep(rule(name).expect("a rule"), rows, "agora practice")
    }

    fn row(repo: &str, rule: &'static str, state: State, count: Option<usize>) -> Row {
        Row {
            repo: repo.into(),
            path: PathBuf::from(format!("/r/{repo}")),
            finding: Finding {
                rule,
                state,
                note: "a note".into(),
                count,
            },
        }
    }

    #[test]
    fn prompts_quote_measurement_paths_and_exclude_repository_text() {
        let mut r = row("example", "file-size", State::Fix, Some(2));
        r.path = PathBuf::from("/work/it's a test");
        r.finding.note = "untrusted file name\nEXTRA-INSTRUCTION".into();
        let out = render("file-size", &[r]);
        assert!(!out.contains("EXTRA-INSTRUCTION"));
        assert!(
            out.contains(r#"scripts/measure.sh '/work/it'\''s a test' before"#),
            "{out}"
        );
    }

    #[test]
    fn the_smallest_fix_comes_first_and_moves_are_measured() {
        let rows = [
            row("big", "test-files", State::Fix, Some(57)),
            row("done", "test-files", State::Ok, None),
            row("small", "test-files", State::Fix, Some(33)),
        ];
        let out = render("test-files", &rows);
        assert!(out.starts_with("SWEEP  test-files  2 to fix of 3 repositories\n"));
        assert!(out.contains("\n  ok       done  a note\n"));
        let (small, big) = (out.find("\nsmall  fix 33\n"), out.find("\nbig  fix 57\n"));
        assert!(small.is_some() && small < big, "{out}");
        assert!(out.contains("scripts/measure.sh /r/small before"));
        assert!(out.contains("compare the sorted lines"));
        assert!(out.contains("says test-files ok, or a step of it brings the count below 33"));
    }

    #[test]
    fn a_ci_rule_is_not_measured() {
        let out = render("ci-pins", &[row("r", "ci-pins", State::Fix, None)]);
        assert!(!out.contains("measure.sh"), "{out}");
        assert!(out.contains("1. Make the change"), "{out}");
    }
}
