//! The cube: every crate on a layer is a block on that layer's floor, inside its strip.
//!
//! Lengths are world units. The cube's side is [`SIDE`]; floors 0 to 7 sit [`floor_gap`] apart.
//! A strip is a repository, or a role, and runs the full depth of the cube. On each floor a
//! strip packs its blocks in columns, largest first. The scale is the largest at which every
//! strip still fits side by side, so blocks keep their proportions and fill the cube. A block's
//! footprint follows its size (items or lines), its height its number of files. Its lid and
//! sides are cut into its files, each cell sized the same way.

use crate::treemap::{Rect, squarify};
use agora_graph::Graph;
use agora_model::{Node, NodeId, Value};
use std::collections::{BTreeMap, BTreeSet};

/// The side of the cube.
pub const SIDE: f64 = 40.0;
/// The floors, one per layer: 0 to 7.
pub const FLOORS: u8 = 8;
/// Room kept free inside each strip, on both sides.
const MARGIN: f64 = 0.6;
/// Room between two blocks.
const PAD: f64 = 0.45;

/// The height between two floors.
pub fn floor_gap() -> f64 {
    SIDE / f64::from(FLOORS)
}

/// What sets a block's footprint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// The number of items: types, functions, constants, traits.
    Items,
    /// The number of source lines.
    Lines,
}

impl Size {
    /// Every size, in menu order.
    pub const ALL: [Size; 2] = [Size::Items, Size::Lines];

    /// Its name in a view spec.
    pub fn id(self) -> &'static str {
        match self {
            Size::Items => "items",
            Size::Lines => "lines",
        }
    }
}

/// What a strip gathers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// One strip per repository.
    Repo,
    /// One strip per role.
    Role,
}

impl Group {
    /// Every grouping, in menu order.
    pub const ALL: [Group; 2] = [Group::Repo, Group::Role];

    /// Its name in a view spec.
    pub fn id(self) -> &'static str {
        match self {
            Group::Repo => "repo",
            Group::Role => "role",
        }
    }
}

/// A crate's place among the uses, from who uses whom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    /// Nothing uses it: a program, a host, a test bench.
    Entry,
    /// Used, but leans on more than leans on it.
    Worker,
    /// More crates lean on it than it leans on.
    Foundation,
    /// A foundation whose types are largely traits.
    Contract,
    /// No uses either way.
    Alone,
}

impl Role {
    /// Every role, in strip order.
    pub const ALL: [Role; 5] = [
        Role::Entry,
        Role::Worker,
        Role::Foundation,
        Role::Contract,
        Role::Alone,
    ];

    /// Its name.
    pub fn id(self) -> &'static str {
        match self {
            Role::Entry => "entry",
            Role::Worker => "worker",
            Role::Foundation => "foundation",
            Role::Contract => "contract",
            Role::Alone => "alone",
        }
    }

    /// What it means, in one line.
    pub fn meaning(self) -> &'static str {
        match self {
            Role::Entry => "nothing uses it: a program, a host, a test bench",
            Role::Worker => "used, but leans on more than leans on it",
            Role::Foundation => "more crates lean on it than it leans on",
            Role::Contract => "a foundation whose types are largely traits",
            Role::Alone => "no uses either way",
        }
    }

    /// From how many crates use it, how many it uses, and its share of traits.
    fn of(used_by: usize, uses: usize, traits: f64) -> Role {
        if used_by + uses == 0 {
            Role::Alone
        } else if used_by == 0 {
            Role::Entry
        } else if uses as f64 / (used_by + uses) as f64 >= 0.5 {
            Role::Worker
        } else if traits >= 0.06 {
            Role::Contract
        } else {
            Role::Foundation
        }
    }
}

/// The distance from the main sequence: abstractness (the share of traits among types and
/// traits) plus instability (the share of uses among uses and users), less one, made positive.
fn balance(users: usize, uses: usize, abstractness: f64) -> Option<f64> {
    let all = users + uses;
    (all > 0).then(|| (abstractness + uses as f64 / all as f64 - 1.0).abs())
}

/// The item kinds the cube counts: types, functions, constants, traits.
pub const MIX: [&str; 4] = ["types", "functions", "constants", "traits"];

