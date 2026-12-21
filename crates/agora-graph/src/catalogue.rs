//! The catalogue: the public crates and formats, as data that is safe to publish.
//!
//! It holds names, kinds, layers, the text the crates state about themselves and the names of
//! their public items, with the file each sits in, relative to the crate. It never holds
//! a path to a machine, a branch, a change count, a head id or the content of a file. Nothing from a
//! repository that is not public gets in, not even as the name of a crate that is used.

use crate::Graph;
use crate::formats::declared;
use agora_model::agora_json::{Object, ToJson};
use agora_model::{EdgeKind, Fact, Node, NodeId, Value};
use std::collections::BTreeSet;

/// The public crates of the public repositories.
#[derive(Debug, PartialEq)]
pub struct Catalogue {
    /// Format version.
    pub v: u8,
    /// The public repositories, by name.
    pub repos: Vec<CatalogueRepo>,
    /// Formats whose every declared crate is public, by id and version.
    pub formats: Vec<CatalogueFormat>,
}

/// One format version and the crates that write and read it.
#[derive(Debug, PartialEq)]
pub struct CatalogueFormat {
    /// The format's id, without its version.
    pub id: String,
    /// What people call it.
    pub name: String,
    /// Its version.
    pub v: u32,
    /// The crates that write it, sorted by id.
    pub writers: Vec<NodeId>,
    /// The crates that read it, sorted by id.
    pub readers: Vec<NodeId>,
}

/// One public repository.
#[derive(Debug, PartialEq)]
pub struct CatalogueRepo {
    /// The repository name.
    pub name: String,
    /// Its crates, by name.
    pub crates: Vec<CatalogueCrate>,
}

/// One crate: what it is, where it sits and what it uses.
#[derive(Debug, PartialEq)]
pub struct CatalogueCrate {
    /// The crate name.
    pub name: String,
    /// What kind of part it is.
    pub kind: String,
    /// Its layer, if known.
    pub layer: Option<u8>,
    /// What the crate says it is, if anything.
    pub description: Option<String>,
    /// Its licence, if stated.
    pub licence: Option<String>,
    /// Its version.
    pub version: Option<String>,
    /// Its Rust edition.
    pub edition: Option<String>,
    /// Its target kinds, sorted.
    pub targets: Vec<String>,
    /// Its modules, sorted.
    pub modules: Vec<String>,
    /// Public crates it uses, sorted by id. JSON keeps both ids and distinct bare names.
    pub uses: Vec<NodeId>,
    /// Its public items, by file and name.
    pub items: Vec<CatalogueItem>,
}

/// One public item. It has no line, so the catalogue changes less often.
#[derive(Debug, PartialEq)]
pub struct CatalogueItem {
    /// `fn`, `method`, `struct`, `enum`, `union`, `trait`, `type`, `const`, `static` or `mod`.
    pub kind: String,
    /// The item's name.
    pub name: String,
    /// The file, relative to the crate's folder.
    pub path: String,
}

/// Builds the catalogue for the repositories named in `public`.
pub fn catalogue(graph: &Graph, public: &[String]) -> Catalogue {
    let names: BTreeSet<&String> = public.iter().collect();
    let repos = graph
        .repos()
        .into_iter()
        .filter(|r| names.contains(&r.name))
        .map(|r| r.name.as_str())
        .collect::<BTreeSet<&str>>()
        .into_iter()
        .map(|name| CatalogueRepo {
            name: name.to_string(),
            crates: graph
                .crates_in(name)
                .into_iter()
                .map(|n| krate(graph, n, &names))
                .collect(),
        })
        .collect();
    Catalogue {
        v: 1,
        repos,
        formats: formats(graph, &names),
    }
}

/// A format is public when it names at least one crate and every crate it names sits in a
/// public repository. Declared crates count, found or not, so a typo cannot publish it; the
/// outside end names no repository and does not count.
fn formats(graph: &Graph, public: &BTreeSet<&String>) -> Vec<CatalogueFormat> {
    let public_crate = |id: &NodeId| {
        id.repository()
            .is_some_and(|r| public.iter().any(|p| p.as_str() == r))
    };
    graph
        .formats()
        .into_iter()
        .filter_map(|n| {
            let writers = declared(n, EdgeKind::Writes);
            let readers = declared(n, EdgeKind::Reads);
            let crates: Vec<&NodeId> = writers
                .iter()
                .chain(&readers)
                .filter(|c| c.is_crate())
                .collect();
            if crates.is_empty() || !crates.into_iter().all(public_crate) {
                return None;
            }
            Some(CatalogueFormat {
                id: n.attrs.get("format.id")?.as_str()?.to_string(),
                name: n.name.clone(),
                v: u32::try_from(n.attrs.get("format.v")?.as_u64()?).ok()?,
                writers,
                readers,
            })
        })
        .collect()
}

