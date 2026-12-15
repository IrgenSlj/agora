//! The house floor: expected values as data, and the check that holds repositories to them.

use crate::{Check, finding, short};
use agora_graph::Graph;
use agora_model::agora_json::{self, FromJson, FromJsonError, obj};
use agora_model::{Finding, Level, Node, NodeId, Value};
use std::fmt;

/// What every repository is expected to have. It is data, in `floor.json`.
#[derive(Clone, Debug, PartialEq)]
pub struct Floor {
    /// Format version.
    pub v: u32,
    /// The licence expression every crate carries.
    pub licence: String,
    /// The Rust edition every crate uses.
    pub edition: String,
    /// The pinned toolchain channel.
    pub toolchain: String,
    /// The Cargo resolver of the workspace.
    pub resolver: String,
    /// Files every repository has at its root.
    pub files: Vec<String>,
    /// Whether every repository has a CI workflow.
    pub workflows: bool,
}

/// Why a floor could not be read.
#[derive(Debug, PartialEq)]
pub enum FloorError {
    /// The text is not JSON.
    Parse(String),
    /// The JSON has the wrong shape. Holds the path and the message.
    Shape(String),
}

impl fmt::Display for FloorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FloorError::Parse(m) => write!(f, "floor is not valid JSON: {m}"),
            FloorError::Shape(m) => write!(f, "floor has the wrong shape: {m}"),
        }
    }
}

impl std::error::Error for FloorError {}

impl Floor {
    /// The floor built into the program.
    pub fn builtin() -> Floor {
        Floor::from_json_text(include_str!("../floor.json"))
            .expect("floor.json is embedded and valid")
    }

    /// Reads a floor from JSON text.
    pub fn from_json_text(text: &str) -> Result<Floor, FloorError> {
        let v = agora_json::parse(text).map_err(|e| FloorError::Parse(e.to_string()))?;
        Floor::from_json(&v).map_err(|e| FloorError::Shape(e.to_string()))
    }
}

impl FromJson for Floor {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        let o = obj(v)?;
        Ok(Floor {
            v: o.req("v")?,
            licence: o.req("licence")?,
            edition: o.req("edition")?,
            toolchain: o.req("toolchain")?,
            resolver: o.req("resolver")?,
            files: o.req("files")?,
            workflows: o.req("workflows")?,
        })
    }
}

/// Holds each repository and crate to the floor.
pub(crate) struct FloorCheck;

fn text<'a>(node: &'a Node, key: &str) -> Option<&'a str> {
    node.attrs.get(key).and_then(Value::as_str)
}

