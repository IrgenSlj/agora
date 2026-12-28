//! The machines. Each stands on z = 0 on its own pad behind a belt that runs along x through y = 0.
//! Crates hold, gears turn, posts let through; every part means one thing. One machine, one family of
//! colour: its parts are the light, the plain or the deep tone of it.
use crate::geom::{Act, Solid, cube, disc};

pub const STEEL: u8 = 0;
pub const PERSON: u8 = 1;
pub const DOOR: u8 = 2;
pub const MODEL: u8 = 3;
pub const GEARS: u8 = 4;
pub const WOOD: u8 = 5;
pub const OUT: u8 = 6;
pub const READER: u8 = 8;
pub const TOOLS: u8 = 9;
pub const GATE: u8 = 10;
pub const PRESS: u8 = 11;
pub const GAUGE: u8 = 12;
/// Added to a family.
pub const LIGHT: u8 = 16;
pub const DEEP: u8 = 32;

/// Half a machine's width, its depth behind the belt, and its height.
pub const HALF: f64 = 5.9;
const BACK: f64 = -11.0;
const FACE: f64 = -2.5;
const HIGH: f64 = 7.2;
const MID: f64 = (BACK + FACE) / 2.0;

/// A marked zone on the plane, and what works on it.
fn pad(hue: u8, inside: Vec<Solid>) -> Vec<Solid> {
    vec![Solid {
        inside,
        ..cube(-HALF, BACK, 0.0, 2.0 * HALF, FACE - BACK, HIGH, hue).round(1.5)
    }]
}

/// One line at a time: a wheel that turns by one tooth, on a crate.
fn door() -> Vec<Solid> {
    pad(
        DOOR,
        vec![
            cube(-4.4, BACK + 1.0, 0.3, 8.8, 6.6, 1.9, DOOR | DEEP).planks(2, false),
            disc(0.0, MID, 2.4, 2.9, 1.7, DOOR)
                .teeth(8, 10.0)
                .spokes(4)
                .act(Act::Spin(45.0)),
            cube(-0.8, MID - 0.8, 4.3, 1.6, 1.6, 1.2, DOOR | LIGHT),
        ],
    )
}

/// Three frames, each one question: a scale (how long), braces (well formed), a one (numbered).
fn reader() -> Vec<Solid> {
    let signs: [&[&[(f64, f64)]]; 3] = [
        &[
            &[(0.25, 0.5), (0.75, 0.5)],
            &[(0.25, 0.35), (0.25, 0.65)],
            &[(0.42, 0.42), (0.42, 0.58)],
            &[(0.58, 0.42), (0.58, 0.58)],
            &[(0.75, 0.35), (0.75, 0.65)],
        ],
        &[
            &[
                (0.42, 0.72),
                (0.33, 0.72),
                (0.33, 0.55),
                (0.26, 0.5),
                (0.33, 0.45),
                (0.33, 0.28),
                (0.42, 0.28),
            ],
            &[
                (0.58, 0.72),
                (0.67, 0.72),
                (0.67, 0.55),
                (0.74, 0.5),
                (0.67, 0.45),
                (0.67, 0.28),
                (0.58, 0.28),
            ],
        ],
        &[
            &[(0.4, 0.62), (0.5, 0.74), (0.5, 0.27)],
            &[(0.38, 0.27), (0.62, 0.27)],
        ],
    ];
    let frame = |k: usize| {
        let mut s = cube(
            -4.3 + 3.4 * k as f64,
            BACK + 1.0,
            0.3,
            0.9,
            6.4,
            6.0,
            [READER | LIGHT, READER, READER | DEEP][k],
        );
        for face in ['x', 'X'] {
            s = s
                .mark(
                    face,
                    "pane",
                    true,
                    &[&[(0.12, 0.14), (0.88, 0.14), (0.88, 0.86), (0.12, 0.86)]],
                )
                .mark(face, "sign", false, signs[k]);
        }
        s
    };
    pad(
        READER,
        vec![
            frame(0),
            frame(1),
            frame(2),
            cube(-4.9, FACE - 1.0, 0.3, 9.6, 0.5, 0.5, READER | DEEP),
        ],
    )
}

