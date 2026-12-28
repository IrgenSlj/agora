//! The machines. Each stands on z = 0 about the origin, with its belt along +x through y = 0
//! and its face towards +y.
use crate::geom::{Solid, cube, prism};

pub const STEEL: u8 = 0;
pub const PERSON: u8 = 1;
pub const JUNE: u8 = 2;
pub const MODEL: u8 = 3;
pub const TOOL: u8 = 4;
pub const VAULT: u8 = 5;
pub const OUT: u8 = 6;
pub const PAPER: u8 = 7;
/// A floor: drawn as a clear plane.
pub const PLATE: u8 = 15;

fn ring7(cx: f64, cy: f64, rx: f64, ry: f64, turn: f64) -> Vec<(f64, f64)> {
    (0..7)
        .map(|k| {
            let (s, c) = pen::sin_cos(360.0 * f64::from(k) / 7.0 + 90.0 + turn);
            (cx + rx * c, cy + ry * s)
        })
        .collect()
}

/// The window: a screen behind the belt, with June's seven-sided eye on it.
pub fn window() -> Vec<Solid> {
    let mut face = cube(-5.0, -4.6, 1.6, 10.0, 0.9, 6.4, JUNE)
        .slab('y', "glass", 0.03, 0.05, 0.94, 0.9)
        .mark('y', "blade", &ring7(0.24, 0.55, 0.15, 0.23, 0.0))
        .mark('y', "iris", &ring7(0.24, 0.55, 0.075, 0.115, 25.0));
    for (k, w) in [0.38, 0.3, 0.42, 0.22].into_iter().enumerate() {
        let class = if k < 2 { "say" } else { "line" };
        face = face.slab('y', class, 0.48, 0.74 - 0.17 * k as f64, w, 0.07);
    }
    vec![
        cube(-3.2, -5.4, 0.0, 6.4, 2.6, 0.7, STEEL),
        cube(-0.8, -4.6, 0.7, 1.6, 0.9, 0.9, STEEL),
        face,
    ]
}

/// The intake: one conversation at a time through a turnstile.
pub fn intake() -> Vec<Solid> {
    vec![
        cube(-2.4, -5.2, 0.0, 4.8, 3.4, 1.0, STEEL),
        cube(-2.0, -4.8, 1.0, 4.0, 2.8, 3.2, JUNE)
            .cut(1, 1, 3)
            .slab('y', "slot", 0.16, 0.42, 0.68, 0.14),
        cube(-1.3, -4.2, 4.2, 2.6, 1.6, 0.9, STEEL),
        cube(-0.3, -1.8, 1.9, 0.6, 3.3, 0.35, JUNE),
    ]
}

/// A portal over the belt: two pillars and a beam.
fn portal(half: f64, wide: f64, high: f64, hue: u8) -> Vec<Solid> {
    vec![
        cube(
            -wide / 2.0 - 0.2,
            -half - 1.4,
            0.0,
            wide + 0.4,
            1.4,
            0.6,
            STEEL,
        ),
        cube(-wide / 2.0 - 0.2, half, 0.0, wide + 0.4, 1.4, 0.6, STEEL),
        cube(-wide / 2.0, -half - 1.2, 0.6, wide, 1.1, high - 0.6, hue).cut(1, 1, 4),
        cube(-wide / 2.0, half + 0.1, 0.6, wide, 1.1, high - 0.6, hue).cut(1, 1, 4),
        cube(
            -wide / 2.0,
            -half - 1.2,
            high,
            wide,
            2.0 * half + 2.4,
            1.5,
            hue,
        )
        .cut(1, 4, 1),
    ]
}

/// The rules: a press that stamps what this task may do. One key lit of six.
pub fn rules(half: f64) -> Vec<Solid> {
    let mut out = portal(half, 3.0, 6.0, JUNE);
    let mut keys = cube(-1.1, -half + 0.2, 4.6, 2.2, 2.0 * half - 0.4, 1.4, STEEL);
    for k in 0..6 {
        let class = if k == 1 { "lamp go" } else { "lamp shut" };
        let beam = &mut out[4];
        *beam = beam
            .clone()
            .slab('x', class, 0.08 + 0.15 * f64::from(k), 0.3, 0.09, 0.4);
    }
    keys = keys.slab('x', "slot", 0.15, 0.3, 0.7, 0.2);
    out.push(keys);
    out
}

/// The page: all the model will see, sheet on sheet.
pub fn page() -> Vec<Solid> {
    let mut out = vec![
        cube(-4.5, -6.4, 0.0, 9.0, 4.4, 1.0, STEEL).cut(3, 1, 1),
        cube(-4.3, -6.3, 1.0, 0.5, 4.2, 5.2, STEEL),
        cube(3.8, -6.3, 1.0, 0.5, 4.2, 5.2, STEEL),
    ];
    for (k, hue) in [JUNE, JUNE, TOOL, PERSON, PAPER].into_iter().enumerate() {
        out.push(cube(-3.5, -6.0, 1.3 + 0.95 * k as f64, 7.0, 3.6, 0.45, hue).nth(k as u8 + 1));
    }
    out
}

