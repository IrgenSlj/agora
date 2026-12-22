//! Patches between two lists, so a log entry stores what changed in a list, not the list twice.
//!
//! A patch is a list of hunks. A hunk keeps `skip` elements of the old list, drops the next
//! `drop`, then inserts its own elements. Elements after the last hunk are kept. Elements are
//! equal when their canonical JSON is equal.

use agora_model::agora_json::{self, Value};

/// One edit in a patch.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Hunk {
    /// Old elements kept before this edit, counted from the end of the edit before it.
    pub skip: usize,
    /// Old elements dropped.
    pub drop: usize,
    /// New elements put in their place.
    pub insert: Vec<Value>,
}

/// The most edits the exact diff looks for. A middle part that differs more is one hunk.
/// The search keeps about `MAX_EDITS`² positions: 1,000 edits take about 8 MB.
const MAX_EDITS: usize = 1000;

/// A short patch that turns `old` into `new`.
pub(crate) fn diff(old: &[Value], new: &[Value]) -> Vec<Hunk> {
    let a: Vec<String> = old.iter().map(agora_json::to_canonical).collect();
    let b: Vec<String> = new.iter().map(agora_json::to_canonical).collect();
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..]
        .iter()
        .rev()
        .zip(b[head..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (a, b) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    let edits = shortest_edits(a, b).unwrap_or_else(|| {
        let mut all = vec![Edit::Drop; a.len()];
        all.extend(vec![Edit::Insert; b.len()]);
        all
    });
    let mut hunks: Vec<Hunk> = Vec::new();
    let mut skip = head;
    let mut open = false;
    let mut j = head;
    for edit in edits {
        match edit {
            Edit::Keep => {
                skip += 1;
                j += 1;
                open = false;
            }
            Edit::Drop | Edit::Insert => {
                if !open {
                    hunks.push(Hunk {
                        skip,
                        drop: 0,
                        insert: Vec::new(),
                    });
                    skip = 0;
                    open = true;
                }
                let hunk = hunks.last_mut().expect("a hunk was just opened");
                if edit == Edit::Drop {
                    hunk.drop += 1;
                } else {
                    hunk.insert.push(new[j].clone());
                    j += 1;
                }
            }
        }
    }
    hunks
}

/// The list a patch makes from `old`, or why it does not fit.
pub(crate) fn apply(old: &[Value], hunks: &[Hunk]) -> Result<Vec<Value>, String> {
    let mut out = Vec::with_capacity(old.len());
    let mut at = 0usize;
    for (n, hunk) in hunks.iter().enumerate() {
        let start = at.checked_add(hunk.skip);
        let end = start.and_then(|s| s.checked_add(hunk.drop));
        let (Some(start), Some(end)) = (start, end) else {
            return Err(format!("hunk {} runs past the list", n + 1));
        };
        if end > old.len() {
            return Err(format!("hunk {} runs past the list", n + 1));
        }
        out.extend_from_slice(&old[at..start]);
        out.extend(hunk.insert.iter().cloned());
        at = end;
    }
    out.extend_from_slice(&old[at..]);
    Ok(out)
}

/// A patch as JSON: `[[skip, drop, [elements]], ...]`.
pub(crate) fn to_json(hunks: &[Hunk]) -> Value {
    Value::Array(
        hunks
            .iter()
            .map(|h| {
                Value::Array(vec![
                    agora_json::ToJson::to_json(&h.skip),
                    agora_json::ToJson::to_json(&h.drop),
                    Value::Array(h.insert.clone()),
                ])
            })
            .collect(),
    )
}

/// A patch read back from JSON.
pub(crate) fn from_json(value: &Value) -> Result<Vec<Hunk>, String> {
    let bad = || "a patch is a list of [skip, drop, [elements]]".to_string();
    let count = |v: &Value| {
        v.as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(bad)
    };
    let list = value.as_array().ok_or_else(bad)?;
    list.iter()
        .map(|h| match h.as_array().map(Vec::as_slice) {
            Some([skip, drop, Value::Array(insert)]) => Ok(Hunk {
                skip: count(skip)?,
                drop: count(drop)?,
                insert: insert.clone(),
            }),
            _ => Err(bad()),
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Edit {
    Keep,
    Drop,
    Insert,
}

/// The shortest edit script from `a` to `b` (the greedy method of Myers, 1986), or `None` when
/// it needs more than `MAX_EDITS` drops and inserts.
fn shortest_edits(a: &[String], b: &[String]) -> Option<Vec<Edit>> {
    let (n, m) = (a.len() as isize, b.len() as isize);
    // trace[d][k + d] is the furthest x reached on diagonal k = x - y with d edits.
    let mut trace: Vec<Vec<isize>> = Vec::new();
    for d in 0..=(MAX_EDITS as isize).min(n + m) {
        let mut v = vec![0isize; 2 * d as usize + 1];
        for k in (-d..=d).step_by(2) {
            let mut x = if d == 0 {
                0
            } else {
                let prev = &trace[d as usize - 1];
                let at = |k: isize| prev[(k + d - 1) as usize];
                if k == -d || (k != d && at(k - 1) < at(k + 1)) {
                    at(k + 1)
                } else {
                    at(k - 1) + 1
                }
            };
            let mut y = x - k;
            while x < n && y < m && a[x as usize] == b[y as usize] {
                x += 1;
                y += 1;
            }
            v[(k + d) as usize] = x;
            if x >= n && y >= m {
                trace.push(v);
                return Some(walk_back(&trace, n, m));
            }
        }
        trace.push(v);
    }
    None
}

/// The edits along the path the search found, first to last.
fn walk_back(trace: &[Vec<isize>], n: isize, m: isize) -> Vec<Edit> {
    let mut edits = Vec::new();
    let (mut x, mut y) = (n, m);
    for d in (1..trace.len() as isize).rev() {
        let k = x - y;
        let prev = &trace[d as usize - 1];
        let at = |k: isize| prev[(k + d - 1) as usize];
        let down = k == -d || (k != d && at(k - 1) < at(k + 1));
        let from_k = if down { k + 1 } else { k - 1 };
        let from_x = at(from_k);
        let from_y = from_x - from_k;
        let (step_x, step_y) = if down {
            (from_x, from_y + 1)
        } else {
            (from_x + 1, from_y)
        };
        while x > step_x && y > step_y {
            edits.push(Edit::Keep);
            x -= 1;
            y -= 1;
        }
        edits.push(if down { Edit::Insert } else { Edit::Drop });
        (x, y) = (from_x, from_y);
    }
    while x > 0 && y > 0 {
        edits.push(Edit::Keep);
        x -= 1;
        y -= 1;
    }
    edits.reverse();
    edits
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(s: &str) -> Vec<Value> {
        s.chars().map(|c| Value::String(c.to_string())).collect()
    }

    fn round_trip(old: &str, new: &str) -> Vec<Hunk> {
        let (a, b) = (list(old), list(new));
        let hunks = diff(&a, &b);
        assert_eq!(apply(&a, &hunks).unwrap(), b, "{old} -> {new}: {hunks:?}");
        let again = from_json(&to_json(&hunks)).unwrap();
        assert_eq!(again, hunks);
        hunks
    }

    #[test]
    fn equal_lists_need_no_hunk() {
        assert!(round_trip("abc", "abc").is_empty());
        assert!(round_trip("", "").is_empty());
    }

    #[test]
    fn one_insert_in_the_middle_is_one_small_hunk() {
        let hunks = round_trip("abcdef", "abcXdef");
        assert_eq!(
            hunks,
            vec![Hunk {
                skip: 3,
                drop: 0,
                insert: list("X")
            }]
        );
    }

    #[test]
    fn edits_far_apart_are_separate_hunks() {
        let hunks = round_trip("abcdefgh", "aXcdefgYh");
        assert_eq!(hunks.len(), 2, "{hunks:?}");
        let inserted: usize = hunks.iter().map(|h| h.insert.len()).sum();
        assert_eq!(inserted, 2);
    }

    #[test]
    fn whole_replacements_and_empties_round_trip() {
        round_trip("", "abc");
        round_trip("abc", "");
        round_trip("abc", "xyz");
        round_trip("aaaa", "aa");
        round_trip("abab", "baba");
    }

    #[test]
    fn many_mixed_edits_round_trip() {
        // A fixed pseudo-random walk, so a failure repeats.
        let mut seed = 0x2545_f491_u32;
        let mut next = |bound: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed % bound
        };
        for _ in 0..300 {
            let old: String = (0..next(30))
                .map(|_| (b'a' + next(5) as u8) as char)
                .collect();
            let mut new: Vec<char> = old.chars().collect();
            for _ in 0..next(6) {
                let at = next(new.len() as u32 + 1) as usize;
                if next(2) == 0 && at < new.len() {
                    new.remove(at);
                } else {
                    new.insert(at, (b'a' + next(7) as u8) as char);
                }
            }
            round_trip(&old, &new.into_iter().collect::<String>());
        }
    }

    #[test]
    fn a_patch_that_runs_past_the_list_is_refused() {
        let hunks = vec![Hunk {
            skip: 2,
            drop: 2,
            insert: Vec::new(),
        }];
        assert!(apply(&list("abc"), &hunks).is_err());
        let huge = vec![Hunk {
            skip: usize::MAX,
            drop: 1,
            insert: Vec::new(),
        }];
        assert!(apply(&list("abc"), &huge).is_err());
    }

    #[test]
    fn malformed_patches_are_refused() {
        for text in [r#"{}"#, r#"[[1,2]]"#, r#"[[1,-2,[]]]"#, r#"[["1",0,[]]]"#] {
            let value = agora_json::parse(text).unwrap();
            assert!(from_json(&value).is_err(), "{text}");
        }
    }

    #[test]
    fn past_the_edit_limit_the_middle_is_one_hunk() {
        let numbers = |from: u64| -> Vec<Value> {
            (from..from + MAX_EDITS as u64 + 10)
                .map(|n| agora_json::ToJson::to_json(&n))
                .collect()
        };
        let (old, new) = (numbers(0), numbers(100_000));
        let hunks = diff(&old, &new);
        assert_eq!(hunks.len(), 1);
        assert_eq!(apply(&old, &hunks).unwrap(), new);
    }
}
