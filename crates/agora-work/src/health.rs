//! The rules of `agora health`: what a careful reviewer looks at first. Each reads the files
//! `agora-source` hands over and names places, worst first. The review of 2026-12-23 found each
//! of them by hand in four repositories; the reasons are in `docs/practice.md`.

use agora_source::health::{Shape, Tree, shape};
use std::collections::{BTreeMap, BTreeSet};

mod order;
mod pages;
use order::module_loops;
use pages::{broken_links, no_done_when};

/// A function with more lines hides its faults.
const LONG: u32 = 100;
/// A test with more lines tells several stories.
const LONG_TEST: u32 = 80;

/// One rule: its stable name and what it says of the places it lists.
pub struct Rule {
    /// The stable name.
    pub id: &'static str,
    /// What is true of each place.
    pub says: &'static str,
}

/// Every rule, the one that has hidden the worst faults first.
pub const RULES: [Rule; 8] = [
    Rule {
        id: "debug-only",
        says: "a check only debug builds make: release builds go on without it",
    },
    Rule {
        id: "long-functions",
        says: "functions over 100 lines: a fault hides in a long one",
    },
    Rule {
        id: "unused",
        says: "public, and named nowhere else in code that ships",
    },
    Rule {
        id: "module-loops",
        says: "modules of one crate that use each other in a circle: none can be read alone",
    },
    Rule {
        id: "long-tests",
        says: "tests over 80 lines: a red one does not say what broke",
    },
    Rule {
        id: "ignored-tests",
        says: "tests a usual run leaves out, with no reason given",
    },
    Rule {
        id: "broken-links",
        says: "links in tracked pages to no tracked file or heading",
    },
    Rule {
        id: "no-done-when",
        says: "plan steps that do not say when they are done",
    },
];

/// One place to look at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// The path from the repository's root.
    pub path: String,
    /// The line, counted from 1.
    pub line: u32,
    /// What is there: a name, with a size where it has one.
    pub what: String,
}

/// What one rule found.
pub struct Line {
    /// The rule's id.
    pub rule: &'static str,
    /// The places, worst first.
    pub places: Vec<Place>,
}

/// Where a repository's tests stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tests {
    /// Beside the code, in its file.
    pub beside: usize,
    /// In a file of their own inside `src`.
    pub own_file: usize,
    /// In a crate's `tests` folder.
    pub folder: usize,
}

/// The code that ships, in lines. Test code is left out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Size {
    /// All of it, blank lines and comments among them.
    pub lines: usize,
    /// Those in functions over the limit of `long-functions`.
    pub in_long: usize,
}

/// One repository's page.
pub struct Health {
    /// One entry per rule, in [`RULES`] order.
    pub lines: Vec<Line>,
    /// Its tests, by place.
    pub tests: Tests,
    /// Its code, and how much of it is in long functions.
    pub size: Size,
}

/// Whether a Rust file is test code by its path, and whether it is in a `tests` folder.
fn test_path(path: &str) -> (bool, bool) {
    let parts: Vec<&str> = path.split('/').collect();
    let (file, folders) = parts.split_last().expect("a split has one part at least");
    let src = folders.contains(&"src");
    let folder = !src && folders.contains(&"tests");
    let stem = file.strip_suffix(".rs").unwrap_or(file);
    let own = folders
        .iter()
        .any(|f| matches!(*f, "tests" | "benches" | "examples"))
        || matches!(stem, "tests" | "test")
        || stem.ends_with("_tests");
    (own, folder)
}