fn list(node: &Node, key: &str) -> Vec<String> {
    node.attrs
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

impl Check for FloorCheck {
    fn name(&self) -> &'static str {
        "floor"
    }

    fn run(&self, graph: &Graph, floor: &Floor) -> Vec<Finding> {
        let mut out = Vec::new();
        let mut put = |level: Level, subject: &NodeId, message: String| {
            out.push(finding("floor", level, subject, message));
        };
        for repo in graph.repos() {
            let present = list(repo, "files.present");
            if !present.iter().any(|f| f == "Cargo.toml") {
                continue;
            }
            let name = &repo.name;
            for file in &floor.files {
                if !present.contains(file) {
                    put(
                        Level::Fail,
                        &repo.id,
                        format!("{name} has no {file}. Add it."),
                    );
                }
            }
            if floor.workflows && list(repo, "files.workflows").is_empty() {
                put(
                    Level::Fail,
                    &repo.id,
                    format!("{name} has no CI workflow. Add one in .github/workflows."),
                );
            }
            match text(repo, "files.toolchain") {
                Some(t) if t == floor.toolchain => {}
                Some(t) => put(
                    Level::Fail,
                    &repo.id,
                    format!("{name} pins toolchain {t}. Pin {}.", floor.toolchain),
                ),
                None => put(
                    Level::Fail,
                    &repo.id,
                    format!("{name} pins no toolchain. Pin {}.", floor.toolchain),
                ),
            }
            match text(repo, "files.resolver") {
                Some(r) if r == floor.resolver => {}
                Some(r) => put(
                    Level::Fail,
                    &repo.id,
                    format!("{name} uses resolver {r}. Use resolver {}.", floor.resolver),
                ),
                None => put(
                    Level::Fail,
                    &repo.id,
                    format!("{name} sets no resolver. Set resolver {}.", floor.resolver),
                ),
            }
            for c in graph.crates_in(&repo.name) {
                let label = short(&c.id);
                match text(c, "cargo.edition") {
                    Some(e) if e == floor.edition => {}
                    Some(e) => put(
                        Level::Fail,
                        &c.id,
                        format!("{label} uses edition {e}. Use edition {}.", floor.edition),
                    ),
                    None => put(
                        Level::Fail,
                        &c.id,
                        format!("{label} has no edition. Set edition {}.", floor.edition),
                    ),
                }
                if text(c, "cargo.rust_version").is_none() {
                    put(
                        Level::Warn,
                        &c.id,
                        format!("{label} has no rust-version. Set it in Cargo.toml."),
                    );
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use agora_model::json;

    #[test]
    fn floor_json_parses() {
        let f = Floor::builtin();
        assert_eq!(f.v, 1);
        assert_eq!(f.licence, "MIT OR Apache-2.0");
        assert_eq!(f.edition, "2024");
        assert_eq!(f.files.len(), 6);
        assert!(f.workflows);
    }

    #[test]
    fn a_bad_floor_names_the_path() {
        let e = Floor::from_json_text(r#"{"v":1,"licence":3}"#).expect_err("bad");
        assert!(e.to_string().contains("licence"), "{e}");
        assert!(Floor::from_json_text("{").is_err());
    }

    fn repo_facts(
        present: Value,
        workflows: Value,
        toolchain: Option<&str>,
        resolver: Option<&str>,
    ) -> Vec<Fact> {
        let mut v = vec![
            fact("repo:r", "files.present", present),
            fact("repo:r", "files.workflows", workflows),
        ];
        if let Some(t) = toolchain {
            v.push(fact("repo:r", "files.toolchain", json!(t)));
        }
        if let Some(r) = resolver {
            v.push(fact("repo:r", "files.resolver", json!(r)));
        }
        v.extend(good_crate("a"));
        v
    }

    use agora_model::Fact;

    const FULL: [&str; 7] = [
        "AGENTS.md",
        "Cargo.toml",
        "LICENSE-APACHE",
        "LICENSE-MIT",
        "SECURITY.md",
        "deny.toml",
        "rust-toolchain.toml",
    ];

    #[test]
    fn a_repository_on_the_floor_passes() {
        let g = graph(&repo_facts(
            json!(FULL.to_vec()),
            json!(["ci.yml"]),
            Some("1.95.0"),
            Some("3"),
        ));
        assert!(FloorCheck.run(&g, &Floor::builtin()).is_empty());
    }

    #[test]
    fn a_repository_without_cargo_toml_is_skipped() {
        let g = graph(&repo_facts(json!(["AGENTS.md"]), json!([]), None, None));
        assert!(FloorCheck.run(&g, &Floor::builtin()).is_empty());
        let g = graph(&good_crate("a"));
        assert!(FloorCheck.run(&g, &Floor::builtin()).is_empty());
    }

    #[test]
    fn missing_pieces_fail() {
        let g = graph(&repo_facts(
            json!(["Cargo.toml", "AGENTS.md"]),
            json!([]),
            None,
            Some("2"),
        ));
        let found = FloorCheck.run(&g, &Floor::builtin());
        let m = messages(&found);
        assert!(m.iter().any(|x| x.contains("has no SECURITY.md")), "{m:?}");
        assert!(m.iter().any(|x| x.contains("no CI workflow")), "{m:?}");
        assert!(m.iter().any(|x| x.contains("pins no toolchain")), "{m:?}");
        assert!(m.iter().any(|x| x.contains("uses resolver 2")), "{m:?}");
        assert!(found.iter().all(|f| f.level == Level::Fail));
        assert_eq!(found.len(), 5 + 1 + 1 + 1);
    }

    #[test]
    fn a_wrong_toolchain_fails() {
        let g = graph(&repo_facts(
            json!(FULL.to_vec()),
            json!(["ci.yml"]),
            Some("1.80.0"),
            Some("3"),
        ));
        let m = messages(&FloorCheck.run(&g, &Floor::builtin()));
        assert_eq!(m.len(), 1);
        assert!(m[0].contains("pins toolchain 1.80.0. Pin 1.95.0."), "{m:?}");
    }

    #[test]
    fn edition_fails_and_rust_version_warns() {
        let mut facts = repo_facts(
            json!(FULL.to_vec()),
            json!(["ci.yml"]),
            Some("1.95.0"),
            Some("3"),
        );
        facts.push(fact("crate:r/a", "cargo.edition", json!("2021")));
        facts.extend(good_crate("b"));
        facts.retain(|f| !(f.subject == "crate:r/b" && f.key == "cargo.rust_version"));
        let found = FloorCheck.run(&graph(&facts), &Floor::builtin());
        let m = messages(&found);
        assert_eq!(m.len(), 2, "{m:?}");
        assert!(
            m.iter()
                .any(|x| x.starts_with("fail crate:r/a") && x.contains("edition 2021"))
        );
        assert!(
            m.iter()
                .any(|x| x.starts_with("warn crate:r/b") && x.contains("no rust-version"))
        );
    }
}
