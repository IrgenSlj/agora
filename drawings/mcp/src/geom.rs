//! Solids (boxes and prisms), how they face the eye, and the order to draw them in.
use pen::Lens;
pub use pen::P3;

/// A flat mark on one face of a solid: planks, a scale, a line of text, a wheel.
#[derive(Clone)]
pub struct Mark {
    pub normal: P3,
    pub strokes: Vec<Vec<P3>>,
    /// An area, not lines.
    pub shut: bool,
    pub class: &'static str,
    /// What it turns about, and how far while its machine works.
    pub hub: P3,
    pub spin: f64,
}

/// Points round a circle; with teeth, the outline of a gear.
pub fn round(r: f64, teeth: u8, turn: f64) -> Vec<(f64, f64)> {
    let on = |r: f64, deg: f64| {
        let (s, c) = pen::sin_cos(deg);
        (r * c, r * s)
    };
    if teeth == 0 {
        return (0..=24).map(|k| on(r, 15.0 * f64::from(k))).collect();
    }
    let (n, deep) = (f64::from(teeth), 0.42);
    (0..teeth)
        .flat_map(|k| {
            [(0.0, -deep), (0.42, -deep), (0.55, deep), (0.87, deep)]
                .map(|(at, far)| on(r + far, 360.0 * (f64::from(k) + at) / n + turn))
        })
        .collect()
}

/// How a part moves while its machine works.
#[derive(Clone, Copy, PartialEq)]
pub enum Act {
    Still,
    /// Turns so many degrees.
    Spin(f64),
    /// Goes down so far and comes back.
    Drop(f64),
    /// Goes along x so far and comes back.
    Slide(f64),
}

#[derive(Clone)]
pub struct Solid {
    pub lo: P3,
    pub hi: P3,
    /// Sides of a prism standing on the floor; 0 for a box.
    pub sides: u8,
    /// Teeth of a gear, round the prism's circle.
    pub teeth: u8,
    /// The radius of a box's corners.
    pub round: f64,
    pub turn: f64,
    pub hue: u8,
    pub part: u8,
    pub act: Act,
    pub marks: Vec<Mark>,
    /// A housing, cut open towards the eye, holds these.
    pub inside: Vec<Solid>,
    /// Keeps its place in the list, but is not drawn.
    pub gone: bool,
}

pub fn cube(x: f64, y: f64, z: f64, w: f64, d: f64, h: f64, hue: u8) -> Solid {
    Solid {
        lo: [x, y, z],
        hi: [x + w, y + d, z + h],
        sides: 0,
        teeth: 0,
        round: 0.0,
        turn: 0.0,
        hue,
        part: 0,
        act: Act::Still,
        marks: Vec::new(),
        inside: Vec::new(),
        gone: false,
    }
}

pub fn disc(x: f64, y: f64, z: f64, r: f64, h: f64, hue: u8) -> Solid {
    Solid {
        sides: 28,
        ..cube(x - r, y - r, z, 2.0 * r, 2.0 * r, h, hue)
    }
}

