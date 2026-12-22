//! The `empty-tests` rule: library and program targets that hold no test. A full test builds,
//! links and starts an empty program for each, unless its manifest says `test = false`. Doc
//! tests run either way.

use super::{Answer, State, list, plain, text};
use std::path::{Path, PathBuf};

/// A crate's library or one of its programs, as Cargo finds it.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Target {
    /// `lib`, or `bin` and the program's name.
    pub name: String,
    pub root: PathBuf,
    /// The manifest says `test = false`.
    pub off: bool,
}

/// What a manifest says of one target.
#[derive(Default)]
struct Said {
    lib: bool,
    name: Option<String>,
    path: Option<String>,
    off: bool,
}

/// The targets of the crate in `dir`: the named ones, then the files Cargo finds by itself.
pub(super) fn targets(package: &str, dir: &Path, manifest: &str) -> Vec<Target> {
    let mut said: Vec<Said> = Vec::new();
    let mut here = false;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            here = matches!(line, "[lib]" | "[[bin]]");
            if here {
                said.push(Said {
                    lib: line == "[lib]",
                    ..Said::default()
                });
            }
            continue;
        }
        let (Some((key, value)), true, Some(last)) = (line.split_once('='), here, said.last_mut())
        else {
            continue;
        };
        let value = value.split('#').next().unwrap_or("").trim();
        let word = value.trim_matches('"').to_string();
        match key.trim() {
            "name" => last.name = Some(word),
            "path" => last.path = Some(word),
            "test" => last.off = value == "false",
            _ => {}
        }
    }
    let src = dir.join("src");
    let mut out: Vec<Target> = Vec::new();
    let mut add = |name: String, root: PathBuf, off: bool| {
        if plain(&root) && out.iter().all(|t| t.root != root) {
            out.push(Target { name, root, off });
        }
    };
    for s in said {
        let bin = s.name.as_deref().unwrap_or(package);
        let root = match (&s.path, s.lib) {
            (Some(path), _) => dir.join(path),
            (None, true) => src.join("lib.rs"),
            (None, false) if bin == package => src.join("main.rs"),
            (None, false) => src.join("bin").join(format!("{bin}.rs")),
        };
        let name = if s.lib {
            "lib".into()
        } else {
            format!("bin {bin}")
        };
        add(name, root, s.off);
    }
    add("lib".into(), src.join("lib.rs"), false);
    add(format!("bin {package}"), src.join("main.rs"), false);
    for entry in list(&src.join("bin")) {
        let path = src.join("bin").join(&entry);
        match entry.strip_suffix(".rs") {
            Some(name) => add(format!("bin {name}"), path, false),
            None => add(format!("bin {entry}"), path.join("main.rs"), false),
        }
    }
    out
}

/// Whether the target may hold a test. It follows each `mod name;` from the root file; a module
/// it cannot find counts as one that may, so the rule never names a target it did not read.
pub(super) fn may_test(root: &Path) -> bool {
    let mut left = vec![(root.to_path_buf(), true)];
    let mut read = 0;
    while let Some((file, top)) = left.pop() {
        read += 1;
        let Some(body) = text(&file).filter(|_| read <= MOST_MODULES) else {
            return true;
        };
        // An attribute that says "test" in any way, or code this rule cannot see.
        let attribute = |l: &str| {
            let inside = l.split_once("#[").or_else(|| l.split_once("#!["));
            inside.is_some_and(|(_, a)| a.contains("test") || a.starts_with("path"))
        };
        let hidden = ["proptest!", "quickcheck!", "include!("];
        if body.lines().any(attribute) || hidden.iter().any(|m| body.contains(m)) {
            return true;
        }
        // A root file or a `mod.rs` keeps its modules beside it; any other file, in a folder
        // of its own name.
        let folder = file.parent().unwrap_or(Path::new("")).to_path_buf();
        let folder = match file.file_stem().and_then(|s| s.to_str()) {
            Some(stem) if !top && stem != "mod" => folder.join(stem),
            _ => folder,
        };
        for name in body.lines().filter_map(module) {
            let (flat, deep) = (
                folder.join(format!("{name}.rs")),
                folder.join(name).join("mod.rs"),
            );
            left.push((if plain(&flat) { flat } else { deep }, false));
        }
    }
    false
}

/// More files than any target here has; past it the target counts as tested.
const MOST_MODULES: usize = 2000;

/// The name in a `mod name;` line, whatever its visibility.
fn module(line: &str) -> Option<&str> {
    let (before, name) = line.trim().strip_suffix(';')?.split_once("mod ")?;
    let public = before.is_empty() || (before.starts_with("pub") && before.ends_with(' '));
    let word = name.chars().all(|c| c.is_alphanumeric() || c == '_');
    (public && word && !name.is_empty()).then_some(name)
}

