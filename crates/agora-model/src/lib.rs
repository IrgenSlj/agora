//! The parts model: nodes, edges, facts, findings and the vocabulary.

#![cfg_attr(not(test), warn(clippy::unwrap_used))]
#![forbid(unsafe_code)]

pub use agora_json;
/// A JSON value, as facts and attributes carry it.
pub use agora_json::Value;
use agora_json::{FromJson, FromJsonError, Object, ToJson, obj};
use std::collections::BTreeMap;
use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

/// Turns one expression, or a list of them in `[]`, into a [`Value`].
#[macro_export]
macro_rules! json {
    ([$($item:expr),* $(,)?]) => {
        $crate::Value::Array(vec![$($crate::json!($item)),*])
    };
    ($item:expr) => {
        $crate::agora_json::ToJson::to_json(&$item)
    };
}

/// One statement about a subject, as read by a source.
#[derive(Clone, Debug, PartialEq)]
pub struct Fact {
    /// Format version, always 1 today.
    pub v: u32,
    /// What the fact is about: `repo:<name>` or `crate:<repo>/<crate>`.
    pub subject: String,
    /// What is stated, such as `git.branch`.
    pub key: String,
    /// The stated value.
    pub value: Value,
    /// The name of the source that read it.
    pub source: String,
    /// When it was read, RFC 3339 in UTC.
    pub at: String,
}

impl Fact {
    /// Builds a version 1 fact.
    pub fn new(subject: &str, key: &str, value: Value, source: &str, at: &str) -> Fact {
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
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub String);

impl NodeId {
    /// Repository names may contain slashes. Only a crate id has a final package segment.
    pub fn repository(&self) -> Option<&str> {
        self.0.strip_prefix("repo:").or_else(|| {
            self.0
                .strip_prefix("crate:")?
                .rsplit_once('/')
                .map(|(repo, _)| repo)
        })
    }

    /// Structural identity is independent of the display kind.
    pub fn is_repo(&self) -> bool {
        self.0.starts_with("repo:")
    }

    /// A crate id: `crate:REPO/NAME`.
    pub fn is_crate(&self) -> bool {
        self.0.starts_with("crate:")
    }

    /// A format id: `format:ID@V`. A format belongs to no one repository.
    pub fn is_format(&self) -> bool {
        self.0.starts_with("format:")
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A part of the map: a repository, a crate or a format.
#[derive(Clone, Debug, PartialEq)]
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
    pub attrs: BTreeMap<String, Value>,
}

/// How two nodes relate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EdgeKind {
    /// The first holds the second.
    Contains,
    /// The first depends on the second.
    Uses,
    /// The crate writes the format.
    Writes,
    /// The crate reads the format.
    Reads,
}

/// A directed link between two nodes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    /// Where it starts.
    pub from: NodeId,
    /// Where it ends.
    pub to: NodeId,
    /// What it means.
    pub kind: EdgeKind,
}

/// How serious a finding is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// Breaks a rule. The check command exits 1.
    Fail,
    /// Worth fixing, not a broken rule.
    Warn,
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Level::Fail => "fail",
            Level::Warn => "warn",
        })
    }
}

impl ToJson for Level {
    fn to_json(&self) -> Value {
        self.to_string().to_json()
    }
}

impl FromJson for Level {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        match v.as_str() {
            Some("fail") => Ok(Level::Fail),
            Some("warn") => Ok(Level::Warn),
            _ => Err(FromJsonError::new("expected \"fail\" or \"warn\"")),
        }
    }
}

/// What a check found.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    /// The name of the check.
    pub check: String,
    /// How serious it is.
    pub level: Level,
    /// What it is about.
    pub subject: NodeId,
    /// What it says, in plain words.
    pub message: String,
}

/// A kind of part, as shown to people.
#[derive(Clone, Debug, PartialEq)]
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
#[derive(Clone, Debug, PartialEq)]
pub struct LayerDef {
    /// Number, 0 at the bottom.
    pub n: u8,
    /// Short name.
    pub name: String,
    /// What lives there.
    pub holds: String,
}

/// Built-in colours by purpose, shared across every surface. No per-repository names.
pub fn theme(mode: &str) -> &'static agora_json::Object {
    static DATA: std::sync::LazyLock<Value> = std::sync::LazyLock::new(|| {
        agora_json::parse(include_str!("../theme.json")).expect("valid embedded theme")
    });
    DATA.get(mode)
        .and_then(Value::as_object)
        .expect("known built-in theme mode")
}