fn mix_index(kind: &str) -> Option<usize> {
    match kind {
        "struct" | "enum" | "type" => Some(0),
        "fn" | "method" => Some(1),
        "const" | "static" => Some(2),
        "trait" => Some(3),
        _ => None,
    }
}

/// One file of a part: the items it declares.
#[derive(Clone, Debug, PartialEq)]
pub struct File {
    /// Its path inside the crate.
    pub path: String,
    /// How many items it declares.
    pub items: usize,
    /// The line of its last item: about its length.
    pub lines: usize,
    /// Its items by kind, as [`MIX`] names them.
    pub mix: [usize; 4],
}

impl File {
    /// The kind it has most of, as an index into [`MIX`]; a tie goes to the kind named first.
    /// None when it has none of them.
    pub fn most(&self) -> Option<usize> {
        let (kind, &n) = self.mix.iter().enumerate().rev().max_by_key(|&(_, n)| n)?;
        (n > 0).then_some(kind)
    }

    fn size(&self, size: Size) -> f64 {
        let n = match size {
            Size::Items => self.items,
            Size::Lines => self.lines,
        };
        n.max(1) as f64
    }
}

/// What the cube knows about one crate on a floor.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// The crate.
    pub id: NodeId,
    /// Its layer.
    pub floor: u8,
    /// Its repository: an index into [`Cube::repos`].
    pub repo: usize,
    /// How many items it declares.
    pub items: usize,
    /// How many source lines it has.
    pub lines: usize,
    /// The files that declare its items, by path.
    pub files: Vec<File>,
    /// Its items by kind, as [`MIX`] names them.
    pub mix: [usize; 4],
    /// Its role.
    pub role: Role,
    /// How many crates depend on it, directly or not.
    pub reach: usize,
    /// How far it sits from the balance of abstract and stable: 0 on the line, 1 at the
    /// farthest corner. None when it has no uses either way.
    pub balance: Option<f64>,
}

impl Part {
    fn size(&self, size: Size) -> f64 {
        let n = match size {
            Size::Items => self.items,
            Size::Lines => self.lines,
        };
        n.max(1) as f64
    }

    /// The block's footprint cut into its files, largest first: each file's index in
    /// [`Part::files`] and its cell.
    pub fn cut(&self, size: Size, block: &Block) -> Vec<(usize, Rect)> {
        let mut order: Vec<usize> = (0..self.files.len()).collect();
        order.sort_by(|&a, &b| {
            let (fa, fb) = (&self.files[a], &self.files[b]);
            fb.size(size)
                .total_cmp(&fa.size(size))
                .then_with(|| fa.path.cmp(&fb.path))
        });
        let sizes: Vec<f64> = order.iter().map(|&i| self.files[i].size(size)).collect();
        let face = Rect {
            x: block.x,
            y: block.y,
            w: block.side,
            d: block.side,
        };
        order.into_iter().zip(squarify(&sizes, face)).collect()
    }
}

/// The crates of a graph, ready to place.
#[derive(Clone, Debug, PartialEq)]
pub struct Cube {
    /// Repositories with at least one part, in configuration order.
    pub repos: Vec<String>,
    /// Every crate with a layer from 0 to 7, ordered by repository, then name.
    pub parts: Vec<Part>,
    /// Crates without such a layer: listed, not placed.
    pub off_floor: Vec<NodeId>,
}

/// One placed block. Its corner nearest the origin is (`x`, `y`, `z`).
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// Its floor: the layer.
    pub floor: u8,
    /// The strip it stands in.
    pub strip: usize,
    /// Across the strips.
    pub x: f64,
    /// Along the strip.
    pub y: f64,
    /// Up: its floor's height.
    pub z: f64,
    /// Its footprint is a square of this side.
    pub side: f64,
    /// Its height.
    pub height: f64,
}

/// The cube for one size and one grouping.
#[derive(Clone, Debug, PartialEq)]
pub struct CubeLayout {
    /// Strip names, in order.
    pub strips: Vec<String>,
    /// Where strips meet, from 0 to [`SIDE`]: one more than the strips.
    pub walls: Vec<f64>,
    /// One block per part, in the same order.
    pub blocks: Vec<Block>,
}

