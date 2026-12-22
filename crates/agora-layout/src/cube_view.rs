//! The cube on the page: four views, each one linear projection, and where names fit.
//!
//! Page units are world units times [`UNIT`]. A name is drawn at a fixed screen size
//! ([`NAME_PX`]), so it fits its block only from some zoom on: the page shows it from there.
//! A name that a block drawn later would cover is held back while that block is shown.

use crate::cube::{Block, FLOORS, SIDE};

/// Page units per world unit.
pub const UNIT: f64 = 20.0;
/// A name's size on screen, in pixels, whatever the zoom.
pub const NAME_PX: f64 = 10.5;
/// A strip name's size on screen, in pixels, whatever the zoom.
pub const STRIP_PX: f64 = 15.0;
/// Room for callout names on each side of the cube, in world units.
pub const NAME_ROOM: f64 = 17.0;
/// Room above and below the cube, in world units.
const EDGE: f64 = 3.0;
/// The least distance between two callout names in one column, in page units: a name's
/// height at the still zoom, so names drawn that size never overlap.
pub const CALLOUT_GAP: f64 = 1.15 * NAME_PX / STILL_ZOOM;
/// How far x and y run sideways in the iso view: cos 30°.
const C30: f64 = 0.866;
/// How far x and y drop in the iso view.
const KD: f64 = 0.36;

/// Where the eye stands: the iso view, or one of three flat ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// From above and in front, at an angle: the whole cube.
    Iso,
    /// An elevation: the floors as lines, the strips side by side.
    Front,
    /// A section across the strips, seen from the side.
    Side,
    /// A plan, seen from above.
    Top,
}

impl View {
    /// Every view, in menu order.
    pub const ALL: [View; 4] = [View::Iso, View::Front, View::Side, View::Top];

    /// Its name in a view spec.
    pub fn id(self) -> &'static str {
        match self {
            View::Iso => "iso",
            View::Front => "front",
            View::Side => "side",
            View::Top => "top",
        }
    }

    /// Where one unit of x, of y and of z goes on the page: [x.0, x.1, y.0, y.1, z.0, z.1].
    pub fn axes(self) -> [f64; 6] {
        match self {
            View::Iso => [C30, KD, -C30, KD, 0.0, -1.0],
            View::Front => [1.0, 0.0, 0.0, 0.0, 0.0, -1.0],
            View::Side => [0.0, 0.0, -1.0, 0.0, 0.0, -1.0],
            View::Top => [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        }
    }
}

/// A point on the page.
pub type Point = (f64, f64);

/// One view of the cube on a page: the cube's eight corners, with room around, set its size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projection {
    /// The view.
    pub view: View,
    /// The page's width.
    pub width: f64,
    /// The page's height.
    pub height: f64,
    /// The cube's projected left and right edges, before the shift onto the page.
    left: f64,
    right: f64,
    /// The shift onto the page, in world units.
    ox: f64,
    oy: f64,
}

impl Projection {
    /// The view on a page with room for callout names on both sides.
    pub fn new(view: View) -> Projection {
        let flat = flat(view);
        let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for k in 0..8 {
            let at = |bit: usize| if k & bit > 0 { SIDE } else { 0.0 };
            let (a, b) = flat(at(1), at(2), at(4));
            (x0, x1, y0, y1) = (x0.min(a), x1.max(a), y0.min(b), y1.max(b));
        }
        Projection {
            view,
            width: (x1 - x0 + 2.0 * NAME_ROOM) * UNIT,
            height: (y1 - y0 + 2.0 * EDGE) * UNIT,
            left: x0,
            right: x1,
            ox: NAME_ROOM - x0,
            oy: EDGE - y0,
        }
    }

    /// The page box around the cube alone, without the callouts' room: x, y, width, height.
    pub fn cube_box(&self) -> [f64; 4] {
        let x = (self.ox + self.left - EDGE) * UNIT;
        [
            x,
            0.0,
            (self.right - self.left + 2.0 * EDGE) * UNIT,
            self.height,
        ]
    }

