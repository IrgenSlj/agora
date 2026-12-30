//! The rule over a crate's modules: which of them use each other in a circle. Such modules cannot be
//! read, tested or moved one at a time.

use super::Place;
use agora_source::health::Shape;
use std::collections::BTreeMap;

/// One module's use of another: how often, and the first place.
struct Use {
    times: usize,
    path: String,
    line: u32,
}

/// The crate a source file belongs to, the crate's top module that holds it, and how deep the
/// file's own module lies below the crate's root. The root itself and separate programs have none.
fn stands(path: &str) -> Option<(&str, &str, usize)> {
    let (krate, file) = match path.split_once("/src/") {
        Some(split) => split,
        None => ("", path.strip_prefix("src/")?),
    };
    let module = file.strip_suffix(".rs")?;
    let module = module.strip_suffix("/mod").unwrap_or(module);
    let mut parts = module.split('/');
    let top = parts.next()?;
    (!matches!(top, "lib" | "main" | "bin")).then(|| (krate, top, 1 + parts.count()))
}

/// The fewest uses that must go so that no circle is left, for each crate; found by trying, so in
/// a large knot it may name a few more than needed. The crate with the most comes first.
pub(super) fn module_loops(shapes: &[(&str, Shape<'_>)]) -> Vec<Place> {
    let mut crates: BTreeMap<&str, Vec<(&str, usize, &str, &Shape<'_>)>> = BTreeMap::new();
    for (path, shape) in shapes {
        if let Some((krate, top, depth)) = stands(path) {
            let files = crates.entry(krate).or_default();
            files.push((top, depth, path, shape));
        }
    }
    let mut found: Vec<Vec<Place>> = crates.values().map(|files| loops(files)).collect();
    found.sort_by_key(|places| std::cmp::Reverse(places.len()));
    found.into_iter().flatten().collect()
}

fn loops(files: &[(&str, usize, &str, &Shape<'_>)]) -> Vec<Place> {
    let mut names: Vec<&str> = files.iter().map(|f| f.0).collect();
    names.sort_unstable();
    names.dedup();
    let mut uses: BTreeMap<(usize, usize), Use> = BTreeMap::new();
    for (top, depth, path, shape) in files {
        let from = names
            .binary_search(top)
            .expect("each file's module is named");
        for reach in &shape.reaches {
            let to_root = reach.up.is_none_or(|up| up == *depth);
            let Ok(to) = names.binary_search(&reach.name) else {
                continue;
            };
            if to_root && to != from {
                let first = uses.entry((from, to)).or_insert_with(|| Use {
                    times: 0,
                    path: (*path).to_string(),
                    line: reach.line,
                });
                first.times += 1;
            }
        }
    }
    against(names.len(), &uses)
        .into_iter()
        .map(|(from, to)| {
            let at = &uses[&(from, to)];
            let times = match at.times {
                1 => String::new(),
                n => format!(", {n} times"),
            };
            Place {
                path: at.path.clone(),
                line: at.line,
                what: format!(
                    "{} uses {}, which leads back to it{times}",
                    names[from], names[to]
                ),
            }
        })
        .collect()
}

/// An order to begin with. Whom nobody left uses goes to the top and who uses nobody left to the
/// bottom; when neither is there, who uses most and is used least goes to the top.
fn first_order(mut left: Vec<usize>, cost: &[Vec<i64>]) -> Vec<usize> {
    let (mut top, mut bottom) = (Vec::new(), Vec::new());
    while !left.is_empty() {
        let uses = |v: usize| -> i64 { left.iter().map(|&w| cost[v][w]).sum() };
        let used = |v: usize| -> i64 { left.iter().map(|&w| cost[w][v]).sum() };
        let (at, low) = if let Some(at) = left.iter().position(|&v| uses(v) == 0) {
            (at, true)
        } else {
            let lean = |&at: &usize| used(left[at]) - uses(left[at]);
            let unused = left.iter().position(|&v| used(v) == 0);
            let best = unused.or_else(|| (0..left.len()).min_by_key(lean));
            (best.expect("somebody is left"), false)
        };
        let v = left.remove(at);
        if low { &mut bottom } else { &mut top }.push(v);
    }
    top.extend(bottom.into_iter().rev());
    top
}

/// The uses that go against the best order found, users first. Only uses in a circle count.
fn against(n: usize, uses: &BTreeMap<(usize, usize), Use>) -> Vec<(usize, usize)> {
    let mut leads = vec![vec![false; n]; n];
    for &(a, b) in uses.keys() {
        leads[a][b] = true;
    }
    for via in 0..n {
        let onward = leads[via].clone();
        for from in leads.iter_mut().filter(|from| from[via]) {
            for (to, on) in from.iter_mut().zip(&onward) {
                *to |= on;
            }
        }
    }
    // What a use costs when it goes against the order: mostly that it does, a little how often.
    let mut cost = vec![vec![0i64; n]; n];
    for (&(a, b), u) in uses {
        if leads[b][a] {
            cost[a][b] = 100 + 15 * u.times as i64;
        }
    }
    let circle: Vec<usize> = (0..n).filter(|&v| leads[v][v]).collect();
    // Two beginnings, for a search by single moves can end in either one's own hollow.
    let ends = [first_order(circle.clone(), &cost), circle].map(|order| settled(order, &cost));
    let price = |back: &Vec<(usize, usize)>| back.iter().map(|&(a, b)| cost[a][b]).sum::<i64>();
    ends.into_iter().min_by_key(price).unwrap_or_default()
}

/// Moves each module to where it costs least, until no move helps: the uses that still go against.
fn settled(mut order: Vec<usize>, cost: &[Vec<i64>]) -> Vec<(usize, usize)> {
    let mut moved = true;
    while moved {
        moved = false;
        for v in order.clone() {
            let old = order.iter().position(|&w| w == v).expect("v is in it");
            order.remove(old);
            // Standing first, it goes against everybody who uses it.
            let mut here: i64 = order.iter().map(|&w| cost[w][v]).sum();
            let mut costs = vec![here];
            for &w in &order {
                here += cost[v][w] - cost[w][v];
                costs.push(here);
            }
            let best = (0..costs.len()).min_by_key(|&i| costs[i]).unwrap_or(old);
            let place = if costs[best] < costs[old] { best } else { old };
            moved |= place != old;
            order.insert(place, v);
        }
    }
    let mut back: Vec<(usize, usize)> = Vec::new();
    for (i, &later) in order.iter().enumerate() {
        let above = order[..i].iter().filter(|&&w| cost[later][w] > 0);
        back.extend(above.map(|&w| (later, w)));
    }
    back.sort_unstable();
    back
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_source::health::shape;

    /// What the rule finds in files given as path and text.
    fn found(files: &[(&str, &str)]) -> Vec<(String, u32, String)> {
        let shapes: Vec<(&str, Shape<'_>)> = files
            .iter()
            .map(|(path, text)| (*path, shape(text, path.contains("tests"))))
            .collect();
        module_loops(&shapes)
            .into_iter()
            .map(|p| (p.path, p.line, p.what))
            .collect()
    }

    #[test]
    fn modules_that_use_downwards_only_are_in_order() {
        let files = [
            (
                "crates/a/src/lib.rs",
                "mod top; mod low;\nuse crate::top::go;",
            ),
            ("crates/a/src/top.rs", "use crate::{low::x, mid};"),
            ("crates/a/src/mid.rs", "use super::low;"),
            ("crates/a/src/low.rs", "use crate::Error;"),
        ];
        assert_eq!(found(&files), []);
    }

    #[test]
    fn the_rarer_use_of_a_circle_is_named_where_it_first_stands() {
        let files = [
            (
                "crates/a/src/value.rs",
                "use crate::object::Object;\nfn f(o: crate::object::Key) {}",
            ),
            ("crates/a/src/object.rs", "\nuse crate::value::Value;"),
        ];
        let what = "object uses value, which leads back to it";
        let want = ("crates/a/src/object.rs".to_string(), 2, what.to_string());
        assert_eq!(found(&files), [want]);
    }

    #[test]
    fn a_circle_through_three_modules_and_a_folder_costs_one_use() {
        let files = [
            ("src/a.rs", "use crate::b;\nuse crate::b::x;"),
            ("src/b/mod.rs", "mod deep;"),
            (
                "src/b/deep.rs",
                "use super::super::c::{y, z};\nuse super::x;\nuse crate::c;",
            ),
            ("src/c.rs", "fn f() { crate::a::go(); }"),
        ];
        let what = "c uses a, which leads back to it";
        assert_eq!(found(&files), [("src/c.rs".into(), 1, what.into())]);
    }

    #[test]
    fn tests_other_crates_and_programs_close_no_circle() {
        let files = [
            ("crates/a/src/x.rs", "use crate::y;"),
            (
                "crates/a/src/y.rs",
                "#[cfg(test)]\nmod tests { use crate::x; }",
            ),
            ("crates/a/src/y/tests.rs", "use crate::x;"),
            ("crates/b/src/y.rs", "use crate::x;"),
            ("crates/a/src/bin/y.rs", "use crate::x;"),
        ];
        assert_eq!(found(&files), []);
    }

    #[test]
    fn the_crate_with_the_largest_knot_comes_first() {
        let pair = |a: &'static str, b: &'static str| [(a, "use crate::y;"), (b, "use crate::x;")];
        let mut files = pair("crates/a/src/x.rs", "crates/a/src/y.rs").to_vec();
        files.extend([
            ("crates/b/src/x.rs", "use crate::{y, z};"),
            ("crates/b/src/y.rs", "use crate::{x, z};"),
            ("crates/b/src/z.rs", "use crate::{x, y};"),
        ]);
        let paths: Vec<bool> = (found(&files).iter())
            .map(|f| f.0.starts_with("crates/b/"))
            .collect();
        assert_eq!(paths, [true, true, true, false]);
    }
}
