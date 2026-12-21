use super::*;
use agora_model::agora_json::Object;
use agora_model::{Fact, json};
use std::path::PathBuf;

fn item(kind: &str, path: &str, line: usize) -> Value {
    let mut o = Object::new();
    o.insert("kind", kind);
    o.insert("name", "x");
    o.insert("path", path);
    o.insert("line", line as i32);
    Value::Object(o)
}

fn items(list: &[(&str, &str, usize)]) -> Value {
    let all = list
        .iter()
        .flat_map(|&(kind, path, n)| (1..=n).map(move |k| item(kind, path, k * 10)))
        .collect();
    Value::Array(all)
}

fn repos(names: &[&str]) -> Vec<(String, PathBuf)> {
    names
        .iter()
        .map(|n| (n.to_string(), PathBuf::from(format!("/{n}"))))
        .collect()
}

/// Two repositories and an empty one: an entry on top, a foundation and a contract below, a
/// crate alone, a worker in the other repository, and one crate off the floors.
fn graph() -> Graph {
    let f = |s: &str, k: &str, v| Fact::new(s, k, v, "t", "t");
    let facts = vec![
        f("crate:a/app", "cargo.layer", json!(6)),
        f("crate:a/app", "cargo.uses", json!("crate:a/core")),
        f("crate:a/app", "cargo.uses", json!("crate:a/kit")),
        f(
            "crate:a/app",
            "rust.items",
            items(&[("fn", "src/main.rs", 2)]),
        ),
        f("crate:a/app", "rust.lines", json!(40)),
        f("crate:a/core", "cargo.layer", json!(1)),
        f(
            "crate:a/core",
            "rust.items",
            items(&[
                ("struct", "src/lib.rs", 10),
                ("fn", "src/graph.rs", 15),
                ("const", "src/model.rs", 5),
            ]),
        ),
        f("crate:a/core", "rust.lines", json!(900)),
        f("crate:a/kit", "cargo.layer", json!(2)),
        f(
            "crate:a/kit",
            "rust.items",
            items(&[("trait", "src/lib.rs", 2), ("struct", "src/lib.rs", 1)]),
        ),
        f("crate:a/lone", "cargo.layer", json!(3)),
        f("crate:a/loose", "cargo.targets", json!(["lib"])),
        f("crate:b/b-one", "cargo.layer", json!(4)),
        f("crate:b/b-one", "cargo.uses", json!("crate:a/core")),
        f("crate:b/b-one", "cargo.uses", json!("crate:a/kit")),
        f("crate:b/b-two", "cargo.layer", json!(5)),
        f("crate:b/b-two", "cargo.uses", json!("crate:b/b-one")),
    ];
    Graph::from_facts(&facts, &repos(&["a", "b", "empty"]))
}

fn names(cube: &Cube) -> Vec<&str> {
    cube.parts.iter().map(|p| p.id.0.as_str()).collect()
}

fn part<'a>(cube: &'a Cube, id: &str) -> &'a Part {
    cube.parts.iter().find(|p| p.id.0 == id).expect(id)
}

const EPS: f64 = 1e-9;

/// Every block stands inside its strip and the cube, on its floor, at most half a floor high.
fn assert_inside(cube: &Cube, layout: &CubeLayout) {
    assert_eq!(layout.blocks.len(), cube.parts.len());
    assert_eq!(layout.walls.len(), layout.strips.len() + 1);
    for (p, b) in cube.parts.iter().zip(&layout.blocks) {
        let (lo, hi) = (layout.walls[b.strip], layout.walls[b.strip + 1]);
        assert!(
            b.x >= lo - EPS && b.x + b.side <= hi + EPS,
            "{} across",
            p.id
        );
        assert!(b.y >= -EPS && b.y + b.side <= SIDE + EPS, "{} along", p.id);
        assert_eq!(b.z, f64::from(p.floor) * floor_gap(), "{} floor", p.id);
        assert!(b.side > 0.0 && b.height > 0.0, "{} size", p.id);
        assert!(b.height <= floor_gap() / 2.0 + EPS, "{} height", p.id);
    }
}

/// No two blocks of one strip and one floor overlap.
fn assert_apart(cube: &Cube, layout: &CubeLayout) {
    let b = &layout.blocks;
    for i in 0..b.len() {
        for j in i + 1..b.len() {
            if b[i].strip != b[j].strip || cube.parts[i].floor != cube.parts[j].floor {
                continue;
            }
            let apart = b[i].x + b[i].side <= b[j].x + EPS
                || b[j].x + b[j].side <= b[i].x + EPS
                || b[i].y + b[i].side <= b[j].y + EPS
                || b[j].y + b[j].side <= b[i].y + EPS;
            assert!(apart, "{} and {}", cube.parts[i].id, cube.parts[j].id);
        }
    }
}

