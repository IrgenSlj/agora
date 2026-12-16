//! `agora find --json`: public items whose name holds every word. The screen is in `agora-term`.

use agora_graph::library::Hit;
use agora_model::Value;
use agora_model::agora_json::{self, Object};

/// The hits as JSON with a final newline.
pub fn render_json(hits: &[Hit]) -> String {
    let items: Vec<Value> = hits
        .iter()
        .map(|h| {
            Value::Object(
                Object::new()
                    .with("repo", &h.repo)
                    .with("crate", &h.krate)
                    .with("kind", &h.kind)
                    .with("name", &h.name)
                    .with("path", &h.path)
                    .with("line", h.line),
            )
        })
        .collect();
    let v = Value::Object(Object::new().with("v", 1u8).with("items", items));
    let mut s = agora_json::to_string_pretty(&v);
    s.push('\n');
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(name: &str) -> Hit {
        Hit {
            repo: "r".into(),
            krate: "c".into(),
            kind: "fn".into(),
            name: name.into(),
            path: "src/lib.rs".into(),
            line: 4,
        }
    }

    #[test]
    fn json_has_version_one() {
        let text = render_json(&[hit("a")]);
        assert!(text.ends_with('\n'));
        let v = agora_json::parse(&text).expect("valid");
        assert_eq!(v.get("v").and_then(Value::as_u64), Some(1));
    }
}
