//! Privacy policy over ephemeral path evidence.
use agora_model::{Finding, Level, NodeId, Value, agora_json};
use std::collections::BTreeSet;
use std::sync::LazyLock;

fn words(key: &str) -> impl Iterator<Item = &'static str> {
    static POLICY: LazyLock<Value> = LazyLock::new(|| {
        agora_json::parse(include_str!("../privacy.json")).expect("embedded privacy policy")
    });
    POLICY
        .get(key)
        .and_then(Value::as_array)
        .expect("known privacy rule")
        .iter()
        .map(|value| value.as_str().expect("privacy rule string"))
}

fn inside(path: &[u8], root: &[u8]) -> bool {
    path.get(..root.len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(root))
        && matches!(path.get(root.len()), None | Some(b'/'))
}

/// The built-in private path and any additional paths approved in local configuration.
pub fn private_path(path: &[u8], private: &[String]) -> bool {
    inside(path, b"lab") || private.iter().any(|root| inside(path, root.as_bytes()))
}

/// Check paths without using them as finding text. Each location is a count by category.
pub fn findings(repo: &str, tracked: &[u8], unignored: usize, private: &[String]) -> Vec<Finding> {
    let mut counts = [0; 3];
    let paths: BTreeSet<&[u8]> = tracked
        .split(|&b| b == 0)
        .filter(|path| !path.is_empty())
        .collect();
    for path in paths {
        let name = path.rsplit(|&b| b == b'/').next().expect("name");
        let starts = |key| {
            words(key).any(|rule| {
                name.get(..rule.len())
                    .is_some_and(|prefix| prefix.eq_ignore_ascii_case(rule.as_bytes()))
            })
        };
        let matches = |key| words(key).any(|rule| name.eq_ignore_ascii_case(rule.as_bytes()));
        if private_path(path, private) {
            counts[0] += 1;
        } else if (matches("environment_name") || starts("environment_prefix"))
            && !matches("environment_examples")
        {
            counts[1] += 1;
        } else if matches("credential_names")
            || words("credential_suffixes").any(|rule| {
                name.get(name.len().saturating_sub(rule.len())..)
                    .is_some_and(|end| end.eq_ignore_ascii_case(rule.as_bytes()))
            })
        {
            counts[2] += 1;
        }
    }
    let subject = NodeId(format!("repo:{repo}"));
    [
        (
            "privacy.private-path",
            counts[0],
            "tracked private paths. Remove them from the index and ignore them.",
        ),
        (
            "privacy.environment-file",
            counts[1],
            "tracked environment files. Use an ignored local file and a safe example.",
        ),
        (
            "privacy.credential-file",
            counts[2],
            "tracked credential-shaped files. Keep credentials outside the index.",
        ),
        (
            "privacy.ignore",
            unignored,
            "private paths without a Git ignore rule. Add a repository ignore rule.",
        ),
    ]
    .into_iter()
    .filter(|(_, count, _)| *count > 0)
    .map(|(rule, count, message)| {
        crate::finding(rule, Level::Fail, &subject, format!("{count} {message}"))
    })
    .collect()
}