impl Solid {
    pub fn round(mut self, r: f64) -> Solid {
        self.round = r;
        self
    }
    pub fn teeth(mut self, n: u8, turn: f64) -> Solid {
        (self.teeth, self.turn) = (n, turn);
        self
    }
    pub fn act(mut self, act: Act) -> Solid {
        self.act = act;
        self
    }
    /// Lines or an area on one face: `x`, `y`, `z`, or `X`, `Y` for the far sides; places from 0 to 1.
    pub fn mark(
        mut self,
        face: char,
        class: &'static str,
        shut: bool,
        strokes: &[&[(f64, f64)]],
    ) -> Solid {
        let (lo, hi) = (self.lo, self.hi);
        let on = |k: usize, t: f64| lo[k] + (hi[k] - lo[k]) * t;
        let (normal, to): (P3, Box<dyn Fn(f64, f64) -> P3>) = match face {
            'x' => (
                [1.0, 0.0, 0.0],
                Box::new(|u, v| [hi[0], on(1, 1.0 - u), on(2, v)]),
            ),
            'X' => (
                [-1.0, 0.0, 0.0],
                Box::new(|u, v| [lo[0], on(1, u), on(2, v)]),
            ),
            'y' => (
                [0.0, 1.0, 0.0],
                Box::new(|u, v| [on(0, u), hi[1], on(2, v)]),
            ),
            'Y' => (
                [0.0, -1.0, 0.0],
                Box::new(|u, v| [on(0, 1.0 - u), lo[1], on(2, v)]),
            ),
            _ => (
                [0.0, 0.0, 1.0],
                Box::new(|u, v| [on(0, u), on(1, v), hi[2]]),
            ),
        };
        let strokes = strokes
            .iter()
            .map(|s| s.iter().map(|&(u, v)| to(u, v)).collect())
            .collect();
        self.marks.push(Mark {
            normal,
            strokes,
            shut,
            class,
            hub: to(0.5, 0.5),
            spin: 0.0,
        });
        self
    }
    /// The planks of a crate: posts at the corners, boards between, a brace on each side.
    pub fn planks(mut self, boards: u8, brace: bool) -> Solid {
        for face in ['x', 'y', 'X', 'Y'] {
            let (l, r) = (0.13, 0.87);
            let mut lines = vec![vec![(l, 0.0), (l, 1.0)], vec![(r, 0.0), (r, 1.0)]];
            lines.extend(
                (1..boards)
                    .map(|k| f64::from(k) / f64::from(boards))
                    .map(|v| vec![(l, v), (r, v)]),
            );
            if brace {
                lines.push(vec![(l, 0.0), (r, 1.0)]);
            }
            self = self.mark(
                face,
                "det",
                false,
                &lines.iter().map(Vec::as_slice).collect::<Vec<_>>(),
            );
        }
        self.mark(
            'z',
            "det",
            false,
            &[
                &[(0.0, 0.25), (1.0, 0.25)],
                &[(0.0, 0.5), (1.0, 0.5)],
                &[(0.0, 0.75), (1.0, 0.75)],
                &[(0.13, 0.0), (0.13, 1.0)],
                &[(0.87, 0.0), (0.87, 1.0)],
            ],
        )
    }
    /// A gear's own lines, on its lid: a ring, spokes and bolts, so its turning shows.
    pub fn spokes(mut self, n: u8) -> Solid {
        let (hub, r) = (
            [
                (self.lo[0] + self.hi[0]) / 2.0,
                (self.lo[1] + self.hi[1]) / 2.0,
                self.hi[2],
            ],
            (self.hi[0] - self.lo[0]) / 2.0,
        );
        let up = |v: Vec<(f64, f64)>| -> Vec<P3> {
            v.into_iter()
                .map(|(x, y)| [hub[0] + x, hub[1] + y, hub[2]])
                .collect()
        };
        let mut strokes = vec![up(round(r * 0.7, 0, 0.0)), up(round(r * 0.4, 0, 0.0))];
        for k in 0..n {
            let (s, c) = pen::sin_cos(360.0 * f64::from(k) / f64::from(n) + 12.0);
            strokes.push(up(vec![
                (r * 0.4 * c, r * 0.4 * s),
                (r * 0.7 * c, r * 0.7 * s),
            ]));
        }
        self.marks.push(Mark {
            normal: [0.0, 0.0, 1.0],
            strokes,
            shut: false,
            class: "det",
            hub,
            spin: 0.0,
        });
        self
    }
    /// A wheel on the face towards +x, about the point (u, v) of it.
    pub fn wheel(mut self, u: f64, v: f64, r: f64, teeth: u8, spin: f64) -> Solid {
        let hub = [
            self.hi[0],
            self.lo[1] + (self.hi[1] - self.lo[1]) * u,
            self.lo[2] + (self.hi[2] - self.lo[2]) * v,
        ];
        let up = |v: Vec<(f64, f64)>| -> Vec<P3> {
            v.into_iter()
                .map(|(x, z)| [hub[0], hub[1] + x, hub[2] + z])
                .collect()
        };
        let spoke = |k: i32| {
            let (s, c) = pen::sin_cos(72.0 * f64::from(k));
            up(vec![
                (r * 0.28 * c, r * 0.28 * s),
                (r * 0.7 * c, r * 0.7 * s),
            ])
        };
        let mut lines = vec![up(round(r * 0.7, 0, 0.0)), up(round(r * 0.28, 0, 0.0))];
        lines.extend((0..5).map(spoke));
        let normal = [1.0, 0.0, 0.0];
        self.marks.push(Mark {
            normal,
            strokes: vec![up(round(r, teeth, 0.0))],
            shut: true,
            class: "cog",
            hub,
            spin,
        });
        self.marks.push(Mark {
            normal,
            strokes: lines,
            shut: false,
            class: "det",
            hub,
            spin,
        });
        self
    }
    /// Moves it, with all it holds, and says whose it is.
    pub fn place(mut self, at: P3, part: u8) -> Solid {
        for k in 0..3 {
            self.lo[k] += at[k];
            self.hi[k] += at[k];
        }
        let by = |p: &mut P3| *p = [p[0] + at[0], p[1] + at[1], p[2] + at[2]];
        for m in &mut self.marks {
            by(&mut m.hub);
            m.strokes.iter_mut().flatten().for_each(by);
        }
        self.part = part;
        self.inside = self.inside.into_iter().map(|s| s.place(at, part)).collect();
        self
    }
    /// The same part a moment later: `b` from 0 to 1 through its work.
    pub fn pose(&self, b: f64) -> Solid {
        let there = pen::sin_cos(180.0 * b).0;
        let mut s = match self.act {
            Act::Drop(far) => self.clone().place([0.0, 0.0, -far * there], self.part),
            Act::Slide(far) => self.clone().place([far * there, 0.0, 0.0], self.part),
            _ => self.clone(),
        };
        let all = if let Act::Spin(by) = self.act {
            by
        } else {
            0.0
        };
        s.turn += all * b;
        for m in &mut s.marks {
            let (sin, cos) = pen::sin_cos((m.spin + all) * b);
            // The two axes of the face it lies on.
            let (i, j) = if m.normal[2] != 0.0 {
                (0, 1)
            } else if m.normal[1] != 0.0 {
                (0, 2)
            } else {
                (1, 2)
            };
            for p in m.strokes.iter_mut().flatten() {
                let (u, v) = (p[i] - m.hub[i], p[j] - m.hub[j]);
                (p[i], p[j]) = (m.hub[i] + u * cos - v * sin, m.hub[j] + u * sin + v * cos);
            }
        }
        s.inside = s.inside.iter().map(|i| i.pose(b)).collect();
        s
    }
    /// Its corners on the ground, counter-clockwise.
    pub fn foot(&self) -> Vec<(f64, f64)> {
        let (lo, hi) = (self.lo, self.hi);
        let on = |cx: f64, cy: f64, r: f64, deg: f64| {
            let (s, c) = pen::sin_cos(deg);
            (cx + r * c, cy + r * s)
        };
        if self.round > 0.0 {
            let r = self.round;
            let corners = [
                (hi[0] - r, hi[1] - r, 0.0),
                (lo[0] + r, hi[1] - r, 90.0),
                (lo[0] + r, lo[1] + r, 180.0),
                (hi[0] - r, lo[1] + r, 270.0),
            ];
            return corners
                .iter()
                .flat_map(|&(x, y, d)| (0..5).map(move |k| on(x, y, r, d + 22.5 * f64::from(k))))
                .collect();
        }
        if self.sides == 0 {
            return vec![
                (lo[0], lo[1]),
                (hi[0], lo[1]),
                (hi[0], hi[1]),
                (lo[0], hi[1]),
            ];
        }
        let (cx, cy, r) = (
            (lo[0] + hi[0]) / 2.0,
            (lo[1] + hi[1]) / 2.0,
            (hi[0] - lo[0]) / 2.0,
        );
        if self.teeth > 0 {
            return round(r, self.teeth, self.turn)
                .into_iter()
                .map(|(x, y)| (cx + x, cy + y))
                .collect();
        }
        (0..self.sides)
            .map(|k| {
                on(
                    cx,
                    cy,
                    r,
                    360.0 * f64::from(k) / f64::from(self.sides) + 45.0,
                )
            })
            .collect()
    }
}

