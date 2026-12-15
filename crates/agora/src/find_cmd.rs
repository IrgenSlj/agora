//! `agora find`: public items whose name holds every word.

use agora_graph::library::Hit;
use agora_model::Value;
use agora_model::agora_json::{self, Object};

/// One line per hit, then the count.
pub fn render_text(hits: &[Hit]) -> String {
    let mut s = String::new();
    for h in hits {
        s.push_str(&format!(
            "{}/{}  {}  {}  {}:{}\n",
            h.repo, h.krate, h.kind, h.name, h.path, h.line
        ));
    }
    let n = hits.len();
    s.push_str(&format!("{n} item{}\n", if n == 1 { "" } else { "s" }));
    s
}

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
    fn text_counts_items() {
        assert_eq!(
            render_text(&[hit("a")]),
            "r/c  fn  a  src/lib.rs:4\n1 item\n"
        );
        assert!(render_text(&[hit("a"), hit("b")]).ends_with("2 items\n"));
        assert_eq!(render_text(&[]), "0 items\n");
    }

    #[test]
    fn json_has_version_one() {
        let text = render_json(&[hit("a")]);
        assert!(text.ends_with('\n'));
        let v = agora_json::parse(&text).expect("valid");
        assert_eq!(v.get("v").and_then(Value::as_u64), Some(1));
    }
}