/// The gate: a receipt is printed before anything passes. A shut barrier leads outside.
pub fn gate(half: f64) -> Vec<Solid> {
    let mut out = portal(half, 2.4, 6.6, VAULT);
    for k in 0..5 {
        let at = 0.06 + 0.19 * f64::from(k);
        out[4] = out[4].clone().mark(
            'x',
            "stripe",
            &[
                (at, 0.12),
                (at + 0.08, 0.12),
                (at + 0.15, 0.88),
                (at + 0.07, 0.88),
            ],
        );
        out[4] = out[4].clone().mark(
            'y',
            "stripe",
            &[
                (at, 0.12),
                (at + 0.08, 0.12),
                (at + 0.15, 0.88),
                (at + 0.07, 0.88),
            ],
        );
    }
    out
}

/// The receipt printer that stands by the gate.
pub fn printer() -> Vec<Solid> {
    vec![
        cube(-1.6, -1.3, 0.0, 3.2, 2.6, 2.0, STEEL)
            .slab('y', "slot", 0.15, 0.6, 0.7, 0.12)
            .slab('x', "lamp go", 0.3, 0.3, 0.2, 0.2),
        cube(-1.0, -0.2, 2.0, 2.0, 0.25, 2.6, PAPER)
            .slab('y', "ink", 0.15, 0.75, 0.7, 0.05)
            .slab('y', "ink", 0.15, 0.55, 0.5, 0.05)
            .slab('y', "ink", 0.15, 0.35, 0.6, 0.05),
    ]
}

/// The model: a tower of fins. It reads the page and answers; it touches nothing.
pub fn model(fins: u8) -> Vec<Solid> {
    let top = 1.4 + f64::from(fins) * 1.15;
    let mut out = vec![cube(-5.0, -5.0, 0.0, 10.0, 10.0, 1.2, STEEL).cut(4, 4, 1)];
    for k in 0..fins {
        let z = 1.4 + 1.15 * f64::from(k);
        out.push(
            cube(-4.2, -4.2, z, 8.4, 8.4, 0.8, MODEL)
                .cut(6, 6, 1)
                .nth(k + 1),
        );
    }
    out.push(cube(-3.0, -3.0, top, 6.0, 6.0, 0.7, STEEL).cut(3, 3, 1));
    out.push(prism(0.0, 0.0, top + 0.7, 1.9, 0.9, 7, MODEL));
    out
}

/// The check: a frame that reads each call before it runs.
pub fn check(half: f64) -> Vec<Solid> {
    let mut out = portal(half, 1.4, 5.2, JUNE);
    out.push(cube(-0.5, -0.9, 6.7, 1.0, 1.8, 1.0, TOOL));
    out
}

/// The tools: lockers. Only what the rules allowed stands open.
pub fn tools() -> Vec<Solid> {
    let mut out = vec![cube(-5.6, -6.9, 0.0, 11.2, 4.4, 0.8, STEEL)];
    for row in 0..2 {
        for col in 0..4 {
            let open = row == 0 && col == 1;
            let s = cube(
                -5.4 + 2.7 * f64::from(col),
                -6.7,
                0.8 + 3.0 * f64::from(row),
                2.5,
                4.0,
                2.8,
                if open { TOOL } else { STEEL },
            );
            out.push(if open {
                s.slab('y', "lamp go", 0.36, 0.62, 0.28, 0.2)
                    .slab('y', "slot", 0.2, 0.2, 0.6, 0.16)
            } else {
                s.slab('y', "lamp shut", 0.4, 0.62, 0.2, 0.16)
                    .slab('y', "slot", 0.2, 0.2, 0.6, 0.12)
            });
        }
    }
    out
}

/// The hold: what would act outside waits here for the person.
pub fn hold() -> Vec<Solid> {
    let mut pad = cube(-2.4, -2.4, 0.0, 4.8, 4.8, 0.5, STEEL);
    for k in 0..4 {
        let at = 0.05 + 0.25 * f64::from(k);
        pad = pad.mark(
            'z',
            "stripe",
            &[
                (at, 0.86),
                (at + 0.12, 0.86),
                (at + 0.18, 0.98),
                (at + 0.06, 0.98),
            ],
        );
    }
    vec![
        pad,
        prism(0.0, 0.0, 0.5, 1.5, 0.7, 12, STEEL),
        prism(0.0, 0.0, 1.2, 1.1, 0.8, 12, PERSON),
    ]
}

/// The turn counter: eight lamps, as many as June's limit allows.
pub fn counter() -> Vec<Solid> {
    let mut drum = prism(0.0, 0.0, 0.5, 3.4, 1.6, 8, STEEL);
    for k in 0..8u8 {
        let (s, c) = pen::sin_cos(45.0 * f64::from(k) + 22.5);
        let (x, y) = (0.5 + 0.31 * c, 0.5 + 0.31 * s);
        let class = [
            "turn n1", "turn n2", "turn", "turn", "turn", "turn", "turn", "turn",
        ][usize::from(k)];
        drum = drum.mark(
            'z',
            class,
            &[
                (x - 0.06, y - 0.06),
                (x + 0.06, y - 0.06),
                (x + 0.06, y + 0.06),
                (x - 0.06, y + 0.06),
            ],
        );
    }
    vec![prism(0.0, 0.0, 0.0, 4.0, 0.5, 8, STEEL), drum]
}

/// One drawer block of the vault, `w` by `d` by `h`, with its front marks on both sides.
pub fn drawer(w: f64, d: f64, h: f64) -> Solid {
    cube(0.0, 0.0, 0.0, w, d, h, VAULT)
        .slab('y', "slot", 0.38, 0.2, 0.24, 0.09)
        .slab('x', "slot", 0.38, 0.2, 0.24, 0.09)
}
