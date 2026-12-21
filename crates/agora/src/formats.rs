//! The `formats` of the configuration: shapes that cross a boundary, each with the crates
//! that write and read it. They become facts from the source `config`.

use agora_graph::formats::OUTSIDE;
use agora_model::Fact;
use agora_model::agora_json::{FromJsonError, Value, obj};

/// One version of a format, as the user declares it.
#[derive(Debug, PartialEq)]
pub struct Format {
    pub id: String,
    pub name: String,
    pub v: u32,
    /// Crate ids, `crate:REPO/NAME`, or `outside`, in the order given.
    pub writers: Vec<String>,
    pub readers: Vec<String>,
}

impl Format {
    /// The node id: one per version, so two versions live side by side.
    pub fn subject(&self) -> String {
        format!("format:{}@{}", self.id, self.v)
    }

    /// One fact for the name, one for the version and one per writer and reader, so a
    /// changed reader is one line in `agora diff`.
    pub fn facts(&self, at: &str) -> Vec<Fact> {
        let s = self.subject();
        let fact = |key: &str, value: Value| Fact::new(&s, key, value, "config", at);
        let mut v = vec![
            fact("format.name", Value::from(self.name.as_str())),
            fact("format.v", Value::from(self.v)),
        ];
        v.extend(
            self.writers
                .iter()
                .map(|c| fact("format.writer", Value::from(c.as_str()))),
        );
        v.extend(
            self.readers
                .iter()
                .map(|c| fact("format.reader", Value::from(c.as_str()))),
        );
        v
    }

    /// Public when it names at least one crate and every one sits in a public repository,
    /// the same rule as the catalogue's.
    pub fn is_public(&self, public: &[String]) -> bool {
        self.repos().next().is_some() && self.repos().all(|r| public.iter().any(|p| p == r))
    }

    /// The repositories of its crates.
    pub fn repos(&self) -> impl Iterator<Item = &str> {
        self.writers
            .iter()
            .chain(&self.readers)
            .filter_map(|c| c.strip_prefix("crate:")?.rsplit_once('/').map(|(r, _)| r))
    }
}

/// Reads the `formats` list. Every end is `REPO/CRATE` with a repository from `repos`, or
/// `outside` for a person, an agent or another program.
pub fn read(v: &Value, repos: &[&str]) -> Result<Vec<Format>, FromJsonError> {
    let Value::Array(list) = v else {
        return Err(FromJsonError::expected("an array", v));
    };
    let mut out: Vec<Format> = Vec::new();
    for (i, item) in list.iter().enumerate() {
        let f = read_one(item, repos).map_err(|e| e.in_index(i))?;
        if let Some(first) = out.iter().position(|o| o.id == f.id && o.v == f.v) {
            let m = format!("formats[{first}] is already {}", f.subject());
            return Err(FromJsonError::new(m).in_index(i));
        }
        out.push(f);
    }
    Ok(out)
}