/// The shared vocabulary: kinds and layers. It is data, in `vocab.json`.
#[derive(Clone, Debug, PartialEq)]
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
        let v = agora_json::parse(include_str!("../vocab.json"))
            .expect("vocab.json is embedded and valid");
        Vocab::from_json(&v).expect("vocab.json has the right shape")
    }

    /// Finds a kind by id.
    pub fn kind(&self, id: &str) -> Option<&KindDef> {
        self.kinds.iter().find(|k| k.id == id)
    }

    /// Validate a package layer from either a manifest or a configured plate.
    pub fn package_layer(&self, value: &Value) -> Option<u8> {
        let number = u8::try_from(value.as_u64()?).ok()?;
        self.layer(number).map(|layer| layer.n)
    }

    /// Repository is a structural kind and is reserved for repository nodes.
    pub fn is_package_kind(&self, id: &str) -> bool {
        id != "repo" && self.kind(id).is_some()
    }

    /// Finds a layer by number.
    pub fn layer(&self, n: u8) -> Option<&LayerDef> {
        self.layers.iter().find(|l| l.n == n)
    }
}

impl ToJson for Fact {
    fn to_json(&self) -> Value {
        Value::Object(
            Object::new()
                .with("v", self.v)
                .with("subject", &self.subject)
                .with("key", &self.key)
                .with("value", &self.value)
                .with("source", &self.source)
                .with("at", &self.at),
        )
    }
}

impl FromJson for Fact {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        let o = obj(v)?;
        Ok(Fact {
            v: o.req("v")?,
            subject: o.req("subject")?,
            key: o.req("key")?,
            value: o.req("value")?,
            source: o.req("source")?,
            at: o.req("at")?,
        })
    }
}

impl ToJson for NodeId {
    fn to_json(&self) -> Value {
        self.0.to_json()
    }
}

impl FromJson for NodeId {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        String::from_json(v).map(NodeId)
    }
}

impl ToJson for Node {
    fn to_json(&self) -> Value {
        Value::Object(
            Object::new()
                .with("id", &self.id)
                .with("kind", &self.kind)
                .with("name", &self.name)
                .with("repo", &self.repo)
                .with("layer", self.layer)
                .with("description", &self.description)
                .with("attrs", &self.attrs),
        )
    }
}

impl FromJson for Node {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        let o = obj(v)?;
        Ok(Node {
            id: o.req("id")?,
            kind: o.req("kind")?,
            name: o.req("name")?,
            repo: o.req("repo")?,
            layer: o.opt("layer")?,
            description: o.opt("description")?,
            attrs: o.req("attrs")?,
        })
    }
}

impl ToJson for EdgeKind {
    fn to_json(&self) -> Value {
        match self {
            EdgeKind::Contains => "contains",
            EdgeKind::Uses => "uses",
            EdgeKind::Writes => "writes",
            EdgeKind::Reads => "reads",
        }
        .to_json()
    }
}

impl FromJson for EdgeKind {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        match v.as_str() {
            Some("contains") => Ok(EdgeKind::Contains),
            Some("uses") => Ok(EdgeKind::Uses),
            Some("writes") => Ok(EdgeKind::Writes),
            Some("reads") => Ok(EdgeKind::Reads),
            _ => Err(FromJsonError::new(
                "expected \"contains\", \"uses\", \"writes\" or \"reads\"",
            )),
        }
    }
}

impl ToJson for Edge {
    fn to_json(&self) -> Value {
        Value::Object(
            Object::new()
                .with("from", &self.from)
                .with("to", &self.to)
                .with("kind", self.kind),
        )
    }
}

impl FromJson for Edge {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        let o = obj(v)?;
        Ok(Edge {
            from: o.req("from")?,
            to: o.req("to")?,
            kind: o.req("kind")?,
        })
    }
}

impl ToJson for Finding {
    fn to_json(&self) -> Value {
        Value::Object(
            Object::new()
                .with("check", &self.check)
                .with("level", self.level)
                .with("subject", &self.subject)
                .with("message", &self.message),
        )
    }
}

impl FromJson for Finding {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        let o = obj(v)?;
        Ok(Finding {
            check: o.req("check")?,
            level: o.req("level")?,
            subject: o.req("subject")?,
            message: o.req("message")?,
        })
    }
}

impl ToJson for KindDef {
    fn to_json(&self) -> Value {
        Value::Object(
            Object::new()
                .with("id", &self.id)
                .with("label", &self.label)
                .with("glyph", &self.glyph)
                .with("ascii", &self.ascii)
                .with("meaning", &self.meaning),
        )
    }
}