fn items(node: &Node) -> &[Value] {
    node.attrs
        .get("rust.items")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

impl Cube {
    /// The parts of every crate on a floor, with their roles and reach.
    pub fn build(graph: &Graph) -> Cube {
        let mut repos = Vec::new();
        let mut parts = Vec::new();
        let mut off_floor = Vec::new();
        for repo in graph.repos() {
            let mut any = false;
            for node in graph.crates_in(&repo.name) {
                let Some(floor) = node.layer.filter(|&l| l < FLOORS) else {
                    off_floor.push(node.id.clone());
                    continue;
                };
                any = true;
                let mut mix = [0; 4];
                let mut files: BTreeMap<&str, File> = BTreeMap::new();
                for item in items(node) {
                    let field = |k: &str| item.get(k).and_then(Value::as_str);
                    let kind = field("kind").and_then(mix_index);
                    if let Some(k) = kind {
                        mix[k] += 1;
                    }
                    let Some(path) = field("path") else { continue };
                    let file = files.entry(path).or_insert_with(|| File {
                        path: path.to_string(),
                        items: 0,
                        lines: 0,
                        mix: [0; 4],
                    });
                    file.items += 1;
                    let line = item.get("line").and_then(Value::as_u64).unwrap_or(0);
                    file.lines = file.lines.max(line as usize);
                    if let Some(k) = kind {
                        file.mix[k] += 1;
                    }
                }
                let lines = node.attrs.get("rust.lines").and_then(Value::as_u64);
                let crates = |ids: Vec<&NodeId>| -> BTreeSet<NodeId> {
                    ids.into_iter()
                        .filter(|id| id.is_crate() && **id != node.id)
                        .cloned()
                        .collect()
                };
                let (users, used) = (
                    crates(graph.used_by(&node.id)),
                    crates(graph.uses(&node.id)),
                );
                let (traits, types) = (mix[3] as f64, mix[0] as f64);
                let share = if traits + types > 0.0 {
                    traits / (traits + types)
                } else {
                    0.0
                };
                parts.push(Part {
                    id: node.id.clone(),
                    floor,
                    repo: repos.len(),
                    items: items(node).len(),
                    lines: lines.map_or(0, |l| l as usize),
                    files: files.into_values().collect(),
                    mix,
                    role: Role::of(users.len(), used.len(), share),
                    reach: reach(graph, &node.id),
                    balance: balance(users.len(), used.len(), share),
                });
            }
            if any {
                repos.push(repo.name.clone());
            }
        }
        Cube {
            repos,
            parts,
            off_floor,
        }
    }

    /// Places every part: its strip, its footprint and its height.
    pub fn layout(&self, size: Size, group: Group) -> CubeLayout {
        let strips: Vec<String> = match group {
            Group::Repo => self.repos.clone(),
            Group::Role => Role::ALL
                .iter()
                .filter(|r| self.parts.iter().any(|p| p.role == **r))
                .map(|r| r.id().to_string())
                .collect(),
        };
        let strip_of = |p: &Part| match group {
            Group::Repo => p.repo,
            Group::Role => strips.iter().position(|s| s == p.role.id()).unwrap_or(0),
        };
        let most = self.parts.iter().map(|p| p.size(size)).fold(1.0, f64::max);
        let unit: Vec<f64> = self
            .parts
            .iter()
            .map(|p| (p.size(size) / most).sqrt().max(0.1))
            .collect();
        let mut order: Vec<usize> = (0..self.parts.len()).collect();
        order.sort_by(|&a, &b| {
            unit[b]
                .total_cmp(&unit[a])
                .then_with(|| self.parts[a].id.cmp(&self.parts[b].id))
        });
        let cells: Vec<(usize, u8)> = self.parts.iter().map(|p| (strip_of(p), p.floor)).collect();
        let packing =
            |scale: f64, spacing: f64| pack(&order, &unit, &cells, strips.len(), scale, spacing);
        // Spacing and the smallest scale shrink together only when nothing fits at the smallest
        // scale; both reach zero in the end, where everything fits.
        let (mut spacing, mut least) = (1.0, MIN_SCALE);
        let fits = loop {
            if let Some(p) = packing(least, spacing) {
                break p;
            }
            spacing /= 2.0;
            least /= 2.0;
        };
        // The largest scale that fits, by halving the gap between one that fits and one that
        // does not.
        let (mut lo, mut packed, mut hi) = (least, fits, SIDE);
        for _ in 0..40 {
            let mid = (lo + hi) / 2.0;
            match packing(mid, spacing) {
                Some(p) => (lo, packed) = (mid, p),
                None => hi = mid,
            }
        }
        let margin = MARGIN * spacing;
        let used: f64 = packed.need.iter().map(|w| w + 2.0 * margin).sum();
        let extra = (SIDE - used) / strips.len().max(1) as f64;
        let mut walls = vec![0.0];
        for w in &packed.need {
            walls.push(walls[walls.len() - 1] + w + 2.0 * margin + extra);
        }
        let raw: Vec<f64> = self
            .parts
            .iter()
            .map(|p| 0.3 + (p.files.len() as f64).sqrt() * 0.32)
            .collect();
        let tallest = raw.iter().copied().fold(0.1, f64::max);
        let blocks = self
            .parts
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let s = cells[i].0;
                let (cw, cd) = packed.cell[&cells[i]];
                let (lx, ly) = packed.local[i];
                Block {
                    floor: p.floor,
                    strip: s,
                    x: walls[s] + (walls[s + 1] - walls[s] - cw) / 2.0 + lx,
                    y: (SIDE - cd) / 2.0 + ly,
                    z: f64::from(p.floor) * floor_gap(),
                    side: unit[i] * lo,
                    height: raw[i] * 0.5 * floor_gap() / tallest,
                }
            })
            .collect();
        CubeLayout {
            strips,
            walls,
            blocks,
        }
    }
}