fn krate(graph: &Graph, node: &Node, public: &BTreeSet<&String>) -> CatalogueCrate {
    let text = |key: &str| {
        node.attrs
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_string)
    };
    let list = |key: &str| -> Vec<String> {
        let set: BTreeSet<String> = node
            .attrs
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        set.into_iter().collect()
    };
    let uses: BTreeSet<NodeId> = graph
        .uses(&node.id)
        .into_iter()
        .filter_map(|id| graph.node(id))
        .filter(|n| public.contains(&n.repo))
        .map(|n| n.id.clone())
        .collect();
    CatalogueCrate {
        name: node.name.clone(),
        kind: node.kind.clone(),
        layer: node.layer,
        description: node.description.clone(),
        licence: text("cargo.license"),
        version: text("cargo.version"),
        edition: text("cargo.edition"),
        targets: list("cargo.targets"),
        modules: list("cargo.modules"),
        uses: uses.into_iter().collect(),
        items: items(node),
    }
}

fn items(node: &Node) -> Vec<CatalogueItem> {
    let mut out: Vec<CatalogueItem> = node
        .attrs
        .get("rust.items")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|i| {
            let text = |key: &str| i.get(key).and_then(Value::as_str).map(str::to_string);
            Some(CatalogueItem {
                kind: text("kind")?,
                name: text("name")?,
                path: text("path")?,
            })
        })
        .collect();
    out.sort_by(|a, b| (&a.path, &a.name, &a.kind).cmp(&(&b.path, &b.name, &b.kind)));
    out
}

impl ToJson for CatalogueItem {
    fn to_json(&self) -> Value {
        Value::Object(
            Object::new()
                .with("kind", &self.kind)
                .with("name", &self.name)
                .with("path", &self.path),
        )
    }
}

impl ToJson for CatalogueCrate {
    fn to_json(&self) -> Value {
        let names: BTreeSet<&str> = self.uses.iter().map(bare_name).collect();
        let names: Vec<&str> = names.into_iter().collect();
        Value::Object(
            Object::new()
                .with("name", &self.name)
                .with("kind", &self.kind)
                .with("layer", self.layer)
                .with("description", &self.description)
                .with("licence", &self.licence)
                .with("version", &self.version)
                .with("edition", &self.edition)
                .with("targets", &self.targets)
                .with("modules", &self.modules)
                .with("uses", names)
                .with("use_ids", &self.uses)
                .with("items", &self.items),
        )
    }
}

impl ToJson for CatalogueRepo {
    fn to_json(&self) -> Value {
        Value::Object(
            Object::new()
                .with("name", &self.name)
                .with("crates", &self.crates),
        )
    }
}

impl ToJson for CatalogueFormat {
    fn to_json(&self) -> Value {
        let names = |ids: &[NodeId]| -> Vec<String> {
            ids.iter()
                .map(|id| id.0.strip_prefix("crate:").unwrap_or(&id.0).to_string())
                .collect()
        };
        Value::Object(
            Object::new()
                .with("id", &self.id)
                .with("name", &self.name)
                .with("v", self.v)
                .with("writers", names(&self.writers))
                .with("readers", names(&self.readers)),
        )
    }
}

impl ToJson for Catalogue {
    fn to_json(&self) -> Value {
        Value::Object(
            Object::new()
                .with("v", self.v)
                .with("repos", &self.repos)
                .with("formats", &self.formats),
        )
    }
}

