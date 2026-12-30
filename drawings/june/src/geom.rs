//! Solids (boxes and prisms), how they face the eye, and the order to draw them in.

pub use pen::P3;

/// A flat mark on one face of a solid: a lamp, a slot, a line of text, the eye's blades.
#[derive(Clone)]
pub struct Mark {
    pub normal: P3,
    pub points: Vec<P3>,
    pub class: &'static str,
}

#[derive(Clone)]
pub struct Solid {
    pub lo: P3,
    pub hi: P3,
    /// Sides of a prism standing on the floor; 0 for a box.
    pub sides: u8,
    pub hue: u8,
    pub part: u8,
    /// Grooves along x, y and z, as the cube's blocks are cut into files.
    pub cuts: [u8; 3],
    pub marks: Vec<Mark>,
    /// A lamp row's place, for what lights up one by one.
    pub nth: u8,
}

pub fn cube(x: f64, y: f64, z: f64, w: f64, d: f64, h: f64, hue: u8) -> Solid {
    Solid {
        lo: [x, y, z],
        hi: [x + w, y + d, z + h],
        sides: 0,
        hue,
        part: 0,
        cuts: [1, 1, 1],
        marks: Vec::new(),
        nth: 0,
    }
}

pub fn prism(x: f64, y: f64, z: f64, r: f64, h: f64, sides: u8, hue: u8) -> Solid {
    Solid {
        sides,
        ..cube(x - r, y - r, z, 2.0 * r, 2.0 * r, h, hue)
    }
}

impl Solid {
    pub fn cut(mut self, x: u8, y: u8, z: u8) -> Solid {
        self.cuts = [x, y, z];
        self
    }
    pub fn nth(mut self, n: u8) -> Solid {
        self.nth = n;
        self
    }
    /// A mark on the face towards +y (`'y'`), +x (`'x'`) or up (`'z'`); places from 0 to 1.
    pub fn mark(mut self, face: char, class: &'static str, at: &[(f64, f64)]) -> Solid {
        let (lo, hi) = (self.lo, self.hi);
        let on = |k: usize, t: f64| lo[k] + (hi[k] - lo[k]) * t;
        let (normal, points) = match face {
            'x' => (
                [1.0, 0.0, 0.0],
                at.iter()
                    .map(|&(u, v)| [hi[0], on(1, 1.0 - u), on(2, v)])
                    .collect(),
            ),
            'y' => (
                [0.0, 1.0, 0.0],
                at.iter()
                    .map(|&(u, v)| [on(0, u), hi[1], on(2, v)])
                    .collect(),
            ),
            _ => (
                [0.0, 0.0, 1.0],
                at.iter()
                    .map(|&(u, v)| [on(0, u), on(1, v), hi[2]])
                    .collect(),
            ),
        };
        self.marks.push(Mark {
            normal,
            points,
            class,
        });
        self
    }
    pub fn slab(self, face: char, class: &'static str, u: f64, v: f64, w: f64, h: f64) -> Solid {
        self.mark(
            face,
            class,
            &[(u, v), (u + w, v), (u + w, v + h), (u, v + h)],
        )
    }
    /// Turns by quarters about the origin, then moves.
    pub fn place(mut self, at: P3, quarters: u8, part: u8) -> Solid {
        let turn = |p: P3| match quarters % 4 {
            0 => p,
            1 => [-p[1], p[0], p[2]],
            2 => [-p[0], -p[1], p[2]],
            _ => [p[1], -p[0], p[2]],
        };
        let go = |p: P3| {
            let t = turn(p);
            [t[0] + at[0], t[1] + at[1], t[2] + at[2]]
        };
        let (a, b) = (go(self.lo), go(self.hi));
        for k in 0..3 {
            self.lo[k] = a[k].min(b[k]);
            self.hi[k] = a[k].max(b[k]);
        }
        for m in &mut self.marks {
            m.normal = turn(m.normal);
            m.points.iter_mut().for_each(|p| *p = go(*p));
        }
        if quarters % 2 == 1 {
            self.cuts.swap(0, 1);
        }
        self.part = part;
        self
    }
    /// A prism's corners on the ground, counter-clockwise, or a box's four.
    pub fn foot(&self) -> Vec<(f64, f64)> {
        let (lo, hi) = (self.lo, self.hi);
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
        (0..self.sides)
            .map(|k| {
                let (s, c) = pen::sin_cos(360.0 * f64::from(k) / f64::from(self.sides) + 45.0);
                (cx + r * c, cy + r * s)
            })
            .collect()
    }
}