/// The smallest scale tried: a block of the largest size is this wide.
const MIN_SCALE: f64 = 0.05;

/// Each block's corner inside its cell, each strip's width, each cell's width and depth.
struct Packed {
    local: Vec<(f64, f64)>,
    need: Vec<f64>,
    cell: BTreeMap<(usize, u8), (f64, f64)>,
}

/// Packs every cell (strip, floor) in columns along the strip, blocks in `order`; `None` when
/// a block or the strips side by side would not fit the cube.
fn pack(
    order: &[usize],
    unit: &[f64],
    cells: &[(usize, u8)],
    strips: usize,
    scale: f64,
    spacing: f64,
) -> Option<Packed> {
    let (margin, pad) = (MARGIN * spacing, PAD * spacing);
    let room = SIDE - 2.0 * margin;
    let mut local = vec![(0.0, 0.0); unit.len()];
    let mut need = vec![0.0_f64; strips];
    let mut cell: BTreeMap<(usize, u8), (f64, f64)> = BTreeMap::new();
    // Per cell: the column's x, the next block's y, the column's width.
    let mut at: BTreeMap<(usize, u8), (f64, f64, f64)> = BTreeMap::new();
    for &i in order {
        let side = unit[i] * scale;
        if side > room {
            return None;
        }
        let key = cells[i];
        let c = at.entry(key).or_insert((0.0, 0.0, 0.0));
        if c.1 > 0.0 && c.1 + side > room {
            *c = (c.0 + c.2 + pad, 0.0, 0.0);
        }
        local[i] = (c.0, c.1);
        c.1 += side + pad;
        c.2 = c.2.max(side);
        let (w, d) = cell.entry(key).or_insert((0.0, 0.0));
        *w = w.max(c.0 + c.2);
        *d = d.max(c.1 - pad);
        need[key.0] = need[key.0].max(*w);
    }
    let width: f64 = need.iter().map(|w| w + 2.0 * margin).sum();
    (width <= SIDE).then_some(Packed { local, need, cell })
}

/// How many crates depend on `id`, directly or through others.
fn reach(graph: &Graph, id: &NodeId) -> usize {
    let mut seen: BTreeSet<&NodeId> = BTreeSet::new();
    let mut todo = vec![id];
    while let Some(x) = todo.pop() {
        for user in graph.used_by(x) {
            if user.is_crate() && user != id && seen.insert(user) {
                todo.push(user);
            }
        }
    }
    seen.len()
}

#[cfg(test)]
#[path = "cube_tests.rs"]
mod tests;