/// The eye: where it stands and what it sees of each axis.
pub struct Eye {
    pub lens: Lens,
    pub dir: P3,
}

const EPS: f64 = 1e-7;

impl Eye {
    pub fn new(lens: Lens) -> Eye {
        Eye {
            dir: lens.dir(),
            lens,
        }
    }
    pub fn at(&self, p: P3) -> (f64, f64) {
        self.lens.at(p)
    }
    pub fn sees(&self, n: P3) -> bool {
        n[0] * self.dir[0] + n[1] * self.dir[1] + n[2] * self.dir[2] > 1e-6
    }
    /// Whether the two shadows on the page meet: both are hexagons with the same edge directions.
    fn meet(&self, a: &Solid, b: &Solid) -> bool {
        let ax = |k: usize| (self.lens.axes[2 * k], self.lens.axes[2 * k + 1]);
        (0..3).all(|k| {
            let (x, y) = ax(k);
            if x.abs() + y.abs() < 1e-9 {
                return true;
            }
            let (mut far, mut room) = (0.0, 0.0);
            for j in 0..3 {
                let p = ax(j);
                let s = -y * p.0 + x * p.1;
                far += s * (b.lo[j] + b.hi[j] - a.lo[j] - a.hi[j]) / 2.0;
                room += s.abs() * (a.hi[j] - a.lo[j] + b.hi[j] - b.lo[j]) / 2.0;
            }
            far.abs() < room - EPS
        })
    }
    /// Whether some plane has `p` wholly on the eye's side and `q` on the other.
    fn in_front(&self, p: &Solid, q: &Solid) -> bool {
        (0..3).any(|k| {
            (self.dir[k] > EPS && p.lo[k] >= q.hi[k] - 1e-6)
                || (self.dir[k] < -EPS && p.hi[k] <= q.lo[k] + 1e-6)
        })
    }
    /// Every solid after those it may hide. The second value counts rings it had to break.
    pub fn order(&self, solids: &[&Solid]) -> (Vec<usize>, usize) {
        let n = solids.len();
        let hides = |a: usize, b: usize| {
            let (a, b) = (solids[a], solids[b]);
            self.in_front(b, a) && !self.in_front(a, b) && self.meet(a, b)
        };
        let depth = |i: usize| {
            let s = solids[i];
            (0..3)
                .map(|k| (s.lo[k] + s.hi[k]) * self.dir[k])
                .sum::<f64>()
        };
        let mut waits = vec![0usize; n];
        let mut over: Vec<Vec<usize>> = vec![Vec::new(); n];
        for a in 0..n {
            for b in 0..n {
                if a != b && hides(a, b) {
                    over[a].push(b);
                    waits[b] += 1;
                }
            }
        }
        let mut by: Vec<usize> = (0..n).collect();
        by.sort_by(|&a, &b| depth(a).total_cmp(&depth(b)).then(a.cmp(&b)));
        let (mut out, mut done, mut rings) = (Vec::with_capacity(n), vec![false; n], 0);
        while out.len() < n {
            let free = by.iter().copied().find(|&i| !done[i] && waits[i] == 0);
            let i = free.unwrap_or_else(|| {
                rings += 1;
                by.iter().copied().find(|&i| !done[i]).unwrap_or(0)
            });
            done[i] = true;
            out.push(i);
            for &b in &over[i] {
                waits[b] = waits[b].saturating_sub(1);
            }
        }
        (out, rings)
    }
}
