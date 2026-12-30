//! What `agora health` reads: a repository's tracked text files, and the shape of its Rust
//! source. Only files Git tracks and no links, so private notes and build output stay out. The
//! rules over them are in `agora-work`.

use crate::rust::items_of;
use crate::touched::{attribute, bare, closing, punct};
use crate::{SourceError, start};
use agora_lex::{Kind, Token, tokens};
use std::collections::BTreeSet;
use std::path::Path;

/// Larger files are not read.
const MOST_BYTES: u64 = 1 << 20;
/// Files that may call a Rust function by its name, beside Rust itself.
const PAGES_THAT_CALL: [&str; 5] = ["js", "mjs", "ts", "html", "c"];

/// A tracked file: its path from the root, with `/`, and its text.
#[derive(Clone, Debug, Default)]
pub struct Page {
    /// The path from the repository's root.
    pub path: String,
    /// The whole text.
    pub text: String,
}

/// What one repository tracks, read at the edge.
#[derive(Default)]
pub struct Tree {
    /// Every tracked path.
    pub paths: BTreeSet<String>,
    /// The Rust files.
    pub rust: Vec<Page>,
    /// The Markdown pages.
    pub docs: Vec<Page>,
    /// Scripts and pages that may call Rust by name.
    pub callers: Vec<Page>,
}

/// Reads what the repository at `root` tracks.
pub fn read(root: &Path) -> Result<Tree, SourceError> {
    let ran = start::ask(root, &["ls-files", "-z"])?;
    if !ran.ok {
        return Err(start::failed("git", &ran));
    }
    let mut tree = Tree::default();
    for path in ran.stdout.split('\0').filter(|p| !p.is_empty()) {
        tree.paths.insert(path.to_string());
        let list = match path.rsplit_once('.').map(|(_, end)| end) {
            Some("rs") => &mut tree.rust,
            Some("md") => &mut tree.docs,
            Some(end) if PAGES_THAT_CALL.contains(&end) => &mut tree.callers,
            _ => continue,
        };
        let file = root.join(path);
        // A file deleted but not committed is still tracked.
        let Ok(meta) = std::fs::symlink_metadata(&file) else {
            continue;
        };
        if !meta.is_file() || meta.len() > MOST_BYTES {
            continue;
        }
        let Ok(bytes) = std::fs::read(&file) else {
            continue;
        };
        list.push(Page {
            path: path.to_string(),
            text: String::from_utf8_lossy(&bytes).into_owned(),
        });
    }
    Ok(tree)
}

/// A function with a body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Function {
    /// The name, without any `r#`.
    pub name: String,
    /// The line of its `fn`, counted from 1.
    pub line: u32,
    /// How many lines, from `fn` to the closing brace.
    pub lines: u32,
    /// Whether it carries a test mark.
    pub test: bool,
    /// Whether it is or lies in test code.
    pub in_test: bool,
    /// Whether a usual run leaves it out and it does not say why.
    pub ignored: bool,
}

/// A use of something by a path from the crate's root, `crate::name`, or from the modules above,
/// `super::name`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reach<'a> {
    /// How many modules up the path starts; none when it starts at the root.
    pub up: Option<usize>,
    /// The first name after that.
    pub name: &'a str,
    /// Its line, counted from 1.
    pub line: u32,
}

/// The shape of one Rust file.
#[derive(Default)]
pub struct Shape<'a> {
    /// How many lines are not test code, blank lines and comments among them.
    pub lines: u32,
    /// Each function with a body, in the order of the file.
    pub functions: Vec<Function>,
    /// Each name in code that ships, as often as it is written.
    pub names: Vec<&'a str>,
    /// The public items in code that ships: name and line.
    pub public: Vec<(String, u32)>,
    /// Lines of code that ships where something happens only in a build with debug checks.
    pub debug_only: Vec<u32>,
    /// The paths in code that ships that start at the crate's root or in a module above.
    pub reaches: Vec<Reach<'a>>,
}