    /// Where a point of the cube lands on the page.
    pub fn at(&self, x: f64, y: f64, z: f64) -> Point {
        let (a, b) = flat(self.view)(x, y, z);
        ((self.ox + a) * UNIT, (self.oy + b) * UNIT)
    }

    /// The block's outline: the convex hull of its eight corners, counter-clockwise.
    pub fn outline(&self, b: &Block) -> Vec<Point> {
        let corner = |k: usize| {
            let d = |bit: usize, len: f64| if k & bit > 0 { len } else { 0.0 };
            self.at(b.x + d(1, b.side), b.y + d(2, b.side), b.z + d(4, b.height))
        };
        hull((0..8).map(corner).collect())
    }

    /// Where the block's name sits: the lid's centre, or the facing side's centre in an elevation.
    pub fn anchor(&self, b: &Block) -> Point {
        let half = b.side / 2.0;
        match self.view {
            View::Iso | View::Top => self.at(b.x + half, b.y + half, b.z + b.height),
            View::Front => self.at(b.x + half, b.y + b.side, b.z + b.height / 2.0),
            View::Side => self.at(b.x + b.side, b.y + half, b.z + b.height / 2.0),
        }
    }

    /// How far back the block stands: on one floor, blocks are drawn far first.
    fn depth(&self, b: &Block) -> f64 {
        match self.view {
            View::Iso => b.x + b.y,
            View::Front => b.y,
            View::Side => b.x,
            View::Top => 0.0,
        }
    }

    /// The zoom (screen pixels per page unit) from which a name of `chars` characters fits on
    /// the block's named face: the lid in iso and plan, the facing side in the elevations.
    pub fn name_zoom(&self, chars: usize, b: &Block) -> f64 {
        let (w, t) = name_box(chars);
        let (side, height) = (b.side * UNIT, b.height * UNIT);
        match self.view {
            // The largest box inside the lid's rhombus: w / width + t / height <= 1.
            View::Iso => w / (2.0 * C30 * side) + t / (2.0 * KD * side),
            View::Top => (w / (0.92 * side)).max(t / (0.92 * side)),
            View::Front | View::Side => (w / (0.92 * side)).max(t / (0.92 * height)),
        }
    }

    /// The order to draw blocks in: floor by floor, far first, then by index.
    pub fn draw_order(&self, blocks: &[Block]) -> Vec<usize> {
        let mut order: Vec<usize> = (0..blocks.len()).collect();
        order.sort_by(|&a, &b| {
            let (p, q) = (&blocks[a], &blocks[b]);
            p.floor
                .cmp(&q.floor)
                .then(self.depth(p).total_cmp(&self.depth(q)))
                .then(a.cmp(&b))
        });
        order
    }

    /// Each block's name: the zoom from which it fits, and the floor and strip of every block
    /// drawn later that covers it there. `chars` is each name's length in characters.
    pub fn names(&self, blocks: &[Block], chars: &[usize]) -> Vec<Name> {
        let order = self.draw_order(blocks);
        let outlines: Vec<Vec<Point>> = blocks.iter().map(|b| self.outline(b)).collect();
        let mut names: Vec<Name> = blocks
            .iter()
            .zip(chars)
            .map(|(b, &n)| Name {
                zoom: self.name_zoom(n, b),
                covers: Vec::new(),
            })
            .collect();
        for (r, &i) in order.iter().enumerate() {
            let (cx, cy) = self.anchor(&blocks[i]);
            let zoom = names[i].zoom;
            let (w, t) = name_box(chars[i]);
            let (half, up) = (w / zoom / 2.0, t / 2.0 / zoom);
            let corners: Vec<Point> = [-half, 0.0, half]
                .iter()
                .flat_map(|&dx| [-up, up].map(|dy| (cx + dx, cy + dy)))
                .collect();
            for &j in &order[r + 1..] {
                let key = (blocks[j].floor, blocks[j].strip);
                if !names[i].covers.contains(&key)
                    && corners.iter().any(|&q| inside(&outlines[j], q))
                {
                    names[i].covers.push(key);
                }
            }
        }
        names
    }
}

