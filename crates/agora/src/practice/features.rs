//! The `feature-split` rule: it reads each crate's manifest as text.

use super::{Answer, State};

/// A crate whose dev-dependency turns on a feature of another crate in the same workspace.
/// Cargo builds that crate with the feature only when the tester is in the package set, so
/// every set with and every set without it builds its own copy. Returns the answer and the
/// number of such dev-dependencies.
pub(super) fn feature_split(members: &[(String, String)]) -> (Answer, usize) {
    if members.is_empty() {
        return ((State::Unknown, "no crate manifests".into()), 0);
    }
    let names: Vec<&str> = members.iter().map(|(n, _)| n.as_str()).collect();
    let mut found = Vec::new();
    for (tester, text) in members {
        for (dep, features) in dev_features(text) {
            if dep != *tester && names.contains(&dep.as_str()) && !features.is_empty() {
                found.push((tester.as_str(), dep, features.join("+")));
            }
        }
    }
    let n = found.len();
    let said: Vec<String> = found
        .iter()
        .take(3)
        .map(|(t, d, f)| format!("{t}'s tests turn on {d}/{f}"))
        .collect();
    let answer = match found.as_slice() {
        [] => (
            State::Ok,
            format!(
                "{} crates; no test turns on another crate's feature",
                members.len()
            ),
        ),
        [(t, d, _)] => (
            State::Fix,
            format!(
                "{}: a package set without {t} builds {d} again; turn it on in one place",
                said[0]
            ),
        ),
        _ => {
            let more = if n > 3 {
                format!(" and {} more", n - 3)
            } else {
                String::new()
            };
            (
                State::Fix,
                format!(
                    "{}{more}: package sets with and without each tester build the crate apart; turn each on in one place",
                    said.join(", ")
                ),
            )
        }
    };
    (answer, n)
}

/// Each dev-dependency with the features it turns on, by package name: inline tables under
/// `[dev-dependencies]` (or a target's) and `[dev-dependencies.NAME]` tables. Line by line, so
/// a table spread over several lines is missed.
fn dev_features(manifest: &str) -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    let mut inline = false;
    let mut table: Option<(String, Vec<String>)> = None;
    for line in manifest.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.starts_with('[') {
            out.extend(table.take());
            let head = line.trim_matches(['[', ']']).trim();
            inline = head == "dev-dependencies" || head.ends_with(".dev-dependencies");
            let named = head
                .strip_prefix("dev-dependencies.")
                .or_else(|| head.split_once(".dev-dependencies.").map(|(_, n)| n));
            table = named.map(|n| (unquote(n), Vec::new()));
            continue;
        }
        if let Some((name, features)) = table.as_mut() {
            if let Some(p) = string_after(line, "package") {
                *name = p;
            }
            features.extend(list_after(line, "features"));
        } else if inline && let Some((key, value)) = line.split_once('=') {
            let name = string_after(value, "package").unwrap_or_else(|| unquote(key));
            out.push((name, list_after(value, "features")));
        }
    }
    out.extend(table);
    out
}

fn unquote(s: &str) -> String {
    s.trim().trim_matches(['"', '\'']).to_string()
}

/// What follows `key =` where `key` stands as its own word (`features`, not `default-features`).
fn value_after<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.match_indices(key).find_map(|(i, _)| {
        let before = text[..i].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '-' || c == '_') {
            return None;
        }
        Some(
            text[i + key.len()..]
                .trim_start()
                .strip_prefix('=')?
                .trim_start(),
        )
    })
}

fn list_after(text: &str, key: &str) -> Vec<String> {
    let Some(rest) = value_after(text, key).and_then(|v| v.strip_prefix('[')) else {
        return Vec::new();
    };
    rest.split(']')
        .next()
        .unwrap_or("")
        .split(',')
        .map(unquote)
        .filter(|f| !f.is_empty())
        .collect()
}

fn string_after(text: &str, key: &str) -> Option<String> {
    let rest = value_after(text, key)?.strip_prefix('"')?;
    Some(rest.split('"').next()?.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter()
            .map(|(n, t)| (n.to_string(), t.to_string()))
            .collect()
    }

    #[test]
    fn feature_split_names_dev_dependencies_that_turn_on_a_members_feature() {
        let engine = "[package]\nname = \"engine\"\n[features]\nguard = []\n";
        let render = "[package]\nname = \"render\"\n[dependencies]\nengine = { workspace = true }\n\
            [dev-dependencies]\nengine = { workspace = true, default-features = false, features = [\"guard\"] } # tests\n\
            serde = { version = \"1\", features = [\"derive\"] }\n";
        let (answer, n) = feature_split(&m(&[("engine", engine), ("render", render)]));
        assert_eq!(n, 1);
        assert_eq!(
            answer,
            (
                State::Fix,
                "render's tests turn on engine/guard: a package set without render builds engine again; turn it on in one place".into()
            )
        );
        let table = "[package]\nname = \"app\"\n[dev-dependencies.core]\npackage = \"engine\"\nfeatures = [\"guard\", \"x\"]\n";
        let (answer, n) = feature_split(&m(&[("engine", engine), ("app", table)]));
        assert_eq!((answer.0, n), (State::Fix, 1));
        assert!(
            answer.1.starts_with("app's tests turn on engine/guard+x"),
            "{}",
            answer.1
        );
        let plain = "[package]\nname = \"render\"\n[dependencies]\nengine = { features = [\"guard\"] }\n[dev-dependencies]\nengine = { workspace = true }\n";
        let ok = feature_split(&m(&[("engine", engine), ("render", plain)]));
        assert_eq!(
            ok,
            (
                (
                    State::Ok,
                    "2 crates; no test turns on another crate's feature".into()
                ),
                0
            )
        );
        assert_eq!(feature_split(&[]).0.0, State::Unknown);
    }
}