/// A post for each permission: up when it is given.
fn gate(pins: &[bool]) -> Vec<Solid> {
    let n = pins.len().max(1) as f64;
    let step = 9.6 / n;
    let mut inside = vec![cube(-5.0, MID - 2.0, 0.3, 10.0, 4.0, 1.0, GATE | DEEP).planks(1, false)];
    for (k, &given) in pins.iter().enumerate() {
        let side = (step * 0.68).min(2.4);
        let x = -4.8 + step * (k as f64 + 0.5) - side / 2.0;
        let post = cube(
            x,
            MID - side / 2.0,
            1.4,
            side,
            side,
            if given { 5.0 } else { 0.8 },
            if given { GATE } else { GATE | LIGHT },
        );
        let sign: &[&[(f64, f64)]] = if given {
            &[&[(0.22, 0.5), (0.42, 0.72), (0.78, 0.28)]]
        } else {
            &[&[(0.25, 0.25), (0.75, 0.75)], &[(0.25, 0.75), (0.75, 0.25)]]
        };
        inside.push(post.mark('z', "sign", false, sign));
    }
    pad(GATE, inside)
}

/// What would change something waits for a person's hand: one large key.
fn hold() -> Vec<Solid> {
    pad(
        PERSON,
        vec![
            cube(-4.4, BACK + 1.0, 0.3, 8.8, 6.6, 2.2, PERSON | DEEP).planks(2, false),
            cube(-3.0, MID - 2.3, 3.0, 6.0, 4.6, 1.5, PERSON)
                .round(0.6)
                .mark(
                    'z',
                    "sign",
                    false,
                    &[&[(0.28, 0.5), (0.44, 0.7), (0.74, 0.28)]],
                )
                .act(Act::Drop(0.4)),
        ],
    )
}

/// Two gears that mesh: the large one turns with the words, the small one gives the command.
fn gears() -> Vec<Solid> {
    pad(
        GEARS,
        vec![
            cube(-5.4, BACK + 0.7, 0.3, 10.8, 7.1, 0.9, GEARS | DEEP).planks(1, false),
            disc(-1.9, MID, 1.4, 3.1, 1.8, GEARS)
                .teeth(14, 0.0)
                .spokes(5)
                .act(Act::Spin(180.0)),
            disc(3.3, MID, 1.4, 1.75, 1.8, GEARS | LIGHT)
                .teeth(8, 11.0)
                .spokes(3)
                .act(Act::Spin(-315.0)),
            cube(-2.7, MID - 0.8, 3.4, 1.6, 1.6, 1.4, GEARS | DEEP),
            cube(2.85, MID - 0.45, 3.4, 0.9, 0.9, 1.4, GEARS | DEEP),
        ],
    )
}

/// A trial piece between two jaws over a scale; one jaw closes on it.
fn gauge() -> Vec<Solid> {
    let ticks: Vec<Vec<(f64, f64)>> = (1..20)
        .map(|k| {
            vec![
                (f64::from(k) / 20.0, 1.0),
                (f64::from(k) / 20.0, if k % 5 == 0 { 0.2 } else { 0.6 }),
            ]
        })
        .collect();
    let ticks: Vec<&[(f64, f64)]> = ticks.iter().map(Vec::as_slice).collect();
    pad(
        GAUGE,
        vec![
            cube(-5.2, MID - 2.4, 0.3, 10.4, 4.8, 1.3, GAUGE | DEEP)
                .mark('y', "det", false, &ticks)
                .mark('Y', "det", false, &ticks),
            cube(-5.0, MID - 1.9, 1.7, 1.6, 3.8, 4.6, GAUGE),
            cube(3.6, MID - 1.9, 1.7, 1.6, 3.8, 4.6, GAUGE).act(Act::Slide(-0.55)),
            cube(-3.3, MID - 0.9, 3.2, 6.2, 1.8, 1.6, GAUGE | LIGHT).planks(1, false),
        ],
    )
}

/// One stroke: a wheel drives an arm, and its plate comes down on the package.
fn press() -> Vec<Solid> {
    let mut out = pad(
        PRESS,
        vec![
            cube(-4.4, BACK + 1.0, 0.3, 8.8, 5.4, 6.6, PRESS)
                .planks(1, false)
                .wheel(0.5, 0.5, 1.9, 12, 360.0),
        ],
    );
    out.push(cube(-1.4, MID - 2.4, 7.4, 2.8, -MID + 4.0, 1.0, PRESS | DEEP).act(Act::Drop(0.1)));
    out.push(cube(-2.5, -2.4, 6.2, 5.0, 4.8, 0.9, PRESS | LIGHT).act(Act::Drop(1.9)));
    out
}

