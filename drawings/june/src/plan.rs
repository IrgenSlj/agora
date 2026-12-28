//! Where June's machines stand, and the eleven steps of one request.
use crate::geom::{P3, Solid, cube};
use crate::parts::*;

/// What the packet looks like: who is speaking.
#[derive(Clone, Copy, PartialEq)]
pub enum Load {
    Words,
    Page,
    Ask,
    Result,
    Answer,
    /// Inside the model: nothing to see.
    Gone,
}

pub struct Leg {
    pub way: Vec<P3>,
    /// What moves, and what it is on arrival.
    pub load: (Load, Load),
    /// Lit parts at the end of the step.
    pub lit: &'static [u8],
    /// Model requests used so far.
    pub turns: u8,
    /// Sheets on the page.
    pub sheets: u8,
}

pub struct Belt {
    pub points: Vec<P3>,
    pub half: f64,
    /// A side track: thinner, no rollers.
    pub side: bool,
}

pub struct Plan {
    /// Heights of the plates, bottom first: what stands at or over one is drawn after all below.
    pub levels: Vec<f64>,
    pub solids: Vec<Solid>,
    pub belts: Vec<Belt>,
    /// Dashed outlines only: what is not part of June.
    pub ghosts: Vec<(P3, P3)>,
    /// The computer's own edge.
    pub hull: (P3, P3),
    pub labels: Vec<(&'static str, P3, u8)>,
    pub floors: Vec<(&'static str, P3)>,
    pub legs: Vec<Leg>,
}

// Parts, in the order of the steps.
pub const W: u8 = 1;
pub const I: u8 = 2;
pub const R: u8 = 3;
pub const P: u8 = 4;
pub const G: u8 = 5;
pub const M: u8 = 6;
pub const C: u8 = 7;
pub const T: u8 = 8;
pub const H: u8 = 9;
pub const N: u8 = 10;
pub const HABITS: u8 = 11;
pub const TALKS: u8 = 12;
pub const SKILLS: u8 = 13;
pub const JOURNAL: u8 = 14;
pub const RECEIPTS: u8 = 15;
pub const CLOUD: u8 = 16;

/// Lit parts and loads of each step.
fn legs(ways: [Vec<P3>; 12]) -> Vec<Leg> {
    use Load::*;
    let what: [((Load, Load), &'static [u8], u8, u8); 12] = [
        ((Words, Words), &[], 0, 5),
        ((Words, Words), &[W], 0, 0),
        ((Words, Words), &[I, TALKS, JOURNAL], 0, 0),
        ((Words, Words), &[R, SKILLS], 0, 0),
        ((Words, Page), &[P], 0, 4),
        ((Page, Page), &[G, RECEIPTS], 1, 4),
        ((Page, Gone), &[M, N], 1, 4),
        ((Ask, Ask), &[C], 1, 4),
        ((Ask, Result), &[T, HABITS, JOURNAL], 1, 4),
        ((Result, Page), &[P], 1, 5),
        ((Page, Gone), &[G, M, N, RECEIPTS], 2, 5),
        ((Answer, Answer), &[C, W, TALKS, JOURNAL], 2, 5),
    ];
    ways.into_iter()
        .zip(what)
        .map(|(way, (load, lit, turns, sheets))| Leg {
            way,
            load,
            lit,
            turns,
            sheets,
        })
        .collect()
}

struct Site(Vec<Solid>);

impl Site {
    fn put(&mut self, parts: Vec<Solid>, at: P3, quarters: u8, part: u8) {
        self.0
            .extend(parts.into_iter().map(|s| s.place(at, quarters, part)));
    }
    fn slab(&mut self, lo: P3, hi: P3) {
        self.0.push(cube(
            lo[0],
            lo[1],
            lo[2],
            hi[0] - lo[0],
            hi[1] - lo[1],
            hi[2] - lo[2],
            PLATE,
        ));
    }
}

fn label(solids: &[Solid], text: &'static str, part: u8) -> (&'static str, P3, u8) {
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for s in solids.iter().filter(|s| s.part == part) {
        for k in 0..3 {
            lo[k] = lo[k].min(s.lo[k]);
            hi[k] = hi[k].max(s.hi[k]);
        }
    }
    (
        text,
        [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, hi[2]],
        part,
    )
}

const NAMES: [(&str, u8); 10] = [
    ("Window", W),
    ("Intake", I),
    ("Rules", R),
    ("Page", P),
    ("Gate", G),
    ("Model", M),
    ("Check", C),
    ("Tools", T),
    ("Waits for you", H),
    ("Turns", N),
];

fn named(solids: &[Solid]) -> Vec<(&'static str, P3, u8)> {
    NAMES.iter().map(|&(t, p)| label(solids, t, p)).collect()
}

/// A drawer's name stands on its front.
fn front(text: &'static str, part: u8, at: P3) -> (&'static str, P3, u8) {
    (text, at, part)
}

/// The factory: a control gallery over a ring of machines, on a cabinet that is the vault.
pub fn factory() -> Plan {
    let mut s = Site(Vec::new());
    let (vault, floor, high) = (8.0, 12.0, 30.0);
    // The cabinet: five drawer blocks to the front, plain ones behind.
    let third = 40.0 / 3.0;
    for (i, j, part) in [
        (0, 2, HABITS),
        (1, 2, TALKS),
        (2, 2, SKILLS),
        (2, 1, JOURNAL),
        (2, 0, RECEIPTS),
        (0, 0, 0),
        (1, 0, 0),
        (0, 1, 0),
        (1, 1, 0),
    ] {
        s.put(
            vec![drawer(third - 0.4, third - 0.4, vault)],
            [third * f64::from(i) + 0.2, third * f64::from(j) + 0.2, 0.0],
            0,
            part,
        );
    }
    s.slab([0.0, 0.0, floor - 1.0], [40.0, 40.0, floor]);
    s.slab([0.0, 0.0, high - 1.0], [9.4, 27.4, high]);
    s.slab([9.4, 0.0, high - 1.0], [34.4, 9.4, high]);
    let f = |x: f64, y: f64| [x, y, floor];
    let u = |x: f64, y: f64| [x, y, high];
    s.put(window(), u(26.0, 6.6), 0, W);
    s.put(intake(), u(13.5, 6.6), 0, I);
    s.put(rules(1.4), u(6.6, 17.0), 1, R);
    s.put(page(), f(7.8, 32.0), 1, P);
    s.0.iter_mut().filter(|p| p.part == P).for_each(|p| {
        // The page's desk stands outside the ring, towards the left corner.
        p.lo[0] -= 5.9;
        p.hi[0] -= 5.9;
    });
    s.put(gate(1.5), f(8.0, 23.0), 1, G);
    s.put(printer(), f(14.2, 23.4), 0, G);
    s.put(model(9), f(10.2, 10.2), 0, M);
    s.put(check(1.5), f(22.5, 8.0), 0, C);
    s.put(tools(), f(33.4, 8.0), 0, T);
    s.put(hold(), f(36.6, 20.5), 0, H);
    s.put(counter(), f(21.5, 21.5), 0, N);
    // The barrier across the way out.
    s.0.push(Solid {
        part: G,
        ..cube(3.1, 19.2, floor + 1.4, 0.5, 7.6, 0.8, OUT).cut(1, 5, 1)
    });
    s.0.push(Solid {
        part: G,
        ..cube(2.9, 18.2, floor, 0.9, 0.9, 2.8, STEEL)
    });
    for p in &mut s.0 {
        p.hue = match (p.hue, p.part) {
            (JUNE, I) => 8,
            (JUNE, R) => 11,
            (JUNE | TOOL, P) => 4,
            (JUNE | TOOL, C) => 12,
            (JUNE, N) => MODEL,
            (VAULT, G) => 10,
            (TOOL, _) => 9,
            (h, _) => h,
        };
    }
    let mut labels = named(&s.0);
    let zv = vault * 0.62;
    labels.push(front("habits", HABITS, [third * 0.5, 40.0, zv]));
    labels.push(front("talks", TALKS, [third * 1.5, 40.0, zv]));
    labels.push(front("skills", SKILLS, [third * 2.5, 40.0, zv]));
    labels.push(front("journal", JOURNAL, [40.0, third * 1.5, zv]));
    labels.push(front("receipts", RECEIPTS, [40.0, third * 0.5, zv]));
    labels.push(("Cloud model: shut", [-9.5, 23.0, floor + 8.0], CLOUD));
    let ring = vec![
        f(8.0, 32.0),
        f(8.0, 8.0),
        f(32.0, 8.0),
        f(32.0, 32.0),
        f(8.0, 32.0),
    ];
    let (win, inn, rul) = (u(26.0, 6.6), u(13.5, 6.6), u(6.6, 17.0));
    Plan {
        levels: vec![0.0, floor - 1.0, high - 1.0],
        belts: vec![
            Belt {
                points: ring,
                half: 1.4,
                side: false,
            },
            Belt {
                points: vec![u(28.0, 6.6), u(6.6, 6.6), u(6.6, 27.4)],
                half: 1.2,
                side: false,
            },
            Belt {
                points: vec![f(8.0, 23.0), f(-13.0, 23.0)],
                half: 0.9,
                side: true,
            },
            Belt {
                points: vec![f(32.0, 20.5), f(36.6, 20.5)],
                half: 0.9,
                side: true,
            },
        ],
        ghosts: vec![([-14.5, 18.5, floor], [-5.5, 27.5, floor + 7.0])],
        hull: ([0.0, 0.0, 0.0], [40.0, 40.0, 40.0]),
        floors: vec![
            ("what you see", u(0.0, 27.4)),
            ("the loop", f(0.0, 40.0)),
            ("the vault", [0.0, 40.0, 2.0]),
        ],
        legs: legs([
            vec![win],
            vec![u(28.0, 6.6), win],
            vec![win, inn],
            vec![inn, u(6.6, 6.6), rul],
            vec![rul, u(6.6, 27.4), u(8.0, 32.0), f(8.0, 32.0)],
            vec![f(8.0, 32.0), f(8.0, 23.0)],
            vec![f(8.0, 23.0), f(8.0, 15.6)],
            vec![f(15.6, 8.0), f(22.5, 8.0)],
            vec![f(22.5, 8.0), f(32.0, 8.0)],
            vec![f(32.0, 8.0), f(32.0, 32.0), f(8.0, 32.0)],
            vec![f(8.0, 32.0), f(8.0, 15.6)],
            vec![f(15.6, 8.0), f(26.5, 8.0), u(26.5, 8.0), win],
        ]),
        labels,
        solids: s.0,
    }
}

/// The page's own way in: the plan file gives it its words, and there is one drawing and one story.
pub fn plan(_words: &str, _k: u32, _story: u32) -> Plan {
    factory()
}
