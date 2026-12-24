//! One practice rule over every repository, for `agora sweep`.

use crate::practice::{Finding, RULES, Rule, State};
use std::path::PathBuf;

/// One repository's answer to the rule.
pub struct Row {
    /// The repository's name.
    pub repo: String,
    /// Where it lies.
    pub path: PathBuf,
    /// What the rule found there.
    pub finding: Finding,
}

/// The rule of this name, or the refusal that names the rules.
pub fn rule(name: &str) -> Result<&'static Rule, String> {
    RULES.iter().find(|r| r.id == name).ok_or_else(|| {
        let names: Vec<&str> = RULES.iter().map(|r| r.id).collect();
        format!("no rule named {name}; the rules: {}", names.join(", "))
    })
}

/// The repositories to fix, the smallest count first, and the others as they came.
pub fn split(rows: &[Row]) -> (Vec<&Row>, Vec<&Row>) {
    let (mut fix, rest): (Vec<_>, Vec<_>) =
        rows.iter().partition(|r| r.finding.state == State::Fix);
    fix.sort_by_key(|r| r.finding.count.unwrap_or(0));
    (fix, rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_rule_names_the_rules() {
        let refused = rule("nope").err().expect("no such rule");
        assert!(refused.contains("the rules: dev-debug, toolchain"));
    }
}
