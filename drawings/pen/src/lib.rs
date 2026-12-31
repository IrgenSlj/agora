//! What every moving drawing shares: the camera, the lines of a path, and a box as its outline.

#![cfg_attr(not(test), warn(clippy::unwrap_used))]

mod eye;
mod frame;
pub use eye::{Block, Eye};
pub use frame::{Frame, reach};

/// A place in the drawing: right, forward, up.
pub type P3 = [f64; 3];
/// A place on the page.
pub type Pt = (f64, f64);

/// Page units in one unit of the drawing, at zoom 1.
const UNIT: f64 = 20.0;

/// Where the eye stands. Angles in degrees; parallel projection.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub yaw: f64,
    pub pitch: f64,
    pub zoom: f64,
    pub pan: Pt,
}

/// Sine and cosine of an angle in degrees, from + - * / alone, so every machine and the
/// browser give the same bits (the system's own sine differs in the last one).
pub fn sin_cos(deg: f64) -> (f64, f64) {
    let quarter = (deg / 90.0 + 0.5).floor();
    let x = (deg - quarter * 90.0) * (std::f64::consts::PI / 180.0);
    let q = x * x;
    // Taylor series on [-45°, 45°]: the next term is below 1e-16.
    let (mut s, mut c) = (0.0, 0.0);
    for k in (0..9).rev() {
        let k = f64::from(k);
        s = 1.0 - q / ((2.0 * k + 2.0) * (2.0 * k + 3.0)) * s;
        c = 1.0 - q / ((2.0 * k + 1.0) * (2.0 * k + 2.0)) * c;
    }
    let s = x * s;
    match (quarter as i64).rem_euclid(4) {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

/// A camera ready to project.
#[derive(Clone, Copy, Debug)]
pub struct Lens {
    /// Where one unit of x, y and z goes on the page, before the zoom.
    pub axes: [f64; 6],
    /// Towards the eye, on the ground.
    pub near: Pt,
    /// How much of a lid shows: 0 in an elevation, 1 in a plan.
    pub lid: f64,
    scale: f64,
    pan: Pt,
}

impl Camera {
    pub fn lens(&self) -> Lens {
        let (s, c) = sin_cos(self.yaw);
        let (sp, cp) = sin_cos(self.pitch.clamp(0.0, 90.0));
        Lens {
            axes: [c, s * sp, -s, c * sp, 0.0, -cp],
            near: (s, c),
            lid: sp,
            scale: self.zoom * UNIT,
            pan: self.pan,
        }
    }
}

impl Lens {
    pub fn at(&self, p: P3) -> Pt {
        let a = &self.axes;
        (
            (p[0] * a[0] + p[1] * a[2] + p[2] * a[4]) * self.scale + self.pan.0,
            (p[0] * a[1] + p[1] * a[3] + p[2] * a[5]) * self.scale + self.pan.1,
        )
    }

    /// Which way the eye looks from: the sign of each part says which face of a box is near.
    pub fn dir(&self) -> P3 {
        let rise = -self.axes[5];
        [self.near.0 * rise, self.near.1 * rise, self.lid]
    }
}

pub fn num(out: &mut String, v: f64) {
    let t = (v * 10.0 + 0.5).floor() as i32;
    if t < 0 {
        out.push('-');
    }
    let t = t.unsigned_abs();
    out.push_str(&(t / 10).to_string());
    if !t.is_multiple_of(10) {
        out.push('.');
        out.push((b'0' + (t % 10) as u8) as char);
    }
}

pub fn put(out: &mut String, op: char, p: Pt) {
    out.push(op);
    num(out, p.0);
    out.push(' ');
    num(out, p.1);
}

pub fn run(out: &mut String, points: &[Pt], close: bool) {
    for (k, &p) in points.iter().enumerate() {
        put(out, if k == 0 { 'M' } else { 'L' }, p);
    }
    if close {
        out.push('Z');
    }
}

/// The point `t` of the way along, and the way up to it.
pub fn along(way: &[P3], t: f64) -> (P3, Vec<P3>) {
    let far = |a: &P3, b: &P3| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
    let whole: f64 = way.windows(2).map(|w| far(&w[0], &w[1])).sum();
    let mut left = whole * t.clamp(0.0, 1.0);
    let mut gone = vec![way[0]];
    for w in way.windows(2) {
        let d = far(&w[0], &w[1]);
        if d >= left {
            let k = if d > 0.0 { left / d } else { 0.0 };
            let p = [0, 1, 2].map(|i| w[0][i] + (w[1][i] - w[0][i]) * k);
            gone.push(p);
            return (p, gone);
        }
        left -= d;
        gone.push(w[1]);
    }
    (way[way.len() - 1], gone)
}

/// The twelve edges of a box.
pub fn edges(lo: P3, hi: P3) -> Vec<(P3, P3)> {
    let mut out = Vec::new();
    for k in 0..3 {
        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
        for (u, v) in [
            (lo[i], lo[j]),
            (hi[i], lo[j]),
            (lo[i], hi[j]),
            (hi[i], hi[j]),
        ] {
            let (mut a, mut b) = ([0.0; 3], [0.0; 3]);
            (a[i], a[j], a[k]) = (u, v, lo[k]);
            (b[i], b[j], b[k]) = (u, v, hi[k]);
            out.push((a, b));
        }
    }
    out
}

/// A box as its outline alone: the edges between a side that is seen and one that is not. No line
/// crosses what the box holds.
pub fn outline(eye: &Lens, lo: P3, hi: P3) -> String {
    let dir = eye.dir();
    let near = [0, 1, 2].map(|k| if dir[k] >= 0.0 { hi[k] } else { lo[k] });
    let mut path = String::new();
    for (a, b) in edges(lo, hi) {
        if (0..3).filter(|&k| a[k] == b[k] && a[k] == near[k]).count() == 1 {
            run(&mut path, &[eye.at(a), eye.at(b)], false);
        }
    }
    path
}

/// The part number of a box of lines: windows stay out of it.
pub const BOX: u8 = 98;

/// The page a box covers, as upright strips: left, top, right, bottom.
pub fn strips(eye: &Lens, lo: P3, hi: P3) -> Vec<[f64; 4]> {
    const N: usize = 24;
    let lines: Vec<(Pt, Pt)> = edges(lo, hi)
        .into_iter()
        .map(|(a, b)| (eye.at(a), eye.at(b)))
        .collect();
    let (l, r) = lines.iter().fold((f64::MAX, f64::MIN), |m, (a, b)| {
        (m.0.min(a.0).min(b.0), m.1.max(a.0).max(b.0))
    });
    let wide = (r - l) / N as f64;
    let mut out: Vec<[f64; 4]> = (0..N)
        .map(|k| {
            [
                l + wide * k as f64,
                f64::MAX,
                l + wide * (k + 1) as f64,
                f64::MIN,
            ]
        })
        .collect();
    for (a, b) in lines {
        for n in 0..=2 * N {
            let t = n as f64 / (2 * N) as f64;
            let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            let s = &mut out[(((x - l) / wide) as usize).min(N - 1)];
            (s[1], s[3]) = (s[1].min(y), s[3].max(y));
        }
    }
    out.retain(|s| s[1] <= s[3]);
    out
}

/// One line of a list the page reads: a number and a box on the page.
pub fn spot(out: &mut String, part: u8, r: [f64; 4]) {
    out.push_str(&part.to_string());
    for v in r {
        out.push(' ');
        num(out, v);
    }
    out.push('\n');
}

/// The smallest box on the page that holds the points: left, top, right, bottom.
pub fn bounds(points: impl Iterator<Item = Pt>) -> [f64; 4] {
    points.fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |r, p| {
        [r[0].min(p.0), r[1].min(p.1), r[2].max(p.0), r[3].max(p.1)]
    })
}

/// The functions the page calls, the same for every drawing. The drawing's crate gives `plan(text, k,
/// story)`, and in `draw` the functions `draw`, `reach` and `spots`.
#[macro_export]
macro_rules! page {
    () => {
        use std::cell::RefCell;

        thread_local! {
            static OUT: RefCell<String> = const { RefCell::new(String::new()) };
            static TEXT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
            static PLAN: RefCell<Option<plan::Plan>> = const { RefCell::new(None) };
        }

        fn say(s: String) -> u32 {
            let n = s.len() as u32;
            OUT.set(s);
            n
        }

        /// Room for a plan file of `n` bytes; write it there, then call `begin`.
        #[cfg_attr(target_family = "wasm", unsafe(no_mangle))]
        pub extern "C" fn room(n: u32) -> *mut u8 {
            TEXT.with_borrow_mut(|t| {
                *t = vec![b' '; n as usize];
                t.as_mut_ptr()
            })
        }

        /// Opens the plan file in the room as drawing `k`, with one of its stories; gives its number of steps.
        #[cfg_attr(target_family = "wasm", unsafe(no_mangle))]
        pub extern "C" fn begin(k: u32, story: u32) -> u32 {
            let p = TEXT.with_borrow(|t| plan::plan(&String::from_utf8_lossy(t), k, story));
            let n = p.legs.len() as u32;
            PLAN.set(Some(p));
            n
        }

        /// Side `k` of the drawing's reach on the page at zoom 1: left, top, right, bottom.
        #[cfg_attr(target_family = "wasm", unsafe(no_mangle))]
        pub extern "C" fn side(yaw: f64, pitch: f64, k: u32) -> f64 {
            PLAN.with_borrow(|p| p.as_ref().map_or(0.0, |p| draw::reach(p, yaw, pitch)[(k % 4) as usize]))
        }

        /// Draws one frame, as SVG (`whole`) or as a patch; gives its length. Read it at `text`.
        #[cfg_attr(target_family = "wasm", unsafe(no_mangle))]
        #[allow(clippy::too_many_arguments)]
        pub extern "C" fn paint(yaw: f64, pitch: f64, zoom: f64, x: f64, y: f64, step: u32, t: f64, beat: f64, whole: u32) -> u32 {
            PLAN.with_borrow(|p| {
                let Some(p) = p else { return 0 };
                let step = (step as usize).min(p.legs.len() - 1);
                let f = draw::draw(p, &$crate::Camera { yaw, pitch, zoom, pan: (x, y) }, &draw::Now { step, t, beat });
                say(if whole > 0 { f.svg(draw::texts(p)) } else { f.patch() })
            })
        }

        /// Where the machines, the package, the belts and the boxes are on the page at the end of a
        /// step; gives the length of the list. Read it at `text`.
        #[cfg_attr(target_family = "wasm", unsafe(no_mangle))]
        pub extern "C" fn spots(yaw: f64, pitch: f64, zoom: f64, x: f64, y: f64, step: u32) -> u32 {
            PLAN.with_borrow(|p| p.as_ref().map_or(0, |p| say(draw::spots(p, &$crate::Camera { yaw, pitch, zoom, pan: (x, y) }, (step as usize).min(p.legs.len() - 1)))))
        }

        #[cfg_attr(target_family = "wasm", unsafe(no_mangle))]
        pub extern "C" fn text() -> *const u8 {
            OUT.with_borrow(|s| s.as_ptr())
        }

        /// One step as a picture that stands alone in a page that has the pens: `wide` by `high`,
        /// turned and tilted, with what it shows as its title and its text.
        pub fn still(text: &str, (k, story, step): (u32, u32, usize), (yaw, pitch): (f64, f64), (title, says): (&str, &str)) -> String {
            let p = plan::plan(text, k, story);
            let [l, a, r, b] = draw::reach(&p, yaw, pitch);
            let zoom = (1240.0 / (r - l)).min(660.0 / (b - a));
            let pan = (700.0 - (l + r) / 2.0 * zoom, 370.0 - (a + b) / 2.0 * zoom);
            let f = draw::draw(&p, &$crate::Camera { yaw, pitch, zoom, pan }, &draw::Now { step, t: 1.0, beat: 1.0 });
            format!("<svg class=\"still\" viewBox=\"0 0 1400 740\" role=\"img\"><title>{title}</title><desc>{says}</desc>\n{}</svg>\n", f.svg(draw::texts(&p)))
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Six edges make the outline from a corner, and none of them meets the corner nearest the eye
    /// or the one furthest from it.
    #[test]
    fn an_outline_leaves_out_the_lines_inside() {
        for yaw in [20.0, 110.0, 200.0, 290.0] {
            let eye = Camera {
                yaw,
                pitch: 28.0,
                zoom: 1.0,
                pan: (0.0, 0.0),
            }
            .lens();
            let path = outline(&eye, [0.0; 3], [10.0; 3]);
            assert_eq!(path.matches('M').count(), 6);
            let dir = eye.dir();
            for near in [true, false] {
                let mut corner = String::new();
                put(
                    &mut corner,
                    'M',
                    eye.at([0, 1, 2].map(|k| if (dir[k] >= 0.0) == near { 10.0 } else { 0.0 })),
                );
                assert!(
                    !path.contains(&corner[1..]),
                    "yaw {yaw}: {corner} in {path}"
                );
            }
        }
    }

    #[test]
    fn strips_cover_the_box_from_side_to_side() {
        let eye = Camera {
            yaw: 30.0,
            pitch: 28.0,
            zoom: 1.0,
            pan: (0.0, 0.0),
        }
        .lens();
        let all = strips(&eye, [0.0; 3], [10.0; 3]);
        assert_eq!(all.len(), 24);
        assert!(all.iter().all(|s| s[3] > s[1]));
    }
}