/// The answer for the targets read, each with whether it needs the line, and their count.
pub(super) fn empty_tests(targets: &[(String, bool)]) -> (Answer, usize) {
    if targets.is_empty() {
        return ((State::Unknown, "no crates on the map".into()), 0);
    }
    let empty: Vec<&str> = targets
        .iter()
        .filter(|(_, empty)| *empty)
        .map(|(name, _)| name.as_str())
        .collect();
    let answer = if empty.is_empty() {
        let note = format!("{} targets; none starts an empty test", targets.len());
        (State::Ok, note)
    } else {
        let named = empty[..empty.len().min(3)].join(", ");
        let more = match empty.len() {
            0..=3 => String::new(),
            n => format!(" and {} more", n - 3),
        };
        let note = format!("{named}{more}: no test inside, so say test = false");
        (State::Fix, note)
    };
    (answer, empty.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A crate folder in the system's temporary folder, gone when dropped.
    struct Crate(PathBuf);

    impl Crate {
        fn new(name: &str, files: &[(&str, &str)]) -> Crate {
            let dir = std::env::temp_dir().join(format!("agora-{name}-{}", std::process::id()));
            for (path, body) in files {
                let path = dir.join(path);
                std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
                std::fs::write(path, body).expect("file");
            }
            Crate(dir)
        }
        fn empty(&self, manifest: &str) -> Vec<String> {
            targets("app", &self.0, manifest)
                .into_iter()
                .filter(|t| !t.off && !may_test(&t.root))
                .map(|t| t.name)
                .collect()
        }
    }

    impl Drop for Crate {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_test_anywhere_in_a_targets_modules_counts_for_that_target_only() {
        let c = Crate::new(
            "empty-modules",
            &[
                ("src/lib.rs", "pub mod a;\npub(crate) mod b;\n"),
                ("src/a.rs", "mod deep;\n"),
                ("src/a/deep.rs", "#[test]\nfn works() {}\n"),
                ("src/b/mod.rs", "pub fn b() {}\n"),
                ("src/main.rs", "mod cli;\nfn main() {}\n"),
                ("src/cli.rs", "pub fn go() {}\n"),
                ("src/bin/extra.rs", "fn main() {}\n"),
                (
                    "src/bin/tool/main.rs",
                    "#[cfg(test)]\nmod tests {}\nfn main() {}\n",
                ),
            ],
        );
        assert_eq!(c.empty(""), ["bin app", "bin extra"]);
        // The manifest turns a target off by name, or by the file Cargo gives that name.
        let off = "[[bin]]\nname = \"app\"\ntest = false\n[[bin]]\nname = \"extra\"\ntest = false # empty\n";
        assert!(c.empty(off).is_empty());
        // Another target's line does not count, nor does a line in another table.
        let other = "[lib]\ntest = false\n[features]\ntest = false\n";
        assert_eq!(c.empty(other), ["bin app", "bin extra"]);
    }

    #[test]
    fn a_word_that_only_ends_in_test_is_not_a_test() {
        let body = "fn f(e: &[u8], latest: usize) -> &[u8] {\n    hit_test(&e[..latest])\n}\n";
        let c = Crate::new("empty-words", &[("src/lib.rs", body)]);
        assert_eq!(c.empty(""), ["lib"]);
    }

    #[test]
    fn a_target_it_cannot_read_whole_is_never_named() {
        for body in [
            "mod gone;\n",
            "include!(\"made.rs\");\n",
            "#[path = \"x.rs\"]\nmod x;\n",
            "#[tokio::test]\nasync fn t() {}\n",
        ] {
            let c = Crate::new("empty-unread", &[("src/lib.rs", body)]);
            assert!(c.empty("").is_empty(), "{body}");
        }
    }

    #[test]
    fn the_answer_names_three_and_counts_the_rest() {
        assert_eq!(empty_tests(&[]).0.0, State::Unknown);
        let t = |n: usize| -> Vec<(String, bool)> {
            (0..5).map(|i| (format!("c{i} lib"), i < n)).collect()
        };
        assert_eq!(
            empty_tests(&t(0)),
            (
                (State::Ok, "5 targets; none starts an empty test".into()),
                0
            )
        );
        let ((state, note), count) = empty_tests(&t(4));
        assert_eq!((state, count), (State::Fix, 4));
        assert_eq!(
            note,
            "c0 lib, c1 lib, c2 lib and 1 more: no test inside, so say test = false"
        );
    }
}