/// A block's name beside the cube, joined to the block by a leader.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Callout {
    /// The block it names.
    pub block: usize,
    /// Where the leader starts: the block's name anchor.
    pub from: Point,
    /// Where the leader ends, by the name.
    pub to: Point,
    /// Where the name stands: its baseline's end in the left column, its start in the right.
    pub name: Point,
    /// Whether it stands in the left column.
    pub left: bool,
}

impl Projection {
    /// Every block's name in two columns beside the cube: a block left of the centre names to
    /// the left. Each column runs in the order of its anchors' heights, no two names closer
    /// than [`CALLOUT_GAP`], so leaders never cross; the left column comes first.
    pub fn callouts(&self, blocks: &[Block]) -> Vec<Callout> {
        let mid = (self.ox + (self.left + self.right) / 2.0) * UNIT;
        let columns = [
            // The left column stands clear of the floor labels at the cube's left corner.
            ((self.ox + self.left) * UNIT - 70.0, 4.0, true),
            ((self.ox + self.right) * UNIT + 26.0, -4.0, false),
        ];
        let mut out = Vec::with_capacity(blocks.len());
        for (x, lead, left) in columns {
            let mut mine: Vec<(Point, usize)> = blocks
                .iter()
                .enumerate()
                .map(|(i, b)| (self.anchor(b), i))
                .filter(|&((ax, _), _)| (ax < mid) == left)
                .collect();
            mine.sort_by(|a, b| a.0.1.total_cmp(&b.0.1).then(a.1.cmp(&b.1)));
            let mut last = f64::MIN;
            for (from, block) in mine {
                let y = from.1.max(last + CALLOUT_GAP);
                last = y;
                out.push(Callout {
                    block,
                    from,
                    to: (x + lead, y - 3.0),
                    name: (x, y),
                    left,
                });
            }
        }
        out
    }

    /// The page box that holds the cube and its callouts: x, y, width, height.
    pub fn callout_box(&self, calls: &[Callout]) -> [f64; 4] {
        let low = calls
            .iter()
            .map(|c| c.name.1 + 20.0)
            .fold(self.height, f64::max);
        [0.0, 0.0, self.width, low]
    }

    /// Where each wall meets each floor line, at the near and the far side: the corners a
    /// section box picks from. Wall k, floor line l and side f (0 near, 1 far) sit at
    /// `(k * (FLOORS + 1) + l) * 2 + f`.
    pub fn section_grid(&self, walls: &[f64], gap: f64) -> Vec<Point> {
        let mut out = Vec::with_capacity(walls.len() * (usize::from(FLOORS) + 1) * 2);
        for &x in walls {
            for l in 0..=FLOORS {
                for y in [0.0, SIDE] {
                    out.push(self.at(x, y, f64::from(l) * gap));
                }
            }
        }
        out
    }
}

/// The zoom a still picture assumes: a page without a script cannot measure its window.
pub const STILL_ZOOM: f64 = 0.55;

/// Where a block's name shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Name {
    /// The zoom from which it fits.
    pub zoom: f64,
    /// The floor and strip of every block that covers it, in draw order.
    pub covers: Vec<(u8, usize)>,
}

impl Name {
    /// Whether the name shows in a still picture: it fits at [`STILL_ZOOM`] and no block
    /// covers it.
    pub fn shows_still(&self) -> bool {
        self.zoom <= STILL_ZOOM && self.covers.is_empty()
    }
}

/// A name's width and height on screen, in pixels.
fn name_box(chars: usize) -> (f64, f64) {
    (0.6 * NAME_PX * chars as f64 + 4.0, 1.15 * NAME_PX)
}

