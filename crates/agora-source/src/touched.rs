//! Which existing tests, test helpers and goldens a change touched: the printed list a report
//! names, since a test changes only when the task says so. It compares a base commit with the
//! working tree through read-only git calls, and never writes.
//!
//! Test code is a function marked `#[test]` (or `#[…::test]`), any function in a
//! `#[cfg(test)]` module, and any function in a file under a `tests` folder, in a file named
//! `tests.rs` or in a file that opens with `#![cfg(test)]`. A golden is a file under a folder
//! named `golden`. New tests and goldens are not listed: only those the base already had.

use crate::SourceError;
use crate::start::{ask, ask_of_files, failed};
use agora_lex::{Kind, Token, tokens};
use std::path::Path;

/// A function in test code, with the lines it spans, attributes included.
#[derive(Debug, PartialEq, Eq)]
pub struct TestFn {
    /// Its modules inside the file and its name, as `tests::reads`.
    pub name: String,
    /// Marked as a test; otherwise a helper in test code.
    pub test: bool,
    /// First and last line.
    pub lines: (u32, u32),
}

/// What a touched thing is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum What {
    /// A function marked as a test.
    Test,
    /// Another function in test code.
    Helper,
    /// A file under a `golden` folder.
    Golden,
}

/// One existing test, helper or golden that a change edited or removed.
#[derive(Debug, PartialEq, Eq)]
pub struct Touch {
    /// What it is.
    pub what: What,
    /// The file, as the base has it.
    pub path: String,
    /// The function's name; empty for a golden.
    pub name: String,
    /// Gone, not edited.
    pub removed: bool,
}

/// One changed file, from `git diff --name-status`.
#[derive(Debug, PartialEq, Eq)]
enum Change {
    Edited { old: String, new: String },
    Removed(String),
    Added,
}

/// The tests, helpers and goldens in `dir` that the working tree changed since `base`.
pub fn touched(dir: &Path, base: &str) -> Result<Vec<Touch>, SourceError> {
    let git = |args: &[&str]| ask(dir, args);
    // Never an option: git would read `--output=FILE` as one, and write.
    if base.starts_with('-') {
        return Err(SourceError::Failed(format!("{base} is not a commit")));
    }
    let known = git(&[
        "rev-parse",
        "--verify",
        "--quiet",
        &format!("{base}^{{commit}}"),
    ])?;
    if !known.ok {
        return Err(SourceError::Failed(format!("{base} is not a commit here")));
    }
    let base = known.stdout.trim();
    let diff = ask_of_files(
        dir,
        "diff",
        &["--name-status", "-z", "--find-renames", base, "--"],
    )?;
    if !diff.ok {
        return Err(failed("git diff", &diff));
    }
    let mut out = Vec::new();
    for change in changes(&diff.stdout) {
        let (old, new) = match &change {
            Change::Edited { old, new } => (old.as_str(), Some(new.as_str())),
            Change::Removed(old) => (old.as_str(), None),
            Change::Added => continue,
        };
        if golden(old) {
            out.push(Touch {
                what: What::Golden,
                path: old.into(),
                name: String::new(),
                removed: new.is_none(),
            });
            continue;
        }
        if !old.ends_with(".rs") {
            continue;
        }
        let shown = git(&["show", &format!("{base}:{old}")])?;
        if !shown.ok {
            return Err(failed("git show", &shown));
        }
        let text = match new {
            Some(new) => Some(read(&dir.join(new))?),
            None => None,
        };
        out.extend(compare(
            old,
            &shown.stdout,
            new.unwrap_or(old),
            text.as_deref(),
        ));
    }
    Ok(out)
}

