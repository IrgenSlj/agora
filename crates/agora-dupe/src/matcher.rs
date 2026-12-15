//! Matches fingerprints across files in different crates.

use crate::lexer::{Token, tokens};
use crate::winnow::fingerprints;
use std::collections::{BTreeMap, HashMap};

/// A Rust source file, as text, with the crate it belongs to.
#[derive(Clone, Debug)]
pub struct SourceFile {
    /// The repository.
    pub repo: String,
    /// The crate.
    pub krate: String,
    /// The path relative to the crate's folder.
    pub path: String,
    /// The text.
    pub text: String,
}

/// Where a piece of code sits.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    /// The repository.
    pub repo: String,
    /// The crate.
    pub krate: String,
    /// The path relative to the crate's folder.
    pub path: String,
    /// The first line, counted from 1.
    pub first_line: u32,
    /// The last line.
    pub last_line: u32,
}

/// Two places in different crates that hold the same code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Twin {
    /// The first place, the smaller by name.
    pub a: Place,
    /// The second place.
    pub b: Place,
    /// How many tokens the shorter side covers.
    pub tokens: usize,
}

/// The settings.
#[derive(Clone, Debug)]
pub struct Options {
    /// Tokens per hashed run.
    pub k: usize,
    /// Hashes per window.
    pub w: usize,
    /// The fewest tokens a twin may cover.
    pub min: usize,
    /// A fingerprint found in more files than this is boilerplate and is ignored.
    pub max_files: usize,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            k: 30,
            w: 20,
            min: 50,
            max_files: 10,
        }
    }
}

/// The most places one fingerprint may have in all files before it is ignored.
const MAX_ENTRIES: usize = 1000;

struct Region {
    last: (usize, usize),
    lo_a: usize,
    hi_a: usize,
    lo_b: usize,
    hi_b: usize,
}

fn regions(mut pairs: Vec<(usize, usize)>, w: usize) -> Vec<Region> {
    pairs.sort_unstable();
    pairs.dedup();
    let mut open: Vec<Region> = Vec::new();
    let mut done: Vec<Region> = Vec::new();
    for (pa, pb) in pairs {
        let (stale, live): (Vec<Region>, Vec<Region>) =
            open.into_iter().partition(|r| pa > r.hi_a + w);
        done.extend(stale);
        open = live;
        let near = open
            .iter_mut()
            .find(|r| pb.abs_diff(r.last.1) <= w && pa.abs_diff(r.last.0) <= w);
        match near {
            Some(r) => {
                r.last = (pa, pb);
                r.hi_a = r.hi_a.max(pa);
                r.lo_b = r.lo_b.min(pb);
                r.hi_b = r.hi_b.max(pb);
            }
            None => open.push(Region {
                last: (pa, pb),
                lo_a: pa,
                hi_a: pa,
                lo_b: pb,
                hi_b: pb,
            }),
        }
    }
    done.extend(open);
    done
}

fn lines(toks: &[Token], lo: usize, hi: usize) -> (u32, u32) {
    let last = hi.min(toks.len().saturating_sub(1));
    (toks[lo.min(last)].line, toks[last].line)
}

