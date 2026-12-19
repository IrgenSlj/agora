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

fn path_rule(path: &[u8], private: &[String]) -> Option<usize> {
    let name = path.rsplit(|&b| b == b'/').next().expect("name");
    let starts = |key| {
        words(key).any(|rule| {
            name.get(..rule.len())
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case(rule.as_bytes()))
        })
    };
    let matches = |key| words(key).any(|rule| name.eq_ignore_ascii_case(rule.as_bytes()));
    if private_path(path, private) {
        Some(0)
    } else if (matches("environment_name") || starts("environment_prefix"))
        && !matches("environment_examples")
    {
        Some(1)
    } else if matches("credential_names")
        || words("credential_suffixes").any(|rule| {
            name.get(name.len().saturating_sub(rule.len())..)
                .is_some_and(|end| end.eq_ignore_ascii_case(rule.as_bytes()))
        })
    {
        Some(2)
    } else {
        None
    }
}

/// Paths already subject to a privacy finding should not be opened.
pub fn permits_inspection(path: &[u8], private: &[String]) -> bool {
    path_rule(path, private).is_none()
}

/// Check paths without using them as finding text. Each location is a count by category.
pub fn findings(repo: &str, tracked: &[u8], unignored: usize, private: &[String]) -> Vec<Finding> {
    let mut counts = [0; 3];
    let paths: BTreeSet<&[u8]> = tracked
        .split(|&b| b == 0)
        .filter(|path| !path.is_empty())
        .collect();
    for path in paths {
        if let Some(rule) = path_rule(path, private) {
            counts[rule] += 1;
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

/// Counts files matching each text rule without retaining paths or matches.
#[derive(Default)]
pub struct TextRules {
    home: usize,
    email: usize,
    key: usize,
}

impl TextRules {
    /// Examine one UTF-8 file. Count each category at most once per file.
    pub fn observe(&mut self, text: &str, home: Option<&str>, email: Option<&str>) {
        if let Some(home) = home.filter(|home| home.len() > 3) {
            let slashed = home.replace('\\', "/");
            self.home += usize::from(text.contains(home) || text.contains(&slashed));
        }
        if let Some(email) = email.filter(|email| email.contains('@')) {
            self.email += usize::from(text.contains(email));
        }
        let open = words("private_key_open")
            .next()
            .expect("private key prefix");
        let close = words("private_key_close")
            .next()
            .expect("private key suffix");
        let label = words("private_key_label")
            .next()
            .expect("private key label");
        let key = text.match_indices(open).any(|(start, _)| {
            let rest = &text[start + open.len()..];
            let line = rest.lines().next().unwrap_or_default();
            let kind = line.split_once(close).map_or("", |(kind, _)| kind);
            kind.ends_with(label) && kind.bytes().all(|b| b.is_ascii_uppercase() || b == b' ')
        });
        self.key += usize::from(key);
    }

    /// Safe findings for standard and shared check output.
    pub fn findings(&self, repo: &str) -> Vec<Finding> {
        let subject = NodeId(format!("repo:{repo}"));
        [
            (
                "privacy.home-path",
                self.home,
                "Use a repository-relative example.",
            ),
            (
                "privacy.contact-email",
                self.email,
                "Replace the local Git email with a placeholder.",
            ),
            (
                "privacy.private-key-marker",
                self.key,
                "Remove private key material from the file.",
            ),
        ]
        .into_iter()
        .filter(|(_, count, _)| *count > 0)
        .map(|(rule, count, remedy)| {
            crate::finding(
                rule,
                Level::Fail,
                &subject,
                format!("{count} tracked text files match this rule. {remedy}"),
            )
        })
        .collect()
    }
}