/// The zoom from which each strip's name clears the others; the first always shows. `at` is each
/// name's middle on the page, `chars` its length in characters. The name that can show earliest
/// is placed next, so a crowded edge keeps its two ends, then names spread between them.
pub fn strip_zooms(at: &[Point], chars: &[usize]) -> Vec<f64> {
    let mut zooms: Vec<Option<f64>> = vec![None; at.len()];
    let wait = |i: usize, zooms: &[Option<f64>]| {
        let clear = |j: usize| clear_zoom(at[i], chars[i], at[j], chars[j]);
        let placed = zooms.iter().enumerate();
        placed
            .filter_map(|(j, z)| Some(clear(j)).filter(|c| z.is_some_and(|z| z < *c)))
            .fold(0.0, f64::max)
    };
    for _ in at {
        let left = (0..at.len()).filter(|&i| zooms[i].is_none());
        let next = left
            .map(|i| (i, wait(i, &zooms)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, zoom)) = next {
            zooms[i] = Some(zoom);
        }
    }
    zooms.into_iter().map(Option::unwrap_or_default).collect()
}

/// The least zoom at which two strip names stand side by side or one above the other.
fn clear_zoom(p: Point, n: usize, q: Point, m: usize) -> f64 {
    let width = 0.6 * STRIP_PX * (n + m) as f64 / 2.0 + 4.0;
    let height = 0.85 * STRIP_PX;
    (width / (p.0 - q.0).abs()).min(height / (p.1 - q.1).abs())
}

fn flat(view: View) -> impl Fn(f64, f64, f64) -> Point {
    let a = view.axes();
    move |x, y, z| {
        (
            x * a[0] + y * a[2] + z * a[4],
            x * a[1] + y * a[3] + z * a[5],
        )
    }
}

/// The convex hull of points, counter-clockwise on the page (monotone chain).
pub fn hull(mut points: Vec<Point>) -> Vec<Point> {
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let cross =
        |o: Point, a: Point, b: Point| (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0);
    let mut h: Vec<Point> = Vec::new();
    for pass in 0..2 {
        let start = h.len();
        let mut add = |q: Point| {
            while h.len() >= start + 2 && cross(h[h.len() - 2], h[h.len() - 1], q) <= 0.0 {
                h.pop();
            }
            h.push(q);
        };
        if pass == 0 {
            points.iter().copied().for_each(&mut add);
        } else {
            points.iter().rev().copied().for_each(&mut add);
        }
        h.pop();
    }
    h
}