/// Finds twins: code shared by files of different crates.
///
/// The result is sorted by tokens, largest first, then by place.
pub fn find(files: &[SourceFile], opts: &Options) -> Vec<Twin> {
    let mut order: Vec<&SourceFile> = files.iter().collect();
    order.sort_by(|x, y| (&x.repo, &x.krate, &x.path).cmp(&(&y.repo, &y.krate, &y.path)));
    let toks: Vec<Vec<Token>> = order.iter().map(|f| tokens(&f.text)).collect();

    let mut index: HashMap<u64, Vec<(usize, usize)>> = HashMap::new();
    for (fi, t) in toks.iter().enumerate() {
        for (hash, pos) in fingerprints(t, opts.k, opts.w) {
            index.entry(hash).or_default().push((fi, pos));
        }
    }

    let same_crate =
        |x: usize, y: usize| order[x].repo == order[y].repo && order[x].krate == order[y].krate;
    let mut shared: BTreeMap<(usize, usize), Vec<(usize, usize)>> = BTreeMap::new();
    for places in index.values() {
        let mut ids: Vec<usize> = places.iter().map(|p| p.0).collect();
        ids.dedup();
        ids.sort_unstable();
        ids.dedup();
        if ids.len() < 2 || ids.len() > opts.max_files || places.len() > MAX_ENTRIES {
            continue;
        }
        for (i, &(fa, pa)) in places.iter().enumerate() {
            for &(fb, pb) in &places[i + 1..] {
                if fa == fb || same_crate(fa, fb) {
                    continue;
                }
                if fa < fb {
                    shared.entry((fa, fb)).or_default().push((pa, pb));
                } else {
                    shared.entry((fb, fa)).or_default().push((pb, pa));
                }
            }
        }
    }

    let mut out = Vec::new();
    for ((fa, fb), pairs) in shared {
        for r in regions(pairs, opts.w) {
            let len_a = r.hi_a - r.lo_a + opts.k;
            let len_b = r.hi_b - r.lo_b + opts.k;
            let covered = len_a.min(len_b);
            if covered < opts.min {
                continue;
            }
            let place = |fi: usize, lo: usize, len: usize| {
                let (first_line, last_line) = lines(&toks[fi], lo, lo + len - 1);
                Place {
                    repo: order[fi].repo.clone(),
                    krate: order[fi].krate.clone(),
                    path: order[fi].path.clone(),
                    first_line,
                    last_line,
                }
            };
            out.push(Twin {
                a: place(fa, r.lo_a, len_a),
                b: place(fb, r.lo_b, len_b),
                tokens: covered,
            });
        }
    }
    out.sort_by(|x, y| {
        y.tokens
            .cmp(&x.tokens)
            .then_with(|| (&x.a, &x.b).cmp(&(&y.a, &y.b)))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGINAL: &str = "\
//! A file.

pub fn total(items: &[Item], rate: u32) -> Result<u64, String> {
    let mut sum: u64 = 0;
    for item in items {
        if item.count == 0 {
            return Err(format!(\"empty item {}\", item.name));
        }
        let part = u64::from(item.count) * u64::from(rate) + 100;
        sum = sum.checked_add(part).ok_or(\"overflow\".to_string())?;
        if sum > 1_000_000 {
            sum = sum / 2;
        }
    }
    match sum {
        0 => Err(\"nothing\".to_string()),
        n => Ok(n),
    }
}
";

    const RENAMED: &str = "\
// Another crate, other words.
use std::fmt;

pub fn add_up(rows: &[Row], factor: u32) -> Result<u64, String> {
    let mut acc: u64 = 5;
    for row in rows {
        if row.number == 3 {
            return Err(format!(\"blank row {}\", row.label));
        }
        let piece = u64::from(row.number) * u64::from(factor) + 7;
        acc = acc.checked_add(piece).ok_or(\"too big\".to_string())?;
        if acc > 42 {
            acc = acc / 9;
        }
    }
    match acc {
        1 => Err(\"none\".to_string()),
        m => Ok(m),
    }
}
";

    fn file(krate: &str, text: &str) -> SourceFile {
        SourceFile {
            repo: "r".into(),
            krate: krate.into(),
            path: "src/lib.rs".into(),
            text: text.into(),
        }
    }

    fn small() -> Options {
        Options {
            k: 10,
            w: 6,
            min: 30,
            max_files: 10,
        }
    }

    #[test]
    fn a_renamed_copy_matches_with_line_ranges() {
        let twins = find(&[file("one", ORIGINAL), file("two", RENAMED)], &small());
        assert_eq!(twins.len(), 1, "{twins:?}");
        let t = &twins[0];
        assert_eq!((t.a.krate.as_str(), t.b.krate.as_str()), ("one", "two"));
        assert!(t.tokens >= 100, "{}", t.tokens);
        assert!(t.a.first_line >= 3 && t.a.first_line <= 5, "{:?}", t.a);
        assert!((15..=19).contains(&t.a.last_line), "{:?}", t.a);
        assert!(t.b.first_line >= 4 && t.b.first_line <= 6, "{:?}", t.b);
        assert!((16..=20).contains(&t.b.last_line), "{:?}", t.b);
    }

    #[test]
    fn the_same_crate_gives_nothing() {
        let twins = find(&[file("one", ORIGINAL), file("one", RENAMED)], &small());
        assert!(twins.is_empty());
    }

    #[test]
    fn unrelated_files_give_nothing() {
        let other = "pub struct Door { open: bool }\nimpl Door {\n    pub fn toggle(&mut self) {\n        self.open = !self.open;\n    }\n}\n";
        let twins = find(&[file("one", ORIGINAL), file("two", other)], &small());
        assert!(twins.is_empty());
    }

    #[test]
    fn a_fingerprint_in_too_many_files_is_ignored() {
        let mut files = Vec::new();
        for n in 0..4 {
            files.push(file(&format!("c{n}"), ORIGINAL));
        }
        let all = Options {
            max_files: 4,
            ..small()
        };
        assert!(!find(&files, &all).is_empty());
        let few = Options {
            max_files: 3,
            ..small()
        };
        assert!(find(&files, &few).is_empty());
    }
}