/// Crates of what is written; the last one is let down.
fn store() -> Vec<Solid> {
    let crate_at =
        |x: f64, z: f64, hue: u8| cube(x, MID - 2.2, z, 4.4, 4.4, 2.6, hue).planks(3, true);
    pad(
        WOOD,
        vec![
            crate_at(-4.7, 0.3, WOOD),
            crate_at(0.3, 0.3, WOOD),
            crate_at(-2.2, 3.8, WOOD | LIGHT).act(Act::Drop(0.8)),
        ],
    )
}

/// The tray with the lines that go back out.
fn reply() -> Vec<Solid> {
    let sheet = |k: f64| {
        cube(
            -3.7,
            BACK + 1.6,
            1.4 + 1.1 * k,
            7.4,
            5.4,
            0.45,
            DOOR | LIGHT,
        )
        .mark(
            'z',
            "sign",
            false,
            &[
                &[(0.12, 0.28), (0.8, 0.28)],
                &[(0.12, 0.5), (0.62, 0.5)],
                &[(0.12, 0.72), (0.72, 0.72)],
            ],
        )
    };
    pad(
        DOOR,
        vec![
            cube(-4.4, BACK + 1.0, 0.3, 8.8, 6.6, 0.8, DOOR | DEEP).planks(1, false),
            sheet(0.0),
            sheet(1.0),
            sheet(2.0),
            sheet(3.0).act(Act::Drop(0.5)),
        ],
    )
}

/// Another program: shut containers, for nobody here can see into it.
fn far() -> Vec<Solid> {
    let ribs: Vec<Vec<(f64, f64)>> = (1..12)
        .map(|k| f64::from(k) / 12.0)
        .map(|u| vec![(u, 0.12), (u, 0.88)])
        .collect();
    let ribs: Vec<&[(f64, f64)]> = ribs.iter().map(Vec::as_slice).collect();
    let block = |k: usize| {
        ['x', 'X', 'y', 'Y'].into_iter().fold(
            cube(
                -4.6,
                BACK + 1.0,
                0.3 + 3.2 * k as f64,
                9.2,
                6.6,
                3.0,
                [OUT | DEEP, OUT][k],
            ),
            |s, f| s.mark(f, "det", false, &ribs),
        )
    };
    pad(OUT, vec![block(0), block(1)])
}

/// The tools as cards on edge, a strip for each kind, as tall as their descriptions. One is drawn out.
fn shelf(tools: &[(u8, f64)], strips: usize, pick: usize) -> Vec<Solid> {
    let top = tools.iter().map(|t| t.1).fold(1.0, f64::max);
    let deep = 7.4 / strips.max(1) as f64;
    let mut inside = Vec::new();
    let mut at = vec![0.0; strips];
    let most = (0..strips)
        .map(|s| tools.iter().filter(|t| usize::from(t.0) == s).count())
        .max()
        .unwrap_or(1) as f64;
    let step = (10.4 / most).min(2.6);
    for (k, &(strip, size)) in tools.iter().enumerate() {
        let row = usize::from(strip);
        let up = if k == pick { 1.5 } else { 0.0 };
        inside.push(cube(
            -step * (most - 0.45) / 2.0 + step * at[row],
            BACK + 0.6 + deep * row as f64,
            0.3 + up,
            step * 0.55,
            deep * 0.72,
            0.8 + 4.4 * size / top,
            STRIPS[row % 3],
        ));
        at[row] += 1.0;
    }
    pad(TOOLS, inside)
}

/// The tone of a strip: changes, only reads, sound and the like.
pub const STRIPS: [u8; 3] = [TOOLS | DEEP, TOOLS, TOOLS | LIGHT];