/// The catalogue as facts, keyed as a scan would key them: the public page draws from these.
/// They carry no time, so the same catalogue always gives the same facts.
pub fn facts(cat: &Catalogue) -> Vec<Fact> {
    let mut facts = Vec::new();
    for repo in &cat.repos {
        for k in &repo.crates {
            let subject = format!("crate:{}/{}", repo.name, k.name);
            let mut put = |key: &str, value: Value| {
                facts.push(Fact::new(&subject, key, value, SOURCE, "0"));
            };
            put("cargo.kind", Value::from(k.kind.as_str()));
            if let Some(layer) = k.layer {
                put("cargo.layer", Value::from(i32::from(layer)));
            }
            let texts = [
                ("cargo.description", &k.description),
                ("cargo.license", &k.licence),
                ("cargo.version", &k.version),
                ("cargo.edition", &k.edition),
            ];
            for (key, text) in texts {
                if let Some(t) = text {
                    put(key, Value::from(t.as_str()));
                }
            }
            let lists = [("cargo.targets", &k.targets), ("cargo.modules", &k.modules)];
            for (key, items) in lists {
                if !items.is_empty() {
                    let items: Vec<Value> = items.iter().map(|i| Value::from(i.as_str())).collect();
                    put(key, Value::Array(items));
                }
            }
            for used in &k.uses {
                put("cargo.uses", Value::from(used.0.as_str()));
            }
        }
    }
    for f in &cat.formats {
        let subject = format!("format:{}@{}", f.id, f.v);
        let mut put = |key: &str, value: Value| {
            facts.push(Fact::new(&subject, key, value, SOURCE, "0"));
        };
        put("format.name", Value::from(f.name.as_str()));
        put("format.v", Value::from(f.v));
        for (key, ids) in [("format.writer", &f.writers), ("format.reader", &f.readers)] {
            for id in ids {
                put(key, Value::from(id.0.as_str()));
            }
        }
    }
    facts
}

/// One fact per public item, so a log of the catalogue names each item that comes or goes.
pub fn item_facts(cat: &Catalogue) -> Vec<Fact> {
    let mut facts = Vec::new();
    for repo in &cat.repos {
        for k in &repo.crates {
            let subject = format!("crate:{}/{}", repo.name, k.name);
            for item in &k.items {
                facts.push(Fact::new(
                    &subject,
                    "catalogue.item",
                    item.to_json(),
                    SOURCE,
                    "0",
                ));
            }
        }
    }
    facts
}

const SOURCE: &str = "catalogue";

