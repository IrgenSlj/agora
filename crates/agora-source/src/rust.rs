//! Reads Rust source: which files a crate has, and its public items.

use crate::SourceError;
use agora_lex::{Kind, Token, tokens};
use std::path::{Path, PathBuf};

/// A public item: declared `pub` with no restriction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// `fn`, `method`, `struct`, `enum`, `union`, `trait`, `type`, `const`, `static` or `mod`.
    pub kind: &'static str,
    /// The name, without any `r#`.
    pub name: String,
    /// The line of the name, counted from 1.
    pub line: u32,
}

/// Every `.rs` file under `dir`, as paths relative to it, in name order.
/// Skips `target` folders, hidden folders and folders of other crates. A folder that
/// cannot be read is an error, so a list is never silently short.
pub fn files(dir: &Path) -> Result<Vec<PathBuf>, SourceError> {
    files_matching(dir, &|_| true)
}

/// Walk only the included paths. The predicate receives paths relative to the walk root.
pub(crate) fn files_matching(
    dir: &Path,
    include: &dyn Fn(&Path) -> bool,
) -> Result<Vec<PathBuf>, SourceError> {
    fn walk(
        root: &Path,
        rel: &Path,
        out: &mut Vec<PathBuf>,
        include: &dyn Fn(&Path) -> bool,
    ) -> Result<(), SourceError> {
        let here = root.join(rel);
        let fail = |e: std::io::Error| SourceError::Read {
            path: here.clone(),
            message: e.to_string(),
        };
        for entry in std::fs::read_dir(&here).map_err(fail)? {
            let entry = entry.map_err(fail)?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = rel.join(&name);
            if !include(&path) {
                continue;
            }
            let kind = entry.file_type().map_err(fail)?;
            if kind.is_dir() {
                if name == "target" || name.starts_with('.') {
                    continue;
                }
                if !root.join(&path).join("Cargo.toml").exists() {
                    walk(root, &path, out, include)?;
                }
            } else if kind.is_file() && name.ends_with(".rs") {
                out.push(path);
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(dir, Path::new(""), &mut out, include)?;
    out.sort();
    Ok(out)
}

fn is(t: Option<&Token<'_>>, kind: Kind, text: &str) -> bool {
    t.is_some_and(|t| t.kind == kind && t.text == text)
}

/// The kind of item that starts at token `at`, with the index of its name token.
fn declared(toks: &[Token<'_>], mut at: usize, in_impl: bool) -> Option<(&'static str, usize)> {
    loop {
        let t = toks.get(at)?;
        let next = toks.get(at + 1);
        match (t.kind, t.text) {
            (Kind::Keyword, "const")
                if next.is_some_and(|n| {
                    n.kind == Kind::Keyword
                        && matches!(n.text, "fn" | "unsafe" | "async" | "extern")
                }) =>
            {
                at += 1;
            }
            (Kind::Keyword, "async" | "unsafe") => at += 1,
            (Kind::Keyword, "extern") => {
                at += 1;
                if toks.get(at).is_some_and(|t| t.kind == Kind::Literal) {
                    at += 1;
                }
            }
            _ => break,
        }
    }
    let t = toks.get(at)?;
    let kind = match (t.kind, t.text) {
        (Kind::Keyword, "fn") if in_impl => "method",
        (Kind::Keyword, "fn") => "fn",
        (Kind::Keyword, "struct") => "struct",
        (Kind::Keyword, "enum") => "enum",
        (Kind::Keyword, "trait") => "trait",
        (Kind::Keyword, "type") => "type",
        (Kind::Keyword, "const") => "const",
        (Kind::Keyword, "static") => "static",
        (Kind::Keyword, "mod") => "mod",
        (Kind::Ident, "union") if toks.get(at + 1).is_some_and(|n| n.kind == Kind::Ident) => {
            "union"
        }
        _ => return None,
    };
    at += 1;
    if kind == "static" && is(toks.get(at), Kind::Keyword, "mut") {
        at += 1;
    }
    Some((kind, at))
}

/// The public items of one file, in the order they are written.
///
/// An item is public when it is `pub` with no restriction: `pub(crate)` and the like are
/// left out, as are `pub use`, struct fields, `const _` and macros. A `fn` inside an
/// `impl` block is a method.
pub fn items(text: &str) -> Vec<Item> {
    items_of(&tokens(text))
}

/// [`items`] of a file already cut into tokens.
pub(crate) fn items_of(toks: &[Token<'_>]) -> Vec<Item> {
    let mut out = Vec::new();
    let mut blocks: Vec<bool> = Vec::new();
    let mut impl_next = false;
    for (i, t) in toks.iter().enumerate() {
        match (t.kind, t.text) {
            (Kind::Punct, "{") => {
                blocks.push(impl_next);
                impl_next = false;
            }
            (Kind::Punct, "}") => {
                blocks.pop();
            }
            (Kind::Punct, ";") => impl_next = false,
            (Kind::Keyword, "impl") => {
                let before = i.checked_sub(1).map(|p| &toks[p]);
                impl_next = before.is_none_or(|b| {
                    matches!(b.text, "{" | "}" | ";" | "]" | "unsafe" | "default")
                        && b.kind != Kind::Literal
                });
            }
            (Kind::Keyword, "pub") => {
                if is(toks.get(i + 1), Kind::Punct, "(") {
                    continue;
                }
                let in_impl = blocks.last().copied().unwrap_or(false);
                let Some((kind, at)) = declared(toks, i + 1, in_impl) else {
                    continue;
                };
                let Some(name) = toks.get(at).filter(|n| n.kind == Kind::Ident) else {
                    continue;
                };
                let bare = name.text.strip_prefix("r#").unwrap_or(name.text);
                if bare == "_" {
                    continue;
                }
                out.push(Item {
                    kind,
                    name: bare.to_string(),
                    line: name.line,
                });
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn got(text: &str) -> Vec<(&'static str, String)> {
        items(text).into_iter().map(|i| (i.kind, i.name)).collect()
    }

    fn one(kind: &'static str, name: &str) -> Vec<(&'static str, String)> {
        vec![(kind, name.to_string())]
    }

    #[test]
    fn what_cannot_be_read_is_an_error_and_not_a_shorter_list() {
        let dir = std::env::temp_dir().join(format!("agora-rust-read-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("folder.rs")).expect("temp dir");
        std::fs::write(dir.join("a.rs"), "pub fn a() {}").expect("write");
        std::fs::write(dir.join("b.rs"), [0xff, 0xfe]).expect("write");
        let listed = files(&dir);
        let folder = files(&dir.join("a.rs"));
        let gone = crate::source_text(&dir.join("folder.rs"));
        let foreign = crate::source_text(&dir.join("b.rs"));
        std::fs::remove_dir_all(&dir).expect("cleanup");
        assert_eq!(
            listed.expect("reads"),
            [Path::new("a.rs"), Path::new("b.rs")]
        );
        assert!(
            matches!(folder, Err(SourceError::Read { .. })),
            "{folder:?}"
        );
        assert!(matches!(gone, Err(SourceError::Read { .. })), "{gone:?}");
        assert_eq!(foreign.expect("reads"), None);
    }

    #[test]
    fn every_kind() {
        assert_eq!(got("pub fn a() {}"), one("fn", "a"));
        assert_eq!(got("pub struct A;"), one("struct", "A"));
        assert_eq!(got("pub enum A { X }"), one("enum", "A"));
        assert_eq!(got("pub union A { x: u8 }"), one("union", "A"));
        assert_eq!(got("pub trait A {}"), one("trait", "A"));
        assert_eq!(got("pub type A = u8;"), one("type", "A"));
        assert_eq!(got("pub const A: u8 = 1;"), one("const", "A"));
        assert_eq!(got("pub static A: u8 = 1;"), one("static", "A"));
        assert_eq!(got("pub static mut A: u8 = 1;"), one("static", "A"));
        assert_eq!(got("pub mod a;"), one("mod", "a"));
        assert_eq!(got("pub mod a { }"), one("mod", "a"));
    }

    #[test]
    fn restricted_items_are_skipped() {
        for s in [
            "pub(crate) fn a() {}",
            "pub(super) struct A;",
            "pub(self) fn a() {}",
            "pub(in crate::x) fn a() {}",
        ] {
            assert!(got(s).is_empty(), "{s}");
        }
    }

    #[test]
    fn qualifiers_are_skipped() {
        assert_eq!(got("pub const fn a() {}"), one("fn", "a"));
        assert_eq!(got("pub async fn a() {}"), one("fn", "a"));
        assert_eq!(got("pub unsafe fn a() {}"), one("fn", "a"));
        assert_eq!(got("pub const unsafe fn a() {}"), one("fn", "a"));
        assert_eq!(got("pub extern fn a() {}"), one("fn", "a"));
        assert_eq!(got("pub extern \"C\" fn a() {}"), one("fn", "a"));
        assert_eq!(got("pub unsafe extern \"C\" fn a() {}"), one("fn", "a"));
        assert_eq!(got("pub unsafe trait A {}"), one("trait", "A"));
    }

    #[test]
    fn not_items() {
        assert!(got("pub use a::b;").is_empty());
        assert!(got("pub struct A { pub name: u8, pub(crate) other: u8 }") == one("struct", "A"));
        assert!(got("pub const _: () = ();").is_empty());
        assert!(got("macro_rules! m { () => {} }").is_empty());
        assert!(got("pub extern crate a;").is_empty());
    }

    #[test]
    fn methods_and_functions() {
        let text = "pub fn f() {}\nimpl A {\n    pub fn m(&self) {}\n    fn private() {}\n}\n\
                    pub fn g() {}\nimpl<T> B<T> where T: Fn() {\n    pub const fn n() {}\n}\n";
        assert_eq!(
            got(text),
            vec![
                ("fn", "f".to_string()),
                ("method", "m".to_string()),
                ("fn", "g".to_string()),
                ("method", "n".to_string()),
            ]
        );
    }

    #[test]
    fn impl_in_a_signature_does_not_open_an_impl_block() {
        let text = "pub fn f() -> impl Iterator<Item = u8> { pub fn inner() {} }";
        assert_eq!(
            got(text),
            vec![("fn", "f".to_string()), ("fn", "inner".to_string())]
        );
    }

    #[test]
    fn nested_mod_blocks() {
        let text = "pub mod a {\n    pub fn x() {}\n    pub mod b {\n        pub struct S;\n    }\n}\n\
                    impl A { pub fn m() {} }\npub fn after() {}\n";
        assert_eq!(
            got(text),
            vec![
                ("mod", "a".to_string()),
                ("fn", "x".to_string()),
                ("mod", "b".to_string()),
                ("struct", "S".to_string()),
                ("method", "m".to_string()),
                ("fn", "after".to_string()),
            ]
        );
    }

    #[test]
    fn raw_identifiers_lose_their_prefix() {
        assert_eq!(got("pub fn r#match() {}"), one("fn", "match"));
    }

    #[test]
    fn lines_are_those_of_the_name() {
        let found = items("\n// c\npub fn a() {}\n\npub struct B;\n");
        assert_eq!(found[0].line, 3);
        assert_eq!(found[1].line, 5);
    }

    #[test]
    fn a_file_of_comments_has_no_items() {
        assert!(items("// pub fn a() {}\n/* pub struct B; */\n").is_empty());
        assert!(items("").is_empty());
    }
}
