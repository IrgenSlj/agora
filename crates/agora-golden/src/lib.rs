//! Golden files for tests. A test renders its output and calls [`check`]; the file under
//! `tests/golden/` holds what the output should be. `AGORA_BLESS=1` rewrites the files and
//! prints a line diff of each change; it is refused when `CI` is set, so CI only compares.
//! A dev-dependency only: it never links into the tool.

#![cfg_attr(not(test), warn(clippy::unwrap_used))]

use std::io::Write;
use std::path::Path;

/// What a run does with a golden file.
#[derive(Debug, PartialEq, Eq)]
enum Mode {
    Compare,
    Bless,
    Refuse,
}

/// Reads the mode from the values of `AGORA_BLESS` and `CI`.
fn mode(bless: Option<&str>, ci: Option<&str>) -> Mode {
    match (bless, ci) {
        (Some("1"), Some(ci)) if !ci.is_empty() => Mode::Refuse,
        (Some("1"), _) => Mode::Bless,
        _ => Mode::Compare,
    }
}

/// Checks `actual` against `DIR/tests/golden/NAME`, where `dir` is the calling crate's
/// `CARGO_MANIFEST_DIR`. Panics with a line diff when they differ, as a failed test should.
pub fn check(dir: &str, name: &str, actual: &str) {
    let bless = std::env::var("AGORA_BLESS").ok();
    let ci = std::env::var("CI").ok();
    let path = Path::new(dir).join("tests/golden").join(name);
    run(&path, name, actual, mode(bless.as_deref(), ci.as_deref()));
}

fn run(path: &Path, name: &str, actual: &str, mode: Mode) {
    match mode {
        Mode::Refuse => {
            panic!(
                "{name}: AGORA_BLESS=1 is refused when CI is set; bless locally, commit the diff"
            )
        }
        Mode::Compare => {
            let Ok(want) = std::fs::read_to_string(path) else {
                panic!("{name}: no golden file; run with AGORA_BLESS=1 to write it");
            };
            if want != actual {
                panic!(
                    "{name} differs; run with AGORA_BLESS=1 to update\n{}",
                    diff(&want, actual)
                );
            }
        }
        Mode::Bless => {
            let old = std::fs::read_to_string(path).unwrap_or_default();
            if old == actual {
                return;
            }
            if let Err(e) = std::fs::write(path, actual) {
                panic!("{name}: cannot write the golden file: {e}");
            }
            // Straight to the stream: the test harness captures print! and eprint!, not this.
            let note = format!("blessed {name}\n{}", diff(&old, actual));
            let _ = std::io::stderr().write_all(note.as_bytes());
        }
    }
}

/// Most changed lines one diff shows; the rest are counted.
const SHOWN: usize = 80;
/// Past this many cells (old lines times new lines) the changed middle is not matched up: it
/// shows as all removed, then all added.
const CELLS: usize = 4_000_000;

#[derive(Clone, Copy, PartialEq)]
enum Op {
    Keep,
    Remove,
    Add,
}

/// A line diff of `old` against `new`, as hunks without context lines; empty when equal.
/// A hunk header gives the first line and the count on each side, as `git diff` does.
pub fn diff(old: &str, new: &str) -> String {
    let a: Vec<&str> = old.split_inclusive('\n').collect();
    let b: Vec<&str> = new.split_inclusive('\n').collect();
    let ops = ops(&a, &b);
    let (mut out, mut shown, mut hidden) = (String::new(), 0, 0);
    let (mut i, mut j, mut k) = (0, 0, 0);
    while k < ops.len() {
        if ops[k] == Op::Keep {
            (i, j, k) = (i + 1, j + 1, k + 1);
            continue;
        }
        let start = k;
        while k < ops.len() && ops[k] != Op::Keep {
            k += 1;
        }
        let removed = ops[start..k].iter().filter(|o| **o == Op::Remove).count();
        let added = k - start - removed;
        if shown < SHOWN {
            out += &format!("@@ -{} +{} @@\n", span(i, removed), span(j, added));
        }
        let lines = a[i..i + removed].iter().map(|l| ('-', l));
        for (sign, line) in lines.chain(b[j..j + added].iter().map(|l| ('+', l))) {
            if shown == SHOWN {
                hidden += 1;
                continue;
            }
            shown += 1;
            out.push(sign);
            out += line;
            if !line.ends_with('\n') {
                out += "\n\\ No newline at end of file\n";
            }
        }
        (i, j) = (i + removed, j + added);
    }
    if hidden > 0 {
        out += &format!("… and {hidden} more changed lines\n");
    }
    out
}

/// `git diff`'s way of naming lines: the first and the count, the count left out when it is
/// one, and the line before when it is none.
fn span(index: usize, count: usize) -> String {
    match count {
        0 => format!("{index},0"),
        1 => format!("{}", index + 1),
        _ => format!("{},{count}", index + 1),
    }
}