impl FromJson for KindDef {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        let o = obj(v)?;
        Ok(KindDef {
            id: o.req("id")?,
            label: o.req("label")?,
            glyph: o.req("glyph")?,
            ascii: o.req("ascii")?,
            meaning: o.req("meaning")?,
        })
    }
}

impl ToJson for LayerDef {
    fn to_json(&self) -> Value {
        Value::Object(
            Object::new()
                .with("n", self.n)
                .with("name", &self.name)
                .with("holds", &self.holds),
        )
    }
}

impl FromJson for LayerDef {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        let o = obj(v)?;
        Ok(LayerDef {
            n: o.req("n")?,
            name: o.req("name")?,
            holds: o.req("holds")?,
        })
    }
}

impl ToJson for Vocab {
    fn to_json(&self) -> Value {
        Value::Object(
            Object::new()
                .with("v", self.v)
                .with("kinds", &self.kinds)
                .with("layers", &self.layers),
        )
    }
}

impl FromJson for Vocab {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        let o = obj(v)?;
        Ok(Vocab {
            v: o.req("v")?,
            kinds: o.req("kinds")?,
            layers: o.req("layers")?,
        })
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

/// Unix seconds from an RFC 3339 time in UTC (`2026-12-16T03:02:11.123Z`), the inverse of
/// [`rfc3339`]; fractions are dropped and a time before 1970 is `None`.
pub fn seconds(at: &str) -> Option<u64> {
    let b = at.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || !at.ends_with('Z') {
        return None;
    }
    let num = |r: std::ops::Range<usize>| at.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (h, min, s) = (num(11..13)?, num(14..16)?, num(17..19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || h > 23 || min > 59 || s > 60 {
        return None;
    }
    // Days-from-civil: turns a calendar date into a day count since 1970-01-01.
    let y = y - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + h * 3600 + min * 60 + s).ok()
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
    fn seconds_reads_what_rfc3339_writes_across_a_leap_day_and_a_new_year() {
        assert_eq!(seconds("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(seconds("2026-12-21T22:28:09Z"), Some(1_797_892_089));
        let leap = seconds("2028-02-29T12:00:00Z").expect("a leap day");
        assert_eq!(rfc3339(leap + 86_400), "2028-03-01T12:00:00Z");
        let last = seconds("2026-12-31T23:59:59Z").expect("the year's last second");
        assert_eq!(rfc3339(last + 1), "2027-01-01T00:00:00Z");
        for bad in [
            "",
            "2026-12-21",
            "2026-13-01T00:00:00Z",
            "2026-12-21T25:00:00Z",
            "0001-01-01T00:00:00Z",
            "x",
        ] {
            assert_eq!(seconds(bad), None, "{bad:?}");
        }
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

    /// A colour's relative luminance, by the web's contrast rule.
    fn luminance(colour: &Value) -> f64 {
        let hex = colour.as_str().expect("a colour is text");
        let part = |at: usize| {
            let c = u8::from_str_radix(&hex[at..at + 2], 16).expect("two hex digits");
            let c = f64::from(c) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5)
    }

    #[test]
    fn a_crate_nobody_depends_on_still_stands_out_from_the_page() {
        for mode in ["dark", "light"] {
            let cube = theme("cube").get(mode).and_then(Value::as_object);
            let low = cube.and_then(|c| c.get("reach-low")).expect("a low end");
            let low = luminance(low);
            let page = luminance(theme(mode).get("bg").expect("a background"));
            let contrast = (low.max(page) + 0.05) / (low.min(page) + 0.05);
            assert!(contrast >= 2.0, "{mode}: {contrast:.2} to 1");
        }
    }

    #[test]
    fn finding_round_trips() {
        let f = Finding {
            check: "licence".into(),
            level: Level::Warn,
            subject: NodeId("crate:r/c".into()),
            message: "Set the licence.".into(),
        };
        let s = agora_json::to_string(&f.to_json());
        assert_eq!(
            s,
            r#"{"check":"licence","level":"warn","subject":"crate:r/c","message":"Set the licence."}"#
        );
        let back = Finding::from_json(&agora_json::parse(&s).expect("parses")).expect("reads");
        assert_eq!(back, f);
        assert_eq!(Level::Fail.to_string(), "fail");
    }

    #[test]
    fn fact_round_trips() {
        let f = Fact::new("repo:x", "git.branch", json!("main"), "git", "t");
        let s = agora_json::to_string(&f.to_json());
        let back = Fact::from_json(&agora_json::parse(&s).expect("parses")).expect("reads");
        assert_eq!(back, f);
    }
}
