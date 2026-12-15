//! The parts model: nodes, edges, facts, findings and the vocabulary.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
pub use serde_json;
/// A JSON value, as facts and attributes carry it.
pub use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

/// One statement about a subject, as read by a source.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fact {
    /// Format version, always 1 today.
    pub v: u32,
    /// What the fact is about: `repo:<name>` or `crate:<repo>/<crate>`.
    pub subject: String,
    /// What is stated, such as `git.branch`.
    pub key: String,
    /// The stated value.
    pub value: serde_json::Value,
    /// The name of the source that read it.
    pub source: String,
    /// When it was read, RFC 3339 in UTC.
    pub at: String,
}

impl Fact {
    /// Builds a version 1 fact.
    pub fn new(subject: &str, key: &str, value: serde_json::Value, source: &str, at: &str) -> Fact {
        Fact {
            v: 1,
            subject: subject.to_string(),
            key: key.to_string(),
            value,
            source: source.to_string(),
            at: at.to_string(),
        }
    }
}

/// The identity of a node, such as `crate:repo/name`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NodeId(pub String);

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A part of the stack: a repository or a crate.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    /// Identity.
    pub id: NodeId,
    /// A kind id from the vocabulary.
    pub kind: String,
    /// Short name.
    pub name: String,
    /// The repository it lives in.
    pub repo: String,
    /// Its layer, when declared.
    pub layer: Option<u8>,
    /// One line about what it is, when declared.
    pub description: Option<String>,
    /// Every other fact about it, by key.
    pub attrs: BTreeMap<String, serde_json::Value>,
}

/// How two nodes relate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum EdgeKind {
    /// The first holds the second.
    Contains,
    /// The first depends on the second.
    Uses,
}

/// A directed link between two nodes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edge {
    /// Where it starts.
    pub from: NodeId,
    /// Where it ends.
    pub to: NodeId,
    /// What it means.
    pub kind: EdgeKind,
}

/// What a check found. Unused until checks exist.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    /// The name of the check.
    pub check: String,
    /// What it is about.
    pub subject: NodeId,
    /// What it says, in plain words.
    pub message: String,
}

/// A kind of part, as shown to people.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KindDef {
    /// Identity, such as `tool`.
    pub id: String,
    /// Name shown in legends.
    pub label: String,
    /// One-cell Unicode glyph.
    pub glyph: String,
    /// One-character fallback.
    pub ascii: String,
    /// What the kind means.
    pub meaning: String,
}

/// A layer of the stack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayerDef {
    /// Number, 0 at the bottom.
    pub n: u8,
    /// Short name.
    pub name: String,
    /// What lives there.
    pub holds: String,
}

/// The shared vocabulary: kinds and layers. It is data, in `vocab.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vocab {
    /// Format version.
    pub v: u32,
    /// Kinds of part.
    pub kinds: Vec<KindDef>,
    /// Layers, bottom first.
    pub layers: Vec<LayerDef>,
}

impl Vocab {
    /// The vocabulary built into the program.
    pub fn builtin() -> Vocab {
        serde_json::from_str(include_str!("../vocab.json"))
            .expect("vocab.json is embedded and valid")
    }

    /// Finds a kind by id.
    pub fn kind(&self, id: &str) -> Option<&KindDef> {
        self.kinds.iter().find(|k| k.id == id)
    }

    /// Finds a layer by number.
    pub fn layer(&self, n: u8) -> Option<&LayerDef> {
        self.layers.iter().find(|l| l.n == n)
    }
}

/// The current time as RFC 3339 in UTC, to the second.
pub fn now_rfc3339() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    rfc3339(secs)
}

/// Formats unix seconds as RFC 3339 in UTC.
pub fn rfc3339(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rest = secs % 86_400;
    // Civil-from-days: turns a day count into a calendar date.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_epochs() {
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339(1_700_000_000), "2023-11-14T22:13:20Z");
        assert_eq!(rfc3339(951_782_400), "2000-02-29T00:00:00Z");
    }

    #[test]
    fn now_has_the_right_shape() {
        let s = now_rfc3339();
        assert_eq!(s.len(), 20);
        assert!(s.ends_with('Z'));
    }

    #[test]
    fn vocab_is_complete() {
        let v = Vocab::builtin();
        assert_eq!(v.kinds.len(), 7);
        assert_eq!(v.layers.len(), 8);
        assert_eq!(v.kind("tool").expect("tool exists").label, "tool");
        assert!(v.kind("nope").is_none());
        assert_eq!(v.layer(7).expect("layer 7").name, "Interface");
        let mut glyphs: Vec<_> = v.kinds.iter().map(|k| k.glyph.clone()).collect();
        glyphs.sort();
        glyphs.dedup();
        assert_eq!(glyphs.len(), 7);
    }

    #[test]
    fn fact_round_trips() {
        let f = Fact::new(
            "repo:x",
            "git.branch",
            serde_json::json!("main"),
            "git",
            "t",
        );
        let s = serde_json::to_string(&f).expect("serialises");
        assert_eq!(serde_json::from_str::<Fact>(&s).expect("parses"), f);
    }
}