/// The crate's own name, without its repository.
fn bare_name(id: &NodeId) -> &str {
    id.0.rsplit_once('/').map_or(id.0.as_str(), |(_, n)| n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_model::agora_json::to_canonical;
    use agora_model::{agora_json, json};
    use std::path::PathBuf;

    fn f(subject: &str, key: &str, value: Value) -> Fact {
        Fact::new(subject, key, value, "test", "t")
    }

    fn item(kind: &str, name: &str, path: &str, line: u32) -> Value {
        let mut o = Object::new();
        o.insert("kind", kind);
        o.insert("name", name);
        o.insert("path", path);
        o.insert("line", line);
        Value::Object(o)
    }

    fn graph() -> Graph {
        Graph::from_facts(&graph_facts(), &repos())
    }

    fn repos() -> [(String, PathBuf); 2] {
        [
            ("pub".to_string(), PathBuf::from("/home/someone/x")),
            ("priv".to_string(), PathBuf::from("/home/someone/y")),
        ]
    }

    fn graph_facts() -> Vec<Fact> {
        let mut facts = Vec::new();
        for (repo, name, dir) in [
            ("pub", "zed", "/home/someone/x/zed"),
            ("pub", "abe", "/home/someone/x/abe"),
            ("priv", "secret", "/home/someone/y/secret"),
        ] {
            let s = format!("crate:{repo}/{name}");
            facts.push(f(&s, "cargo.manifest_dir", json!(dir)));
            facts.push(f(&s, "cargo.targets", json!(["lib", "bin"])));
            facts.push(f(&s, "cargo.modules", json!(["b", "a"])));
            facts.push(f(&s, "cargo.license", json!("MIT")));
        }
        facts.push(f(
            "crate:pub/abe",
            "rust.items",
            Value::Array(vec![
                item("fn", "second", "src/lib.rs", 9),
                item("struct", "First", "src/lib.rs", 2),
            ]),
        ));
        facts.push(f("crate:pub/abe", "cargo.layer", json!(2)));
        facts.push(f(
            "crate:pub/abe",
            "cargo.description",
            json!("Does things"),
        ));
        facts.push(f("crate:pub/zed", "cargo.uses", json!("crate:pub/abe")));
        facts.push(f("crate:pub/zed", "cargo.uses", json!("crate:priv/secret")));
        facts.push(f("crate:pub/abe", "cargo.uses", json!("crate:priv/secret")));
        facts.push(f("repo:pub", "git.branch", json!("feature/hidden-branch")));
        facts.push(f("repo:pub", "git.head", json!("deadbeef1234")));
        facts.push(f("repo:priv", "git.branch", json!("private-branch")));
        facts
    }

    fn public() -> Vec<String> {
        vec!["pub".to_string()]
    }

    #[test]
    fn crates_come_in_name_order_and_lists_are_sorted() {
        let c = catalogue(&graph(), &public());
        assert_eq!(c.repos.len(), 1);
        let names: Vec<&str> = c.repos[0].crates.iter().map(|k| k.name.as_str()).collect();
        assert_eq!(names, ["abe", "zed"]);
        assert_eq!(c.repos[0].crates[0].targets, ["bin", "lib"]);
        assert_eq!(c.repos[0].crates[0].modules, ["a", "b"]);
    }

    #[test]
    fn items_come_without_lines_in_file_and_name_order() {
        let c = catalogue(&graph(), &public());
        let abe = &c.repos[0].crates[0];
        let names: Vec<&str> = abe.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["First", "second"]);
        assert!(c.repos[0].crates[1].items.is_empty());
        let text = to_canonical(&c.to_json());
        assert!(text.contains(r#""items":[{"kind":"struct","name":"First","path":"src/lib.rs"}"#));
        assert!(!text.contains("line"));
    }

    #[test]
    fn repositories_come_in_name_order() {
        let both = vec!["pub".to_string(), "priv".to_string()];
        let c = catalogue(&graph(), &both);
        let names: Vec<&str> = c.repos.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["priv", "pub"]);
    }

    #[test]
    fn missing_things_are_null() {
        let c = catalogue(&graph(), &public());
        let zed = &c.repos[0].crates[1];
        assert_eq!(zed.layer, None);
        assert_eq!(zed.description, None);
        let json = to_canonical(&zed.to_json());
        assert!(json.contains(r#""layer":null"#), "{json}");
        assert!(json.contains(r#""description":null"#), "{json}");
    }

    #[test]
    fn private_uses_are_dropped() {
        let c = catalogue(&graph(), &public());
        assert_eq!(
            c.repos[0].crates[1].uses,
            [NodeId("crate:pub/abe".to_string())]
        );
        assert!(c.repos[0].crates[0].uses.is_empty());
    }

    /// `user` uses the crate `same` of one repository; two public and one private have one.
    fn same_names(target: &str) -> Catalogue {
        let mut facts = vec![f("crate:a/user", "cargo.uses", json!(target))];
        for repo in ["a", "b", "c", "hid"] {
            let s = format!("crate:{repo}/same");
            facts.push(f(&s, "cargo.targets", json!(["lib"])));
        }
        let repos = ["a", "b", "c", "hid"].map(|r| (r.to_string(), PathBuf::from(r)));
        let public = ["a", "b", "c"].map(str::to_string);
        catalogue(&Graph::from_facts(&facts, &repos), &public)
    }

    #[test]
    fn a_use_keeps_its_repository_when_crates_share_a_name() {
        let targets = |cat: &Catalogue| -> Vec<Value> {
            let of_uses = |f: &Fact| f.key == "cargo.uses";
            let found = facts(cat).into_iter().filter(of_uses);
            found.map(|f| f.value).collect()
        };
        for to in ["crate:c/same", "crate:b/same", "crate:a/same"] {
            let cat = same_names(to);
            assert_eq!(targets(&cat), [json!(to)]);
            let json = to_canonical(&cat.to_json());
            assert!(json.contains(r#""uses":["same"]"#), "{json}");
        }
        assert!(targets(&same_names("crate:hid/same")).is_empty());
    }

    #[test]
    fn catalogue_json_distinguishes_public_targets_with_one_bare_name() {
        let repos = ["app", "b", "c", "private"].map(|r| (r.to_string(), PathBuf::from(r)));
        let mut facts = Vec::new();
        for id in ["crate:c/same", "crate:private/same", "crate:b/same"] {
            facts.push(f(id, "cargo.targets", json!(["lib"])));
            facts.push(f("crate:app/tool", "cargo.uses", json!(id)));
        }
        let graph = Graph::from_facts(&facts, &repos);
        let cat = catalogue(&graph, &["app", "b", "c"].map(str::to_string));
        let tool = cat.repos[0].crates[0].to_json();
        assert_eq!(tool.get("uses"), Some(&json!(["same"])));
        assert_eq!(
            tool.get("use_ids"),
            Some(&json!(["crate:b/same", "crate:c/same"]))
        );
        assert!(!to_canonical(&cat.to_json()).contains("private"));
    }

    #[test]
    fn a_format_is_published_only_when_all_its_crates_are_public() {
        let mut extra = Vec::new();
        let mut format = |id: &str, ends: &[(&str, &str)]| {
            let s = format!("format:{id}@1");
            extra.push(f(&s, "format.name", json!(id)));
            extra.push(f(&s, "format.v", json!(1)));
            for (key, krate) in ends {
                extra.push(f(&s, key, json!(krate)));
            }
        };
        format(
            "open",
            &[
                ("format.writer", "crate:pub/abe"),
                ("format.reader", "crate:pub/zed"),
            ],
        );
        format(
            "mixed",
            &[
                ("format.writer", "crate:pub/abe"),
                ("format.reader", "crate:priv/secret"),
            ],
        );
        // A missing crate in a public repository still counts as public: it names nothing private.
        format("typo", &[("format.writer", "crate:pub/abx")]);
        format("bare", &[]);
        let mut all = graph_facts();
        all.extend(extra);
        let g = Graph::from_facts(&all, &repos());
        let cat = catalogue(&g, &public());
        let ids: Vec<&str> = cat.formats.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, ["open", "typo"]);
        let text = to_canonical(&cat.to_json());
        assert!(
            text.contains(
                r#"{"id":"open","name":"open","readers":["pub/zed"],"v":1,"writers":["pub/abe"]}"#
            ),
            "{text}"
        );
        assert!(
            !text.contains("secret") && !text.contains("mixed"),
            "{text}"
        );
        let keys: Vec<String> = facts(&cat)
            .iter()
            .filter(|f| f.subject == "format:open@1")
            .map(|f| format!("{} {}", f.key, to_canonical(&f.value)))
            .collect();
        assert_eq!(
            keys,
            [
                "format.name \"open\"",
                "format.v 1",
                "format.writer \"crate:pub/abe\"",
                "format.reader \"crate:pub/zed\"",
            ]
        );
    }

    #[test]
    fn no_public_repository_gives_an_empty_catalogue() {
        assert!(catalogue(&graph(), &[]).repos.is_empty());
    }

    #[test]
    fn two_runs_give_the_same_bytes() {
        let a = to_canonical(&catalogue(&graph(), &public()).to_json());
        let b = to_canonical(&catalogue(&graph(), &public()).to_json());
        assert_eq!(a, b);
    }

    #[test]
    fn nothing_private_leaks() {
        let both_ways = [public(), vec!["pub".to_string(), "priv".to_string()]];
        let text = to_canonical(&catalogue(&graph(), &both_ways[0]).to_json());
        for secret in [
            "/home/someone",
            "someone",
            "hidden-branch",
            "deadbeef",
            "private-branch",
            "priv",
            "secret",
            "manifest_dir",
        ] {
            assert!(!text.contains(secret), "{secret} leaked: {text}");
        }
    }

    #[test]
    fn catalogue_facts_are_stable_public_and_one_per_item() {
        let cat = catalogue(&graph(), &public());
        let mut all = facts(&cat);
        all.extend(item_facts(&cat));
        let text: Vec<String> = all
            .iter()
            .map(|f| {
                format!(
                    "{} {} {}",
                    f.subject,
                    f.key,
                    agora_json::to_canonical(&f.value)
                )
            })
            .collect();
        let joined = text.join("\n");
        for hidden in ["someone", "secret", "deadbeef", "hidden-branch", "\"line\""] {
            assert!(!joined.contains(hidden), "{hidden} leaked:\n{joined}");
        }
        assert!(all.iter().all(|f| f.at == "0" && f.source == "catalogue"));
        let items: Vec<&String> = text
            .iter()
            .filter(|t| t.contains("catalogue.item"))
            .collect();
        assert_eq!(items.len(), 2, "{joined}");
        assert!(joined.contains("crate:pub/zed cargo.uses \"crate:pub/abe\""));
        let again = catalogue(&graph(), &public());
        assert_eq!(facts(&again), facts(&cat));
    }
}