/// The names that the path starting at `i` reaches: several when it goes on with braces.
fn reaches<'a>(toks: &[Token<'a>], i: usize) -> Vec<Reach<'a>> {
    let goes_on = |k: usize| punct(toks.get(k), ":") && punct(toks.get(k + 1), ":");
    let mut up = match toks[i].text {
        "crate" => None,
        "super" => Some(1),
        _ => return Vec::new(),
    };
    // `a::super` is no start, and `pub(in crate::a)` is no use.
    if (i > 1 && goes_on(i - 2)) || (i > 0 && toks[i - 1].text == "in") {
        return Vec::new();
    }
    let mut k = i + 1;
    while goes_on(k) && toks.get(k + 2).is_some_and(|t| t.text == "super") {
        up = up.map(|n| n + 1);
        k += 3;
    }
    if !goes_on(k) {
        return Vec::new();
    }
    let reach = |t: &Token<'a>| {
        (t.kind == Kind::Ident).then(|| Reach {
            up,
            name: bare(t.text),
            line: t.line,
        })
    };
    if !punct(toks.get(k + 2), "{") {
        return toks.get(k + 2).and_then(reach).into_iter().collect();
    }
    let (mut depth, mut out) = (0usize, Vec::new());
    for (n, t) in toks.iter().enumerate().skip(k + 2) {
        match t.text {
            "{" => depth += 1,
            "}" => depth -= 1,
            _ if depth == 1 && matches!(toks[n - 1].text, "{" | ",") => out.extend(reach(t)),
            _ => {}
        }
        if depth == 0 {
            break;
        }
    }
    out
}