#[test]
fn parts_follow_the_repositories_then_the_names() {
    let cube = Cube::build(&graph());
    assert_eq!(cube.repos, ["a", "b"]);
    assert_eq!(
        names(&cube),
        [
            "crate:a/app",
            "crate:a/core",
            "crate:a/kit",
            "crate:a/lone",
            "crate:b/b-one",
            "crate:b/b-two"
        ]
    );
    assert_eq!(cube.off_floor, [NodeId("crate:a/loose".into())]);
}

#[test]
fn a_part_counts_its_items_lines_and_files() {
    let cube = Cube::build(&graph());
    let core = part(&cube, "crate:a/core");
    assert_eq!((core.items, core.lines, core.files.len()), (30, 900, 3));
    assert_eq!(core.mix, [10, 15, 5, 0]);
    let files: Vec<(&str, usize, usize, [usize; 4])> = core
        .files
        .iter()
        .map(|f| (f.path.as_str(), f.items, f.lines, f.mix))
        .collect();
    assert_eq!(
        files,
        [
            ("src/graph.rs", 15, 150, [0, 15, 0, 0]),
            ("src/lib.rs", 10, 100, [10, 0, 0, 0]),
            ("src/model.rs", 5, 50, [0, 0, 5, 0]),
        ]
    );
    let lone = part(&cube, "crate:a/lone");
    assert_eq!((lone.items, lone.lines, lone.files.len()), (0, 0, 0));
}

#[test]
fn a_file_takes_the_kind_it_has_most_of() {
    let file = |mix| File {
        path: "src/lib.rs".into(),
        items: 0,
        lines: 0,
        mix,
    };
    assert_eq!(file([1, 3, 0, 0]).most(), Some(1));
    assert_eq!(file([0, 0, 0, 2]).most(), Some(3));
    // A tie goes to the kind named first.
    assert_eq!(file([2, 0, 2, 0]).most(), Some(0));
    assert_eq!(file([0; 4]).most(), None);
}

#[test]
fn a_block_is_cut_into_its_files_largest_first() {
    let cube = Cube::build(&graph());
    let i = cube
        .parts
        .iter()
        .position(|p| p.id.0 == "crate:a/core")
        .unwrap();
    let core = &cube.parts[i];
    let block = &cube.layout(Size::Items, Group::Repo).blocks[i];
    let cut = core.cut(Size::Items, block);
    let order: Vec<usize> = cut.iter().map(|c| c.0).collect();
    assert_eq!(order, [0, 1, 2], "graph.rs, lib.rs, model.rs");
    let area: f64 = cut.iter().map(|(_, r)| r.w * r.d).sum();
    assert!((area - block.side * block.side).abs() < 1e-9);
    let share = cut[0].1.w * cut[0].1.d / area;
    assert!((share - 0.5).abs() < 1e-9, "graph.rs holds 15 of 30 items");
    for (_, r) in &cut {
        assert!(r.x >= block.x - 1e-9 && r.x + r.w <= block.x + block.side + 1e-9);
        assert!(r.y >= block.y - 1e-9 && r.y + r.d <= block.y + block.side + 1e-9);
    }
    let lone = cube
        .parts
        .iter()
        .position(|p| p.id.0 == "crate:a/lone")
        .unwrap();
    let blocks = cube.layout(Size::Items, Group::Repo).blocks;
    assert!(cube.parts[lone].cut(Size::Items, &blocks[lone]).is_empty());
}

#[test]
fn roles_follow_who_uses_whom() {
    let cube = Cube::build(&graph());
    let role = |id| part(&cube, id).role;
    assert_eq!(role("crate:a/app"), Role::Entry);
    assert_eq!(role("crate:b/b-two"), Role::Entry);
    assert_eq!(role("crate:b/b-one"), Role::Worker);
    assert_eq!(role("crate:a/core"), Role::Foundation);
    assert_eq!(role("crate:a/kit"), Role::Contract);
    assert_eq!(role("crate:a/lone"), Role::Alone);
}

#[test]
fn reach_counts_direct_and_indirect_users() {
    let cube = Cube::build(&graph());
    let reach = |id| part(&cube, id).reach;
    assert_eq!(reach("crate:a/core"), 3);
    assert_eq!(reach("crate:a/kit"), 3);
    assert_eq!(reach("crate:b/b-one"), 1);
    assert_eq!(reach("crate:a/app"), 0);
}