fn read_one(v: &Value, repos: &[&str]) -> Result<Format, FromJsonError> {
    let o = obj(v)?;
    let id: String = o.req("id")?;
    if id.is_empty()
        || id.len() > 48
        || !id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'))
    {
        return Err(FromJsonError::new(
            "use 1 to 48 lowercase letters, digits, hyphens or underscores",
        )
        .in_key("id"));
    }
    let name: String = o.req("name")?;
    if name.trim().is_empty() || name.chars().any(char::is_control) {
        return Err(FromJsonError::new("expected a nonempty name").in_key("name"));
    }
    let v: u32 = o.req("v")?;
    if v == 0 {
        return Err(FromJsonError::new("versions start at 1").in_key("v"));
    }
    let crates = |key: &str| -> Result<Vec<String>, FromJsonError> {
        let list = o.opt::<Vec<String>>(key)?.unwrap_or_default();
        let mut ids: Vec<String> = Vec::new();
        for (i, c) in list.iter().enumerate() {
            let at = |e: FromJsonError| e.in_index(i).in_key(key);
            if c == OUTSIDE {
                if ids.iter().any(|id| id == OUTSIDE) {
                    return Err(at(FromJsonError::new(format!("{c} is named twice"))));
                }
                ids.push(c.clone());
                continue;
            }
            // A repository name may hold slashes and a crate name never does.
            let Some((repo, name)) = c
                .rsplit_once('/')
                .filter(|(r, n)| !r.is_empty() && !n.is_empty())
            else {
                return Err(at(FromJsonError::new("write REPO/CRATE or outside")));
            };
            if !repos.contains(&repo) {
                return Err(at(FromJsonError::new(format!(
                    "{repo} is not a repository in repos"
                ))));
            }
            let id = format!("crate:{repo}/{name}");
            if ids.contains(&id) {
                return Err(at(FromJsonError::new(format!("{c} is named twice"))));
            }
            ids.push(id);
        }
        Ok(ids)
    };
    Ok(Format {
        writers: crates("writers")?,
        readers: crates("readers")?,
        id,
        name,
        v,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_model::agora_json;

    fn parse(text: &str) -> Result<Vec<Format>, String> {
        let v = agora_json::parse(text).expect("json");
        read(&v, &["a", "team/b"]).map_err(|e| e.to_string())
    }

    #[test]
    fn a_format_becomes_one_fact_per_end() {
        let f = parse(
            r#"[{"id":"log","name":"Scan log","v":2,"writers":["a/log"],
                 "readers":["a/cli","team/b/app"]}]"#,
        )
        .expect("valid");
        assert_eq!(f[0].subject(), "format:log@2");
        assert_eq!(f[0].readers, ["crate:a/cli", "crate:team/b/app"]);
        assert_eq!(f[0].repos().collect::<Vec<_>>(), ["a", "a", "team/b"]);
        let facts: Vec<(String, String)> = f[0]
            .facts("t")
            .iter()
            .map(|f| (f.key.clone(), agora_json::to_string(&f.value)))
            .collect();
        assert_eq!(
            facts,
            [
                ("format.name", "\"Scan log\""),
                ("format.v", "2"),
                ("format.writer", "\"crate:a/log\""),
                ("format.reader", "\"crate:a/cli\""),
                ("format.reader", "\"crate:team/b/app\""),
            ]
            .map(|(k, v)| (k.to_string(), v.to_string()))
        );
        assert!(f[0].facts("t").iter().all(|f| f.source == "config"));
    }

    #[test]
    fn outside_is_an_end_with_no_repository() {
        let f = parse(r#"[{"id":"x","name":"X","v":1,"writers":["outside"],"readers":["a/r"]}]"#)
            .expect("valid");
        assert_eq!(f[0].writers, ["outside"]);
        assert_eq!(f[0].repos().collect::<Vec<_>>(), ["a"]);
        assert!(f[0].is_public(&["a".to_string()]));
        let e = parse(r#"[{"id":"x","name":"X","v":1,"readers":["outside","outside"]}]"#)
            .expect_err("twice");
        assert!(e.contains("[0].readers[1]: outside is named twice"), "{e}");
    }

    #[test]
    fn writers_and_readers_may_be_left_out() {
        let f = parse(r#"[{"id":"x","name":"X","v":1}]"#).expect("valid");
        assert!(f[0].writers.is_empty() && f[0].readers.is_empty());
    }

    #[test]
    fn a_format_is_public_when_it_names_only_public_crates() {
        let f = parse(
            r#"[{"id":"x","name":"X","v":1,"writers":["a/w"],"readers":["team/b/r"]},
                {"id":"y","name":"Y","v":1}]"#,
        )
        .expect("valid");
        let public =
            |names: &[&str]| -> Vec<String> { names.iter().map(|s| s.to_string()).collect() };
        assert!(f[0].is_public(&public(&["a", "team/b"])));
        assert!(!f[0].is_public(&public(&["a"])));
        assert!(!f[1].is_public(&public(&["a", "team/b"])), "names no crate");
    }

    #[test]
    fn two_versions_may_live_side_by_side_but_not_twice() {
        assert!(parse(r#"[{"id":"x","name":"X","v":1},{"id":"x","name":"X","v":2}]"#).is_ok());
        let e = parse(r#"[{"id":"x","name":"X","v":1},{"id":"x","name":"Y","v":1}]"#)
            .expect_err("twice");
        assert!(e.contains("[1]: formats[0] is already format:x@1"), "{e}");
    }

    #[test]
    fn bad_entries_name_their_place() {
        let err = |t: &str| parse(t).expect_err("bad");
        assert!(err(r#"{}"#).contains("expected an array"));
        assert!(err(r#"[{"id":"X","name":"X","v":1}]"#).contains("[0].id: use 1 to 48"));
        assert!(err(r#"[{"id":"x","name":" ","v":1}]"#).contains("[0].name: expected a nonempty"));
        assert!(err(r#"[{"id":"x","name":"X","v":0}]"#).contains("[0].v: versions start at 1"));
        assert!(
            err(r#"[{"id":"x","name":"X","v":1,"writers":["core"]}]"#)
                .contains("[0].writers[0]: write REPO/CRATE or outside")
        );
        assert!(
            err(r#"[{"id":"x","name":"X","v":1,"readers":["zz/core"]}]"#)
                .contains("[0].readers[0]: zz is not a repository in repos")
        );
        assert!(
            err(r#"[{"id":"x","name":"X","v":1,"readers":["a/c","a/c"]}]"#)
                .contains("[0].readers[1]: a/c is named twice")
        );
    }
}