/// The names a token of an attribute holds: a derive reads paths out of strings too.
fn named<'a>(t: &Token<'a>) -> Vec<&'a str> {
    match t.kind {
        Kind::Ident => vec![bare(t.text)],
        Kind::Literal => (t.text.split(|c: char| !c.is_alphanumeric() && c != '_'))
            .filter(|word| !word.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

/// Reads the shape of a file; `whole` says that all of it is test code.
pub fn shape(text: &str, whole: bool) -> Shape<'_> {
    let toks = tokens(text);
    let mut out = Shape::default();
    // The end of the test item we are in, and what the attributes so far say.
    let mut test_until = if whole { toks.len() } else { 0 };
    let (mut marked, mut ignored) = (false, false);
    let mut shipped_lines = BTreeSet::new();
    let mut tested = 0;
    let mut i = 0;
    while let Some(t) = toks.get(i) {
        let in_test = i < test_until;
        if punct(Some(t), "#") {
            let inner = punct(toks.get(i + 1), "!");
            let open = i + 1 + usize::from(inner);
            if punct(toks.get(open), "[") {
                let close = closing(&toks, open);
                let body = toks.get(open + 1..close).unwrap_or(&[]);
                let (test, cfg_test) = attribute(body);
                marked |= test;
                ignored |= matches!(body, [only] if only.text == "ignore");
                if test || cfg_test {
                    let end = if inner {
                        toks.len()
                    } else {
                        item_end(&toks, close + 1)
                    };
                    // A mark inside a test item adds nothing: its lines are counted already.
                    if let Some(last) = toks.get(end - 1).filter(|_| !in_test) {
                        tested += last.line - t.line + 1;
                    }
                    test_until = test_until.max(end);
                }
                if i >= test_until {
                    if names_debug(body) {
                        out.debug_only.push(t.line);
                    }
                    out.names.extend(body.iter().flat_map(named));
                }
                i = close + 1;
                continue;
            }
        }
        match (t.kind, t.text) {
            (Kind::Keyword, "fn") => {
                let name = toks.get(i + 1).filter(|n| n.kind == Kind::Ident);
                let last = name.and_then(|_| toks.get(item_end(&toks, i) - 1));
                if let (Some(name), Some(last)) = (name, last)
                    && punct(Some(last), "}")
                {
                    out.functions.push(Function {
                        name: bare(name.text).to_string(),
                        line: t.line,
                        lines: last.line - t.line + 1,
                        test: marked,
                        in_test,
                        ignored,
                    });
                }
                (marked, ignored) = (false, false);
            }
            (Kind::Ident, "cfg") if !in_test && punct(toks.get(i + 1), "!") => {
                let end = (i + 2..toks.len()).find(|&k| punct(toks.get(k), ")"));
                if names_debug(&toks[i..end.unwrap_or(i)]) {
                    out.debug_only.push(t.line);
                }
            }
            _ => {}
        }
        if !in_test {
            shipped_lines.insert(t.line);
            if t.kind == Kind::Keyword {
                out.reaches.extend(reaches(&toks, i));
            }
            if t.kind == Kind::Ident {
                out.names.push(bare(t.text));
            }
        }
        i += 1;
    }
    if !whole {
        out.lines = (text.lines().count() as u32).saturating_sub(tested);
    }
    let public = items_of(&toks).into_iter().map(|i| (i.name, i.line));
    out.public = public.filter(|(_, l)| shipped_lines.contains(l)).collect();
    out
}

fn names_debug(body: &[Token<'_>]) -> bool {
    body.iter()
        .any(|t| t.kind == Kind::Ident && t.text == "debug_assertions")
}

/// One past the last token of the item that starts at `from`: its `;`, or the brace that closes
/// its body.
fn item_end(toks: &[Token<'_>], from: usize) -> usize {
    let mut depth = 0usize;
    for (k, t) in toks.iter().enumerate().skip(from) {
        if t.kind != Kind::Punct {
            continue;
        }
        match t.text {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" => depth = depth.saturating_sub(1),
            "}" => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return k + 1;
                }
            }
            ";" if depth == 0 => return k + 1,
            _ => {}
        }
    }
    toks.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_tells_test_code_from_code_that_ships() {
        let text = "pub fn used() {\n    helper();\n}\nfn helper();\n#[cfg(test)]\nmod tests {\n    \
                    pub fn made() {}\n    #[test]\n    #[ignore]\n    fn checks() {\n        \
                    used();\n    }\n}\npub struct After;\n";
        let got = shape(text, false);
        let f = |name: &str, line, lines, test, in_test| Function {
            name: name.into(),
            line,
            lines,
            test,
            in_test,
            ignored: test,
        };
        assert_eq!(
            got.functions,
            [
                f("used", 1, 3, false, false),
                f("made", 7, 1, false, true),
                f("checks", 10, 3, true, true)
            ]
        );
        assert_eq!(got.names, ["used", "helper", "helper", "After"]);
        assert_eq!(got.public, [("used".into(), 1), ("After".into(), 14)]);
        assert!(shape(text, true).names.is_empty(), "all of it is a test");
        assert_eq!(got.lines, 5, "14 lines, 9 of them the test module");
        assert_eq!(shape(text, true).lines, 0);
    }

    #[test]
    fn a_check_that_only_debug_builds_make_is_seen_in_both_forms() {
        let text = "fn a() {\n    if cfg!(debug_assertions) { look(); }\n    #[cfg(debug_assertions)]\n    \
                    look();\n    debug_assert!(true);\n    if cfg!(unix) {}\n}\n#[cfg(test)]\nfn t() { \
                    cfg!(debug_assertions); }\n";
        assert_eq!(shape(text, false).debug_only, [2, 3]);
    }

    #[test]
    fn a_name_that_only_an_attribute_uses_is_used() {
        let text = "#[serde(with = \"hex::short\", default = \"first\")]\n#[own::check]\nstruct A;\n\
                    #[cfg(test)]\n#[only::here]\nfn t() {}\n";
        let got = shape(text, false).names;
        for name in ["hex", "short", "first", "check", "A"] {
            assert!(got.contains(&name), "{name}");
        }
        assert!(!got.contains(&"here"), "a test's own attribute");
    }

    #[test]
    fn paths_from_the_root_and_from_above_are_read_and_no_others() {
        let text = "use crate::a::X;\nuse crate::{b::{Y, z}, c, D};\nuse super::e;\n\
                    use super::super::{f, g::h};\npub(in crate::i) fn k() { crate::j::go() }\n\
                    pub(crate) fn l(o: crate::o::P) { other::crate_name::m() }\nuse super::*;\n\
                    #[cfg(test)]\nmod tests { use crate::n; }";
        let shape = shape(text, false);
        let read: Vec<_> = (shape.reaches.iter())
            .map(|r| (r.up, r.name, r.line))
            .collect();
        let want = [
            (None, "a", 1),
            (None, "b", 2),
            (None, "c", 2),
            (None, "D", 2),
            (Some(1), "e", 3),
            (Some(2), "f", 4),
            (Some(2), "g", 4),
            (None, "j", 5),
            (None, "o", 6),
        ];
        assert_eq!(read, want);
    }

    #[test]
    fn a_torn_file_has_a_shape_too() {
        for text in [
            "#",
            "#[",
            "#[test",
            "fn",
            "fn a(",
            "cfg!(debug_assertions",
            "}}}",
        ] {
            shape(text, false);
        }
    }
}
