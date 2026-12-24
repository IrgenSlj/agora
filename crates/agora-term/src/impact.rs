//! `agora impact`: who a change to one crate reaches, as text for agents and as JSON.

use agora_graph::impact::{Impact, User, short};
use agora_model::Value;
use agora_model::agora_json::{self, Object};

fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

/// One declaration in words: how it comes, then build, optional, condition and local name.
fn declared(v: &Value) -> String {
    let mut parts = Vec::new();
    match (text(v, "path"), text(v, "git")) {
        (Some(_), _) => parts.push("path".to_string()),
        (None, Some(git)) => match text(v, "pin") {
            Some(pin) => parts.push(format!("git {git} {pin}")),
            None => parts.push(format!("git {git}")),
        },
        _ => {}
    }
    if let Some(kind @ ("build" | "dev")) = text(v, "kind") {
        parts.push(kind.into());
    }
    if v.get("optional") == Some(&Value::from(true)) {
        parts.push("optional".into());
    }
    if let Some(when) = text(v, "when") {
        parts.push(when.into());
    }
    if let (Some(name), Some(package)) = (text(v, "name"), text(v, "package"))
        && name != package
    {
        parts.push(format!("as {name}"));
    }
    parts.join(" · ")
}

/// The report as text for agents.
pub fn render_impact(r: &Impact) -> String {
    let mut out = format!("IMPACT  {}", short(&r.target));
    if let Some(entry) = r.entry {
        out.push_str(&format!("  gone from the map; users as of entry {entry}"));
    }
    out.push('\n');
    let width = r
        .users
        .iter()
        .chain(&r.test_users)
        .map(|u| short(&u.id).len())
        .chain(r.maybe.iter().map(|m| short(&m.id).len()))
        .max()
        .unwrap_or(0);
    let direct = r.users.iter().filter(|u| u.via.is_empty()).count();
    match r.answer() {
        "unknown" => out.push_str(&format!(
            "users    unknown: {} could not be read\n",
            r.unread.join(", ")
        )),
        "none" | "maybe" => out.push_str("users    none\n"),
        _ => out.push_str(&format!(
            "users    {}: {direct} direct, {} through others\n",
            r.users.len(),
            r.users.len() - direct
        )),
    }
    for u in &r.users {
        out.push_str(&user_line(u, width));
    }
    if !r.test_users.is_empty() {
        let count = r.test_users.len();
        let s = if count == 1 { "" } else { "s" };
        out.push_str(&format!("tests    {count} additional package{s}\n"));
        for u in &r.test_users {
            out.push_str(&user_line(u, width));
        }
    }
    if !r.maybe.is_empty() {
        out.push_str(&format!("maybe    {}\n", r.maybe.len()));
    }
    for m in &r.maybe {
        let said: Vec<String> = m.evidence.iter().map(declared).collect();
        let origin = match &m.checkouts[..] {
            [] => "its origin is not on the map".to_string(),
            [one] => format!("its origin is {one}, which no longer has it"),
            many => format!(
                "its origin has {} checkouts: {}",
                many.len(),
                many.join(", ")
            ),
        };
        let said = if said.is_empty() {
            "git".to_string()
        } else {
            said.join("; ")
        };
        out.push_str(&format!("  {:width$}  {said} · {origin}\n", short(&m.id)));
    }
    let read = r.repos - r.unread.len().min(r.repos);
    out.push_str(&format!("read     {read} of {} repositories", r.repos));
    if !r.unread.is_empty() {
        out.push_str(&format!("; unread: {}", r.unread.join(", ")));
    }
    out.push('\n');
    for (i, (repo, run)) in r.checks.iter().enumerate() {
        let head = if i == 0 { "run" } else { "" };
        out.push_str(&format!("{head:9}{repo}: {run}\n"));
    }
    out
}

fn user_line(u: &User, width: usize) -> String {
    let mut why = u
        .evidence
        .iter()
        .map(declared)
        .collect::<Vec<_>>()
        .join("; ");
    if !u.via.is_empty() {
        let hops: Vec<&str> = u.via.iter().map(short).collect();
        if !why.is_empty() {
            why.push(' ');
        }
        why.push_str(&format!("via {}", hops.join(" → ")));
    } else if why.is_empty() {
        why.push_str("declared");
    }
    if u.others > 0 {
        let s = if u.others == 1 { "" } else { "s" };
        why.push_str(&format!(" · {} other route{s}", u.others));
    }
    format!("  {:width$}  {why}\n", short(&u.id))
}

/// The report as JSON with a final newline. A path is written from the declaring
/// repository's root.
pub fn render_impact_json(r: &Impact) -> String {
    let evidence = |list: &[Value]| -> Vec<Value> {
        list.iter()
            .map(|v| {
                let field = |k| v.get(k).cloned().unwrap_or(Value::Null);
                let from = if v.get("path").is_some() {
                    "path"
                } else {
                    "git"
                };
                Value::Object(
                    Object::new()
                        .with("package", field("package"))
                        .with("name", field("name"))
                        .with("kind", field("kind"))
                        .with("optional", field("optional"))
                        .with("when", field("when"))
                        .with("from", from)
                        .with("path", field("path"))
                        .with("git", field("git"))
                        .with("pin", field("pin")),
                )
            })
            .collect()
    };
    let rows = |users: &[User]| -> Vec<Value> {
        users
            .iter()
            .map(|u| {
                Value::Object(
                    Object::new()
                        .with("crate", short(&u.id))
                        .with("distance", u.via.len() + 1)
                        .with("via", u.via.iter().map(short).collect::<Vec<_>>())
                        .with("others", u.others)
                        .with("evidence", evidence(&u.evidence)),
                )
            })
            .collect()
    };
    let maybe: Vec<Value> = r
        .maybe
        .iter()
        .map(|m| {
            Value::Object(
                Object::new()
                    .with("crate", short(&m.id))
                    .with("checkouts", m.checkouts.clone())
                    .with("evidence", evidence(&m.evidence)),
            )
        })
        .collect();
    let checks: Vec<Value> = r
        .checks
        .iter()
        .map(|(repo, run)| Value::Object(Object::new().with("repo", repo).with("run", run)))
        .collect();
    let v = Value::Object(
        Object::new()
            .with("v", 1u8)
            .with("crate", short(&r.target))
            .with("entry", r.entry)
            .with("answer", r.answer())
            .with("users", rows(&r.users))
            .with("test_users", rows(&r.test_users))
            .with("maybe", maybe)
            .with(
                "coverage",
                Object::new()
                    .with("repos", r.repos)
                    .with("unread", r.unread.clone()),
            )
            .with("checks", checks),
    );
    let mut s = agora_json::to_string_pretty(&v);
    s.push('\n');
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_declaration_says_how_it_comes_and_what_is_special() {
        let dep = |kind: &str| {
            let v = Object::new()
                .with("package", "low")
                .with("name", "low")
                .with("kind", kind)
                .with("optional", false)
                .with("when", Value::Null)
                .with("path", "low");
            declared(&Value::Object(v))
        };
        assert_eq!([dep("normal"), dep("build")], ["path", "path · build"]);
    }
}