/// Whether a point lies inside a convex hull, not on its edge: a small tolerance keeps a
/// shared edge from counting.
pub fn inside(hull: &[Point], q: Point) -> bool {
    hull.len() >= 3
        && (0..hull.len()).all(|k| {
            let (a, b) = (hull[k], hull[(k + 1) % hull.len()]);
            (b.0 - a.0) * (q.1 - a.1) - (b.1 - a.1) * (q.0 - a.0) > 0.5
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(floor: u8, strip: usize, x: f64, y: f64, side: f64, height: f64) -> Block {
        let z = f64::from(floor) * crate::cube::floor_gap();
        Block {
            floor,
            strip,
            x,
            y,
            z,
            side,
            height,
        }
    }

    #[test]
    fn every_view_holds_the_cube_inside_its_page() {
        for view in View::ALL {
            let p = Projection::new(view);
            for k in 0..8 {
                let at = |bit: usize| if k & bit > 0 { SIDE } else { 0.0 };
                let (x, y) = p.at(at(1), at(2), at(4));
                assert!(
                    x >= 0.0 && x <= p.width && y >= 0.0 && y <= p.height,
                    "{view:?}"
                );
                let [bx, by, bw, bh] = p.cube_box();
                assert!(
                    x >= bx && x <= bx + bw && y >= by && y <= by + bh,
                    "{view:?}"
                );
            }
        }
    }

    #[test]
    fn each_view_moves_the_axes_its_own_way() {
        let iso = Projection::new(View::Iso);
        let (o, x) = (iso.at(0.0, 0.0, 0.0), iso.at(1.0, 0.0, 0.0));
        assert!(((x.0 - o.0) - C30 * UNIT).abs() < 1e-9 && ((x.1 - o.1) - KD * UNIT).abs() < 1e-9);
        let up = iso.at(0.0, 0.0, 1.0);
        assert_eq!((up.0, up.1 + UNIT), o);
        let top = Projection::new(View::Top);
        assert_eq!(top.at(3.0, 4.0, 0.0), top.at(3.0, 4.0, 5.0));
        let front = Projection::new(View::Front);
        assert_eq!(front.at(3.0, 0.0, 2.0), front.at(3.0, 9.0, 2.0));
        let side = Projection::new(View::Side);
        assert_eq!(side.at(0.0, 3.0, 2.0), side.at(9.0, 3.0, 2.0));
    }

    #[test]
    fn a_hull_keeps_the_outer_points_counter_clockwise() {
        let h = hull(vec![
            (0.0, 0.0),
            (10.0, 0.0),
            (5.0, 5.0),
            (10.0, 10.0),
            (0.0, 10.0),
        ]);
        assert_eq!(h.len(), 4);
        assert!(!h.contains(&(5.0, 5.0)));
        assert!(inside(&h, (5.0, 5.0)));
        assert!(!inside(&h, (20.0, 5.0)));
        assert!(!inside(&h, (5.0, 0.0)), "a point on the edge is not inside");
    }

    #[test]
    fn a_longer_name_needs_more_zoom_and_a_bigger_face_less() {
        let p = Projection::new(View::Iso);
        let b = block(0, 0, 1.0, 1.0, 4.0, 1.0);
        assert!(p.name_zoom(12, &b) > p.name_zoom(4, &b));
        let big = block(0, 0, 1.0, 1.0, 8.0, 1.0);
        assert!(p.name_zoom(12, &big) < p.name_zoom(12, &b));
        let front = Projection::new(View::Front);
        let tall = block(0, 0, 1.0, 1.0, 4.0, 2.5);
        assert!(front.name_zoom(4, &tall) < front.name_zoom(4, &b));
    }

    #[test]
    fn a_still_picture_shows_names_that_fit_and_are_not_covered() {
        let name = |zoom, covers: &[(u8, usize)]| Name {
            zoom,
            covers: covers.to_vec(),
        };
        assert!(name(STILL_ZOOM, &[]).shows_still());
        assert!(!name(STILL_ZOOM + 0.01, &[]).shows_still());
        assert!(!name(0.1, &[(2, 0)]).shows_still());
    }

    #[test]
    fn strip_names_never_meet_and_a_crowded_edge_keeps_its_ends() {
        // Five names of one length down an even slope: the ends, then the middle, then the rest.
        let at: Vec<Point> = (0..5)
            .map(|k| (100.0 * f64::from(k), 40.0 * f64::from(k)))
            .collect();
        let z = strip_zooms(&at, &[6; 5]);
        assert_eq!(z[0], 0.0);
        assert!((z[2] - 2.0 * z[4]).abs() < 1e-9, "{z:?}");
        assert!((z[1] - 2.0 * z[2]).abs() < 1e-9 && z[1] == z[3], "{z:?}");
        // Uneven names and steps, a flat edge too: whenever two show, they are clear.
        let chars = [11, 6, 6, 5, 21];
        for drop in [0.0, 0.42] {
            let at = [70.0, 211.0, 416.0, 621.0, 700.0].map(|x: f64| (x, drop * x));
            let z = strip_zooms(&at, &chars);
            for i in 0..5 {
                for j in 0..i {
                    let clear = clear_zoom(at[i], chars[i], at[j], chars[j]);
                    assert!(z[i].max(z[j]) >= clear, "{i} and {j}: {z:?}");
                }
            }
        }
    }

    #[test]
    fn blocks_are_drawn_floor_by_floor_far_first() {
        let blocks = [
            block(1, 0, 0.0, 0.0, 1.0, 1.0),
            block(0, 0, 5.0, 5.0, 1.0, 1.0),
            block(0, 0, 1.0, 1.0, 1.0, 1.0),
        ];
        assert_eq!(Projection::new(View::Iso).draw_order(&blocks), [2, 1, 0]);
        assert_eq!(Projection::new(View::Top).draw_order(&blocks), [1, 2, 0]);
    }

    #[test]
    fn a_name_waits_for_the_blocks_in_front_of_it() {
        // Two blocks on floor 2: the second stands in front of the first and hides its lid.
        let blocks = [
            block(2, 0, 5.0, 5.0, 2.0, 0.5),
            block(2, 1, 6.5, 6.5, 4.0, 2.5),
        ];
        let names = Projection::new(View::Iso).names(&blocks, &[6, 6]);
        assert_eq!(names[0].covers, [(2, 1)]);
        assert!(names[1].covers.is_empty());
        let apart = [
            block(2, 0, 1.0, 1.0, 2.0, 0.5),
            block(2, 1, 30.0, 1.0, 2.0, 0.5),
        ];
        let names = Projection::new(View::Iso).names(&apart, &[6, 6]);
        assert!(names.iter().all(|n| n.covers.is_empty()));
    }

    #[test]
    fn callouts_stand_in_two_columns_in_the_order_of_their_blocks() {
        let p = Projection::new(View::Iso);
        // A crowd: blocks on every floor, across the cube, many at about one height.
        let blocks: Vec<Block> = (0..20)
            .map(|i: u8| {
                let (x, y) = (f64::from(i % 5) * 8.0, f64::from(i / 5) * 8.0);
                block(i % 8, 0, x, y, 2.0, 0.5)
            })
            .collect();
        let calls = p.callouts(&blocks);
        let mut seen: Vec<usize> = calls.iter().map(|c| c.block).collect();
        seen.sort_unstable();
        assert_eq!(seen, (0..20).collect::<Vec<_>>());
        for left in [true, false] {
            let column: Vec<&Callout> = calls.iter().filter(|c| c.left == left).collect();
            assert!(!column.is_empty(), "left {left}");
            for w in column.windows(2) {
                assert!(w[1].name.1 - w[0].name.1 >= CALLOUT_GAP - 1e-9);
                assert!(w[1].from.1 >= w[0].from.1);
            }
            for c in &column {
                // A name sits beside its block, never above it.
                assert_eq!(c.name.0 < c.from.0, left);
                assert!(c.name.1 >= c.from.1 - 1e-9);
                assert_eq!(c.from, p.anchor(&blocks[c.block]));
            }
        }
        let [x, y, w, h] = p.callout_box(&calls);
        assert!(h >= p.height);
        for c in &calls {
            assert!(c.name.0 >= x && c.name.0 <= x + w && c.name.1 + 6.0 <= y + h);
        }
    }

    #[test]
    fn the_section_grid_projects_each_wall_at_each_floor_line() {
        let p = Projection::new(View::Front);
        let gap = crate::cube::floor_gap();
        let grid = p.section_grid(&[0.0, 10.0, SIDE], gap);
        let lines = usize::from(FLOORS) + 1;
        assert_eq!(grid.len(), 3 * lines * 2);
        // Wall k, floor line l, near (0) or far (1): (k * lines + l) * 2 + far.
        assert_eq!(grid[(lines + 3) * 2 + 1], p.at(10.0, SIDE, 3.0 * gap));
        assert_eq!(grid[0], p.at(0.0, 0.0, 0.0));
    }
}