fn read(path: &Path) -> Result<String, SourceError> {
    let bytes = std::fs::read(path).map_err(|e| SourceError::Read {
        path: path.to_path_buf(),
        message: e.to_string(),
    })?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// A file under a folder named `golden`.
fn golden(path: &str) -> bool {
    path.split('/').rev().skip(1).any(|part| part == "golden")
}

/// A file that is test code by its path.
fn test_file(path: &str) -> bool {
    let mut parts = path.split('/').rev();
    parts.next() == Some("tests.rs") || parts.any(|part| part == "tests")
}

/// Reads `git diff --name-status -z`.
fn changes(text: &str) -> Vec<Change> {
    let mut fields = text.split('\0').filter(|f| !f.is_empty());
    let mut out = Vec::new();
    while let (Some(status), Some(path)) = (fields.next(), fields.next()) {
        out.push(match status.chars().next() {
            Some('R') => {
                let Some(new) = fields.next() else { break };
                Change::Edited {
                    old: path.into(),
                    new: new.into(),
                }
            }
            Some('C') => {
                fields.next();
                Change::Added
            }
            Some('A') => Change::Added,
            Some('D') => Change::Removed(path.into()),
            _ => Change::Edited {
                old: path.into(),
                new: path.into(),
            },
        });
    }
    out
}

/// The tests and helpers of one file that differ between `old` and `new` (`None`: removed).
fn compare(old_path: &str, old: &str, new_path: &str, new: Option<&str>) -> Vec<Touch> {
    let after = new.map_or_else(Vec::new, |t| test_fns(t, test_file(new_path)));
    let old_lines: Vec<&str> = old.lines().collect();
    let new_lines: Vec<&str> = new.map_or_else(Vec::new, |t| t.lines().collect());
    let mut used = vec![false; after.len()];
    let mut out = Vec::new();
    for f in test_fns(old, test_file(old_path)) {
        // Same names pair in order: a name can repeat under different `cfg`s.
        let pair = (0..after.len()).find(|&k| !used[k] && after[k].name == f.name);
        let edited = pair.is_none_or(|k| {
            used[k] = true;
            span(&old_lines, f.lines) != span(&new_lines, after[k].lines)
        });
        if edited {
            out.push(Touch {
                what: if f.test { What::Test } else { What::Helper },
                path: old_path.into(),
                name: f.name,
                removed: pair.is_none(),
            });
        }
    }
    out
}

fn span<'a>(lines: &'a [&'a str], (first, last): (u32, u32)) -> &'a [&'a str] {
    let first = (first as usize).saturating_sub(1);
    lines.get(first..last as usize).unwrap_or(&[])
}

/// The functions in test code in one file. `whole` says the file is test code by its path.
pub fn test_fns(text: &str, whole: bool) -> Vec<TestFn> {
    /// An open brace: the module it names, whether it holds test code, whether it is a
    /// function body or inside one, and the test function it closes.
    struct Block {
        module: Option<String>,
        test: bool,
        body: bool,
        record: Option<usize>,
    }
    let toks = tokens(text);
    let mut out: Vec<TestFn> = Vec::new();
    let mut blocks: Vec<Block> = Vec::new();
    let mut file_test = whole;
    // What the item being read has so far: its first line, a test mark, a `cfg(test)`.
    let (mut start, mut marked, mut cfg_test) = (None, false, false);
    // What the next `{` opens, once a `fn` or a `mod` is named.
    let mut next: Option<(Block, Option<TestFn>)> = None;
    let mut depth = 0usize;
    let mut i = 0;
    while let Some(t) = toks.get(i) {
        i += 1;
        let test_here = file_test || blocks.last().is_some_and(|b| b.test);
        let in_body = blocks.last().is_some_and(|b| b.body);
        let name = toks
            .get(i)
            .filter(|n| n.kind == Kind::Ident)
            .map(|n| bare(n.text));
        match (t.kind, t.text) {
            (Kind::Punct, "#") => {
                let inner = punct(toks.get(i), "!");
                let open = i + usize::from(inner);
                if !punct(toks.get(open), "[") {
                    continue;
                }
                let close = closing(&toks, open);
                let (test, cfg) = attribute(&toks[open + 1..close]);
                if inner {
                    file_test |= cfg && blocks.is_empty();
                } else {
                    start.get_or_insert(t.line);
                    marked |= test;
                    cfg_test |= cfg;
                }
                i = close + 1;
            }
            (Kind::Punct, "(" | "[") => depth += 1,
            (Kind::Punct, ")" | "]") => depth = depth.saturating_sub(1),
            (Kind::Punct, "{") => {
                let block = match next.take() {
                    Some((mut block, record)) => {
                        block.record = record.map(|f| {
                            out.push(f);
                            out.len() - 1
                        });
                        block
                    }
                    None => Block {
                        module: None,
                        test: test_here,
                        body: in_body,
                        record: None,
                    },
                };
                blocks.push(block);
                (start, marked, cfg_test) = (None, false, false);
            }
            (Kind::Punct, "}") => {
                if let Some(Block {
                    record: Some(k), ..
                }) = blocks.pop()
                {
                    out[k].lines.1 = t.line;
                }
                (start, marked, cfg_test, next) = (None, false, false, None);
            }
            (Kind::Punct, ";") if depth == 0 => {
                (start, marked, cfg_test, next) = (None, false, false, None);
            }
            (Kind::Keyword, "mod") if name.is_some() && punct(toks.get(i + 1), "{") => {
                let block = Block {
                    module: name.map(str::to_string),
                    test: test_here || cfg_test,
                    body: false,
                    record: None,
                };
                next = Some((block, None));
            }
            (Kind::Keyword, "fn") if name.is_some() => {
                let line = *start.get_or_insert(t.line);
                let record = (!in_body && (marked || test_here)).then(|| {
                    let mut path: Vec<&str> =
                        blocks.iter().filter_map(|b| b.module.as_deref()).collect();
                    path.extend(name);
                    TestFn {
                        name: path.join("::"),
                        test: marked,
                        lines: (line, line),
                    }
                });
                let block = Block {
                    module: None,
                    test: test_here,
                    body: true,
                    record: None,
                };
                next = Some((block, record));
            }
            _ => {
                start.get_or_insert(t.line);
            }
        }
    }
    out
}

pub(crate) fn bare(name: &str) -> &str {
    name.strip_prefix("r#").unwrap_or(name)
}

pub(crate) fn punct(t: Option<&Token<'_>>, text: &str) -> bool {
    t.is_some_and(|t| t.kind == Kind::Punct && t.text == text)
}

/// The index of the `]` that closes the `[` at `open`, or the end.
pub(crate) fn closing(toks: &[Token<'_>], open: usize) -> usize {
    let mut depth = 0usize;
    for (k, t) in toks.iter().enumerate().skip(open) {
        if punct(Some(t), "[") {
            depth += 1;
        } else if punct(Some(t), "]") {
            depth -= 1;
            if depth == 0 {
                return k;
            }
        }
    }
    toks.len()
}

/// Whether an attribute's tokens mark a test (its path ends in `test`), and whether they
/// are `cfg(test)` or a `cfg` that needs `test` without `not`.
pub(crate) fn attribute(body: &[Token<'_>]) -> (bool, bool) {
    let path: Vec<&str> = body
        .iter()
        .take_while(|t| t.kind == Kind::Ident || punct(Some(t), ":"))
        .filter(|t| t.kind == Kind::Ident)
        .map(|t| t.text)
        .collect();
    let has = |word: &str| body.iter().any(|t| t.kind == Kind::Ident && t.text == word);
    let cfg = path == ["cfg"] && has("test") && !has("not");
    (path.last() == Some(&"test"), cfg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::process::Command;

    const SRC: &str = "\
fn main() {}

#[test]
fn plain() {
    assert!(true);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn helper() -> u8 { 1 }

    #[tokio::test(flavor = \"current_thread\")]
    async fn waits() {
        let f = || { 2 };
        fn inner() {}
    }

    mod deep {
        #[test]
        #[ignore]
        fn slow() -> [u8; 2] {
            [0; 2]
        }
    }
}

trait T { fn decl(&self); }
";

    fn f(name: &str, test: bool, lines: (u32, u32)) -> TestFn {
        TestFn {
            name: name.into(),
            test,
            lines,
        }
    }

    #[test]
    fn test_code_is_marked_tests_and_what_test_modules_hold() {
        assert_eq!(
            test_fns(SRC, false),
            vec![
                f("plain", true, (3, 6)),
                f("tests::helper", false, (12, 12)),
                f("tests::waits", true, (14, 18)),
                f("tests::deep::slow", true, (21, 25)),
            ]
        );
        let whole = "fn a() {}\n#[test]\nfn b() {}\n";
        assert_eq!(
            test_fns(whole, true),
            vec![f("a", false, (1, 1)), f("b", true, (2, 3))]
        );
        let inner = format!("#![cfg(test)]\n{whole}");
        assert_eq!(test_fns(&inner, false).len(), 2);
        assert_eq!(test_fns(whole, false), vec![f("b", true, (2, 3))]);
    }

    fn touch(what: What, name: &str, removed: bool) -> Touch {
        Touch {
            what,
            path: "src/lib.rs".into(),
            name: name.into(),
            removed,
        }
    }

    #[test]
    fn an_edit_outside_test_code_touches_nothing_and_an_ignore_touches_its_test() {
        let p = "src/lib.rs";
        let main = SRC.replace("fn main() {}", "fn main() { run(); }");
        assert_eq!(compare(p, SRC, p, Some(&main)), vec![]);
        let edited = SRC
            .replace("assert!(true);", "assert!(false);")
            .replace("    mod deep {\n        #[test]\n        #[ignore]\n        fn slow() -> [u8; 2] {\n            [0; 2]\n        }\n    }\n", "");
        assert_eq!(
            compare(p, SRC, p, Some(&edited)),
            vec![
                touch(What::Test, "plain", false),
                touch(What::Test, "tests::deep::slow", true)
            ]
        );
        let ignored = SRC.replace("#[test]\nfn plain", "#[ignore]\n#[test]\nfn plain");
        assert_eq!(
            compare(p, SRC, p, Some(&ignored)),
            vec![touch(What::Test, "plain", false)]
        );
        let all = compare(p, SRC, p, None);
        assert_eq!(all.len(), 4);
        assert!(all.iter().all(|t| t.removed));
        assert_eq!(all[1].what, What::Helper);
    }

    #[test]
    fn name_status_lists_edits_renames_and_removals() {
        let text = "M\0a.rs\0R087\0old.rs\0new.rs\0D\0gone.rs\0A\0added.rs\0";
        assert_eq!(
            changes(text),
            vec![
                Change::Edited {
                    old: "a.rs".into(),
                    new: "a.rs".into()
                },
                Change::Edited {
                    old: "old.rs".into(),
                    new: "new.rs".into()
                },
                Change::Removed("gone.rs".into()),
                Change::Added,
            ]
        );
    }

    fn sh(dir: &Path, args: &[&str]) {
        let ok = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(dir)
            .status()
            .expect("git runs")
            .success();
        assert!(ok, "git {args:?} failed");
    }

    /// The contract of E34: a change that edits one test and one golden, beside code, a
    /// document, a new test and a new golden, lists those two and nothing else.
    #[test]
    fn one_edited_test_and_one_edited_golden_are_all_it_lists() {
        let dir = std::env::temp_dir().join(format!("agora-touched-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("src")).expect("temp dir");
        fs::create_dir_all(dir.join("tests/golden")).expect("temp dir");
        sh(&dir, &["init", "-q", "-b", "main"]);
        fs::write(dir.join("src/lib.rs"), SRC).expect("write");
        fs::write(dir.join("tests/golden/a.txt"), "a\n").expect("write");
        fs::write(dir.join("tests/golden/b.txt"), "b\n").expect("write");
        fs::write(dir.join("README.md"), "r\n").expect("write");
        sh(&dir, &["add", "."]);
        sh(&dir, &["commit", "-q", "-m", "base"]);
        let changed = SRC.replace("fn main() {}", "fn main() { run(); }").replace(
            "fn helper() -> u8 { 1 }",
            "fn helper() -> u8 { 1 }\n    #[test]\n    fn new_one() {}",
        );
        let changed = changed.replace("let f = || { 2 };", "let f = || { 3 };");
        fs::write(dir.join("src/lib.rs"), changed).expect("write");
        fs::write(dir.join("tests/golden/a.txt"), "A\n").expect("write");
        fs::write(dir.join("tests/golden/c.txt"), "c\n").expect("write");
        fs::write(dir.join("README.md"), "R\n").expect("write");
        let found = touched(&dir, "HEAD").expect("reads");
        let bad = touched(&dir, "no-such-base");
        fs::remove_dir_all(&dir).expect("cleanup");
        assert_eq!(
            found,
            vec![
                touch(What::Test, "tests::waits", false),
                Touch {
                    what: What::Golden,
                    path: "tests/golden/a.txt".into(),
                    name: String::new(),
                    removed: false
                },
            ]
        );
        assert!(matches!(bad, Err(SourceError::Failed(_))), "{bad:?}");
        // A base that git would read as an option is refused before git runs.
        let dash = touched(Path::new("/nonexistent"), "--output=x");
        assert!(matches!(dash, Err(SourceError::Failed(_))), "{dash:?}");
    }
}