/// The model: layers of numbers. It reads and asks, and stands outside.
pub fn model() -> Vec<Solid> {
    let dots: Vec<Vec<(f64, f64)>> = (1..10)
        .map(|k| f64::from(k) / 10.0)
        .map(|u| vec![(u, 0.5), (u, 0.5)])
        .collect();
    let dots: Vec<&[(f64, f64)]> = dots.iter().map(Vec::as_slice).collect();
    let layer = |k: u8| {
        ['x', 'X', 'y', 'Y'].into_iter().fold(
            cube(
                -4.5,
                -4.5,
                0.3 + 2.0 * f64::from(k),
                9.0,
                9.0,
                1.4,
                if k.is_multiple_of(2) {
                    MODEL
                } else {
                    MODEL | LIGHT
                },
            ),
            |s, f| s.mark(f, "dots", false, &dots),
        )
    };
    let grid: Vec<Vec<(f64, f64)>> = (1..5)
        .map(|k| f64::from(k) / 5.0)
        .flat_map(|v| [vec![(v, 0.0), (v, 1.0)], vec![(0.0, v), (1.0, v)]])
        .collect();
    let mut inside: Vec<Solid> = (0..6).map(layer).collect();
    let last = inside.remove(5).mark(
        'z',
        "det",
        false,
        &grid.iter().map(Vec::as_slice).collect::<Vec<_>>(),
    );
    inside.push(last);
    vec![Solid {
        inside,
        ..cube(-5.2, -5.2, 0.0, 10.4, 10.4, 12.0, MODEL).round(1.5)
    }]
}

/// You: a small worker of blocks, with a hard hat.
pub fn person() -> Vec<Solid> {
    let leg = |x: f64| cube(x, -0.6, 0.3, 1.1, 1.2, 1.7, STEEL | DEEP);
    let arm = |x: f64| cube(x, -0.5, 2.2, 0.6, 1.0, 1.9, PERSON | DEEP);
    let inside = vec![
        leg(-1.25),
        leg(0.15),
        arm(-2.1),
        cube(-1.4, -0.8, 2.1, 2.8, 1.6, 2.2, PERSON).planks(2, false),
        arm(1.5),
        cube(-0.8, -0.8, 4.4, 1.6, 1.6, 1.2, WOOD | LIGHT).mark(
            'y',
            "sign",
            false,
            &[&[(0.28, 0.65), (0.28, 0.45)], &[(0.72, 0.65), (0.72, 0.45)]],
        ),
        cube(-1.0, -1.0, 5.7, 2.0, 2.0, 0.6, GATE),
    ];
    vec![Solid {
        inside,
        ..cube(-2.6, -2.6, 0.0, 5.2, 5.2, 6.4, PERSON).round(1.0)
    }]
}

/// Something kept: crates under the floor.
pub fn kept() -> Vec<Solid> {
    let one = |x: f64, y: f64, hue: u8| cube(x, y, 0.3, 3.8, 3.8, 2.4, hue).planks(3, true);
    let inside = vec![
        one(-4.0, -4.0, WOOD),
        one(0.2, -4.0, WOOD | LIGHT),
        one(-4.0, 0.2, WOOD | LIGHT),
        one(0.2, 0.2, WOOD),
        cube(-1.9, -1.9, 3.1, 3.8, 3.8, 2.4, WOOD | DEEP)
            .planks(3, true)
            .act(Act::Drop(0.35)),
    ];
    vec![Solid {
        inside,
        ..cube(-4.8, -4.8, 0.0, 9.6, 9.6, 5.6, WOOD).round(1.5)
    }]
}

/// Drawing order needs whole numbers of layers: a layer that is not there is marked `gone`.
pub fn package(layers: &[(Option<u8>, f64)]) -> Solid {
    let mut inside = vec![cube(-2.5, -2.5, 0.12, 5.0, 5.0, 0.4, WOOD | DEEP)];
    let mut top = 0.6;
    for (k, &(hue, up)) in layers.iter().enumerate() {
        let z = 0.62 + 1.15 * k as f64 + up;
        let gone = hue.is_none();
        if !gone {
            top = z + 1.05;
        }
        inside.push(Solid {
            gone,
            ..cube(-2.2, -2.2, z, 4.4, 4.4, 1.0, hue.unwrap_or(STEEL)).planks(2, false)
        });
    }
    Solid {
        inside,
        ..cube(-2.5, -2.5, 0.1, 5.0, 5.0, top - 0.1, STEEL)
    }
}

pub fn machine(
    kind: &str,
    tools: &[(u8, f64)],
    strips: usize,
    pick: usize,
    pins: &[bool],
) -> Vec<Solid> {
    match kind {
        "door" => door(),
        "reader" => reader(),
        "tools" => shelf(tools, strips, pick),
        "gate" => gate(pins),
        "hold" => hold(),
        "gears" => gears(),
        "gauge" => gauge(),
        "press" | "stamp" => press(),
        "store" => store(),
        "far" => far(),
        _ => reply(),
    }
}