/// Judges one repository's files.
pub fn assess(tree: &Tree) -> Health {
    let shapes: Vec<(&str, Shape<'_>)> = tree
        .rust
        .iter()
        .map(|page| (&*page.path, shape(&page.text, test_path(&page.path).0)))
        .collect();
    let (mut tests, mut size) = (Tests::default(), Size::default());
    let mut long: Vec<(u32, Place)> = Vec::new();
    let mut long_tests: Vec<(u32, Place)> = Vec::new();
    let (mut ignored, mut debug_only) = (Vec::new(), Vec::new());
    for (path, shape) in &shapes {
        let place = |line, what: String| Place {
            path: (*path).to_string(),
            line,
            what,
        };
        size.lines += shape.lines as usize;
        // One past the last long function: a function inside it is counted with it.
        let mut counted = 0;
        for f in &shape.functions {
            if f.test {
                let (own, folder) = test_path(path);
                *match (folder, own) {
                    (true, _) => &mut tests.folder,
                    (_, true) => &mut tests.own_file,
                    _ => &mut tests.beside,
                } += 1;
            }
            let sized = || {
                (
                    f.lines,
                    place(f.line, format!("{}, {} lines", f.name, f.lines)),
                )
            };
            if f.test && f.lines > LONG_TEST {
                long_tests.push(sized());
            } else if !f.in_test && !f.test && f.lines > LONG {
                long.push(sized());
                if f.line >= counted {
                    size.in_long += f.lines as usize;
                    counted = f.line + f.lines;
                }
            }
            if f.ignored {
                ignored.push(place(f.line, f.name.clone()));
            }
        }
        let here = shape.debug_only.iter();
        debug_only.extend(here.map(|&line| place(line, "debug_assertions".to_string())));
    }
    let longest_first = |mut all: Vec<(u32, Place)>| {
        all.sort_by_key(|(lines, _)| std::cmp::Reverse(*lines));
        all.into_iter().map(|(_, place)| place).collect()
    };
    let found = [
        debug_only,
        longest_first(long),
        unused(tree, &shapes),
        module_loops(&shapes),
        longest_first(long_tests),
        ignored,
        broken_links(tree),
        no_done_when(tree),
    ];
    let lines = RULES.iter().zip(found);
    Health {
        lines: lines
            .map(|(rule, places)| Line {
                rule: rule.id,
                places,
            })
            .collect(),
        tests,
        size,
    }
}

/// Public items whose name stands once in all code that ships: where it is declared. Names are
/// compared, not types, so an item that shares its name with a used one is missed.
fn unused(tree: &Tree, shapes: &[(&str, Shape<'_>)]) -> Vec<Place> {
    let mut written: BTreeMap<&str, usize> = BTreeMap::new();
    for name in shapes.iter().flat_map(|(_, shape)| &shape.names) {
        *written.entry(name).or_default() += 1;
    }
    let called: BTreeSet<&str> = tree
        .callers
        .iter()
        .flat_map(|page| page.text.split(|c: char| !c.is_alphanumeric() && c != '_'))
        .collect();
    let mut out = Vec::new();
    for (path, shape) in shapes {
        for (name, line) in &shape.public {
            if written.get(&**name) == Some(&1) && !called.contains(&**name) {
                out.push(Place {
                    path: (*path).to_string(),
                    line: *line,
                    what: name.clone(),
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_source::health::Page;

    fn page(path: &str, text: &str) -> Page {
        Page {
            path: path.into(),
            text: text.into(),
        }
    }

    fn found(health: &Health, rule: &str) -> Vec<(String, u32, String)> {
        let line = health.lines.iter().find(|l| l.rule == rule).expect(rule);
        let places = line.places.iter();
        places
            .map(|p| (p.path.clone(), p.line, p.what.clone()))
            .collect()
    }

    fn at(path: &str, line: u32, what: &str) -> (String, u32, String) {
        (path.into(), line, what.into())
    }

    #[test]
    fn each_rule_on_source_names_its_places_longest_first() {
        let body = |n: usize| "    step();\n".repeat(n);
        let code = format!(
            "pub fn longer() {{\n{}}}\nfn long() {{\n{}}}\nfn short() {{\n{}}}\nfn go() {{ longer(); \
             if cfg!(debug_assertions) {{}} }}\npub fn from_the_page() {{}}\npub fn lonely() {{}}\n",
            body(110),
            body(99),
            body(98),
        );
        let tests = format!(
            "fn helper() {{\n{0}}}\n#[test]\nfn whole_story() {{\n    lonely();\n{0}}}\n#[test]\n\
             #[ignore]\nfn sleeps() {{}}\n#[test]\n#[ignore = \"needs a phone\"]\nfn rings() {{}}\n",
            body(120)
        );
        let tree = Tree {
            rust: vec![
                page("crates/a/src/lib.rs", &code),
                page("crates/a/tests/a/main.rs", &tests),
            ],
            callers: vec![page("web/page.js", "wasm.from_the_page()")],
            ..Tree::default()
        };
        let health = assess(&tree);
        let lib = "crates/a/src/lib.rs";
        assert_eq!(
            found(&health, "long-functions"),
            [
                at(lib, 1, "longer, 112 lines"),
                at(lib, 113, "long, 101 lines")
            ]
        );
        let main = "crates/a/tests/a/main.rs";
        assert_eq!(
            found(&health, "long-tests"),
            [at(main, 124, "whole_story, 123 lines")]
        );
        assert_eq!(found(&health, "ignored-tests"), [at(main, 249, "sleeps")]);
        assert_eq!(found(&health, "debug-only").len(), 1);
        assert_eq!(found(&health, "unused").len(), 1, "a test's use is no use");
        assert_eq!(found(&health, "unused")[0].2, "lonely");
        let folder = Tests {
            folder: 3,
            ..Tests::default()
        };
        assert_eq!(health.tests, folder);
    }

    #[test]
    fn the_code_that_ships_is_counted_and_a_line_in_two_long_functions_once() {
        let inner = format!(
            "    fn inner() {{\n{}    }}\n",
            "        step();\n".repeat(118)
        );
        let code = format!(
            "fn outer() {{\n{inner}}}\nfn short() {{}}\n#[cfg(test)]\nmod tests {{\n{inner}}}\n"
        );
        let tree = Tree {
            rust: vec![page("src/lib.rs", &code), page("tests/a.rs", &code)],
            ..Tree::default()
        };
        let size = Size {
            lines: 123,
            in_long: 122,
        };
        assert_eq!(assess(&tree).size, size);
    }

    #[test]
    fn tests_are_counted_by_where_they_stand() {
        let one = "#[test]\nfn t() {}\n";
        let tree = Tree {
            rust: [
                "src/a.rs",
                "src/a/tests.rs",
                "src/cube_tests.rs",
                "tests/a.rs",
            ]
            .map(|path| page(path, one))
            .into(),
            ..Tree::default()
        };
        let want = Tests {
            beside: 1,
            own_file: 2,
            folder: 1,
        };
        assert_eq!(assess(&tree).tests, want);
    }
}