/// The edit from `a` to `b`: the common lines at each end kept, and the longest common
/// subsequence of the middle.
fn ops(a: &[&str], b: &[&str]) -> Vec<Op> {
    let pre = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[pre..], &b[pre..]);
    let post = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (x, y) = (&a[..a.len() - post], &b[..b.len() - post]);
    let mut out = vec![Op::Keep; pre];
    if x.len().saturating_mul(y.len()) > CELLS {
        out.extend(std::iter::repeat_n(Op::Remove, x.len()));
        out.extend(std::iter::repeat_n(Op::Add, y.len()));
    } else {
        // len[i * w + j]: the longest common subsequence of x[i..] and y[j..].
        let w = y.len() + 1;
        let mut len = vec![0u32; (x.len() + 1) * w];
        for i in (0..x.len()).rev() {
            for j in (0..y.len()).rev() {
                len[i * w + j] = if x[i] == y[j] {
                    len[(i + 1) * w + j + 1] + 1
                } else {
                    len[(i + 1) * w + j].max(len[i * w + j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < x.len() || j < y.len() {
            if i < x.len() && j < y.len() && x[i] == y[j] {
                out.push(Op::Keep);
                (i, j) = (i + 1, j + 1);
            } else if j == y.len() || (i < x.len() && len[(i + 1) * w + j] >= len[i * w + j + 1]) {
                out.push(Op::Remove);
                i += 1;
            } else {
                out.push(Op::Add);
                j += 1;
            }
        }
    }
    out.extend(std::iter::repeat_n(Op::Keep, post));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bless_is_refused_in_ci_and_needs_exactly_one() {
        assert_eq!(mode(None, None), Mode::Compare);
        assert_eq!(mode(Some("1"), None), Mode::Bless);
        assert_eq!(mode(Some("1"), Some("")), Mode::Bless);
        assert_eq!(mode(Some("1"), Some("true")), Mode::Refuse);
        assert_eq!(mode(Some("0"), Some("true")), Mode::Compare);
        assert_eq!(mode(Some("yes"), None), Mode::Compare);
    }

    #[test]
    fn the_diff_names_each_change_and_its_place() {
        assert_eq!(diff("a\nb\n", "a\nb\n"), "");
        assert_eq!(diff("a\nb\nc\n", "a\nB\nc\n"), "@@ -2 +2 @@\n-b\n+B\n");
        assert_eq!(diff("a\nc\n", "a\nb\nc\n"), "@@ -1,0 +2 @@\n+b\n");
        assert_eq!(diff("a\nb\nc\n", "a\nc\n"), "@@ -2 +1,0 @@\n-b\n");
        assert_eq!(
            diff("a\nb\nc\nd\ne\n", "A\nb\nc\nd\nE\nf\n"),
            "@@ -1 +1 @@\n-a\n+A\n@@ -5 +5,2 @@\n-e\n+E\n+f\n"
        );
        assert_eq!(
            diff("a\n", "a"),
            "@@ -1 +1 @@\n-a\n+a\n\\ No newline at end of file\n"
        );
        assert_eq!(diff("", "a\n"), "@@ -0,0 +1 @@\n+a\n");
    }

    #[test]
    fn a_long_diff_stops_after_eighty_changed_lines() {
        let new: String = (0..200).map(|i| format!("{i}\n")).collect();
        let shown = diff("", &new);
        assert_eq!(shown.lines().filter(|l| l.starts_with('+')).count(), 80);
        assert!(shown.ends_with("… and 120 more changed lines\n"), "{shown}");
    }

    #[test]
    fn compare_passes_on_a_match_and_fails_with_the_diff() {
        let dir = scratch("compare");
        let path = dir.join("page.txt");
        std::fs::write(&path, "a\nb\n").unwrap();
        run(&path, "page.txt", "a\nb\n", Mode::Compare);
        let err = std::panic::catch_unwind(|| run(&path, "page.txt", "a\nB\n", Mode::Compare))
            .expect_err("a changed line fails");
        let text = err.downcast_ref::<String>().expect("a formatted panic");
        assert!(
            text.contains("page.txt differs; run with AGORA_BLESS=1"),
            "{text}"
        );
        assert!(text.contains("@@ -2 +2 @@\n-b\n+B\n"), "{text}");
        let missing = dir.join("none.txt");
        assert!(std::panic::catch_unwind(|| run(&missing, "none.txt", "", Mode::Compare)).is_err());
    }

    #[test]
    fn bless_writes_the_file_and_refuse_leaves_it() {
        let dir = scratch("bless");
        let path = dir.join("page.txt");
        std::fs::write(&path, "a\n").unwrap();
        assert!(std::panic::catch_unwind(|| run(&path, "page.txt", "b\n", Mode::Refuse)).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "a\n");
        run(&path, "page.txt", "b\n", Mode::Bless);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "b\n");
        let fresh = dir.join("new.txt");
        run(&fresh, "new.txt", "c\n", Mode::Bless);
        assert_eq!(std::fs::read_to_string(&fresh).unwrap(), "c\n");
    }

    fn scratch(test: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("agora-golden-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}