#[test]
fn balance_is_the_distance_from_the_main_sequence() {
    let cube = Cube::build(&graph());
    let balance = |id| part(&cube, id).balance;
    // Uses only, no types: unstable and concrete, on the line.
    assert_eq!(balance("crate:a/app"), Some(0.0));
    // Used only, concrete: stable and concrete, as far from the line as can be.
    assert_eq!(balance("crate:a/core"), Some(1.0));
    // Used only, two traits to one struct: two thirds abstract.
    let near = |id, want: f64| {
        let got = balance(id).expect("has uses");
        assert!((got - want).abs() < EPS, "{id}: {got}");
    };
    near("crate:a/kit", 1.0 / 3.0);
    // Used by one, uses two, concrete.
    near("crate:b/b-one", 1.0 / 3.0);
    // No uses either way: no balance.
    assert_eq!(balance("crate:a/lone"), None);
}

#[test]
fn every_block_sits_inside_the_cube_apart_from_the_others() {
    let cube = Cube::build(&graph());
    for size in [Size::Items, Size::Lines] {
        for group in [Group::Repo, Group::Role] {
            let layout = cube.layout(size, group);
            assert_inside(&cube, &layout);
            assert_apart(&cube, &layout);
            assert_eq!(layout.walls[0], 0.0);
            assert!((layout.walls[layout.strips.len()] - SIDE).abs() < 1e-6);
        }
    }
}

#[test]
fn a_bigger_crate_gets_a_bigger_block_and_files_make_it_taller() {
    let cube = Cube::build(&graph());
    let at = |layout: &CubeLayout, id: &str| {
        let i = cube.parts.iter().position(|p| p.id.0 == id).expect(id);
        layout.blocks[i].clone()
    };
    for size in [Size::Items, Size::Lines] {
        let layout = cube.layout(size, Group::Repo);
        assert!(at(&layout, "crate:a/core").side > at(&layout, "crate:a/app").side);
        assert!(at(&layout, "crate:a/core").height > at(&layout, "crate:a/app").height);
        let tallest = layout.blocks.iter().map(|b| b.height).fold(0.0, f64::max);
        assert!((tallest - floor_gap() / 2.0).abs() < 1e-9);
    }
    // By lines, app (40) and kit (none) differ; by items, both are small.
    let lines = cube.layout(Size::Lines, Group::Repo);
    assert!(at(&lines, "crate:a/app").side > at(&lines, "crate:a/kit").side);
}

#[test]
fn strips_follow_the_grouping() {
    let cube = Cube::build(&graph());
    let by_repo = cube.layout(Size::Items, Group::Repo);
    assert_eq!(by_repo.strips, ["a", "b"]);
    let by_role = cube.layout(Size::Items, Group::Role);
    assert_eq!(
        by_role.strips,
        ["entry", "worker", "foundation", "contract", "alone"]
    );
    for (p, b) in cube.parts.iter().zip(&by_role.blocks) {
        assert_eq!(by_role.strips[b.strip], p.role.id());
    }
    let f = |s: &str| Fact::new(s, "cargo.layer", json!(0), "t", "t");
    let quiet = Graph::from_facts(&[f("crate:a/x"), f("crate:a/y")], &repos(&["a"]));
    let quiet = Cube::build(&quiet).layout(Size::Items, Group::Role);
    assert_eq!(quiet.strips, ["alone"]);
}

#[test]
fn an_empty_graph_gives_an_empty_cube() {
    let cube = Cube::build(&Graph::from_facts(&[], &repos(&["a"])));
    assert!(cube.repos.is_empty() && cube.parts.is_empty());
    let layout = cube.layout(Size::Lines, Group::Repo);
    assert!(layout.strips.is_empty() && layout.blocks.is_empty());
    assert_eq!(layout.walls, [0.0]);
}

#[test]
fn many_strips_and_crowded_floors_still_fit() {
    let names: Vec<String> = (0..40).map(|i| format!("r{i:02}")).collect();
    let mut facts = Vec::new();
    for n in &names {
        facts.push(Fact::new(
            &format!("crate:{n}/c"),
            "cargo.layer",
            json!(3),
            "t",
            "t",
        ));
    }
    for i in 0..300 {
        let id = format!("crate:r00/m{i:03}");
        facts.push(Fact::new(&id, "cargo.layer", json!(0), "t", "t"));
    }
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let cube = Cube::build(&Graph::from_facts(&facts, &repos(&refs)));
    assert_eq!(cube.parts.len(), 340);
    let layout = cube.layout(Size::Items, Group::Repo);
    assert_eq!(layout.strips.len(), 40);
    assert_inside(&cube, &layout);
    assert_apart(&cube, &layout);
}
