//! From a plan file (`plans/*.plan`) to a drawing: the file says what there is and what happens, this
//! says where it stands. Nothing here knows which program it draws.
use crate::geom::{P3, Solid, cube};
use crate::parts::{self, HALF, STRIPS};

pub struct Leg {
    pub way: Vec<P3>,
    /// The package's layers on the way, and after the machine's work: a colour each, lowest first.
    pub load: (Vec<u8>, Vec<u8>),
    pub lit: Vec<u8>,
    /// Which wires fire.
    pub wires: Vec<usize>,
}

pub struct Belt {
    pub points: Vec<P3>,
    /// The way back of what was refused.
    pub side: bool,
}

pub struct Wire {
    pub points: Vec<P3>,
    /// `read`, `write` or `keep`.
    pub kind: String,
}

#[derive(Default)]
pub struct Plan {
    /// Heights of the planes, lowest first.
    pub levels: Vec<f64>,
    pub planes: Vec<(P3, P3)>,
    pub solids: Vec<Solid>,
    pub belts: Vec<Belt>,
    pub wires: Vec<Wire>,
    /// What is not part of the program.
    /// With its colour.
    pub ghosts: Vec<(P3, P3, u8)>,
    pub hull: (P3, P3),
    /// Text, place, part, class.
    pub labels: Vec<(String, P3, u8, &'static str)>,
    pub floors: Vec<(String, P3)>,
    pub legs: Vec<Leg>,
}

pub const M: u8 = 9;
pub const YOU: u8 = 10;
const KEPT: u8 = 11;
const CARD: u8 = 20;

#[derive(Default)]
struct Spec {
    outside: String,
    strips: Vec<String>,
    tools: Vec<(u8, f64, String)>,
    /// Kind, floor of the cube, name.
    places: Vec<(String, u8, String)>,
    kept: Vec<String>,
    planned: String,
    wires: Vec<(String, String, String)>,
    stories: Vec<Story>,
}

#[derive(Default)]
struct Story {
    pins: Vec<bool>,
    pick: usize,
    /// Place (0 the model), layers after it, wires.
    steps: Vec<(usize, Vec<u8>, Vec<usize>)>,
}

fn read(text: &str) -> Spec {
    let mut s = Spec::default();
    for line in text.lines() {
        let (key, rest) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
        let word = |n: usize| rest.split_whitespace().nth(n).unwrap_or("").to_owned();
        let after = |n: usize| rest.splitn(n + 1, ' ').nth(n).unwrap_or("").to_owned();
        match key {
            "outside" => s.outside = rest.into(),
            "strip" => s.strips.push(rest.into()),
            "tool" => s.tools.push((
                word(0).parse().unwrap_or(0),
                word(1).parse().unwrap_or(1.0),
                after(2),
            )),
            "place" => s
                .places
                .push((word(0), word(1).parse().unwrap_or(1), after(2))),
            "planned" => s.planned = rest.into(),
            "kept" => s.kept.push(rest.into()),
            "wire" => s.wires.push((word(0), word(1), word(2))),
            "story" => s.stories.push(Story::default()),
            // The first steps are those of the first story.
            "same" => {
                let first = s.stories.first().map_or(Vec::new(), |t| {
                    t.steps[..word(0).parse().unwrap_or(0).min(t.steps.len())].to_vec()
                });
                if let Some(story) = s.stories.last_mut() {
                    story.steps = first;
                }
            }
            _ => {
                let Some(story) = s.stories.last_mut() else {
                    continue;
                };
                match key {
                    "pins" => {
                        story.pins = rest
                            .split_whitespace()
                            .map(|p| p.starts_with('+'))
                            .collect()
                    }
                    "pick" => {
                        story.pick = s
                            .tools
                            .iter()
                            .position(|t| t.2 == rest)
                            .unwrap_or(usize::MAX)
                    }
                    "step" => {
                        story
                            .steps
                            .push((word(0).parse().unwrap_or(0), Vec::new(), Vec::new()))
                    }
                    "pack" => {
                        if let Some(step) = story.steps.last_mut() {
                            step.1 = rest
                                .split(" | ")
                                .filter_map(|l| l.split_whitespace().next()?.parse().ok())
                                .collect();
                        }
                    }
                    "fire" => {
                        if let Some(step) = story.steps.last_mut() {
                            step.2 = rest
                                .split_whitespace()
                                .filter_map(|n| n.parse::<usize>().ok()?.checked_sub(1))
                                .collect();
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    s
}

/// Where things stand in one of the two drawings.
struct Site {
    at: Vec<P3>,
    kept: Vec<P3>,
    model: P3,
    /// The lane at the right that joins the rows and the floors.
    lane: f64,
    size: (f64, f64),
}

const ROWS: [f64; 2] = [15.0, 43.0];
const AISLE: f64 = 24.6;

fn factory(s: &Spec, floor: f64) -> Site {
    let x = |k: usize| 8.0 + 12.6 * k as f64;
    let at = (0..s.places.len())
        .map(|k| {
            if k < 4 {
                [x(k), ROWS[0], floor]
            } else {
                [x(7 - k), ROWS[1], floor]
            }
        })
        .collect();
    let kept = (0..s.kept.len())
        .map(|k| [x(3) - 14.0 * k as f64 - 3.0, 33.0, 0.0])
        .collect();
    Site {
        at,
        kept,
        model: [-17.0, 29.0, floor],
        lane: 52.5,
        size: (55.0, 50.0),
    }
}

fn cube_of(s: &Spec, z: &[f64], pick: usize) -> Site {
    let mut used = [0usize; 4];
    let at = s
        .places
        .iter()
        .map(|p| {
            let floor = usize::from(p.1).min(3);
            if p.0 == "tools" {
                let (x, y) = card(s, pick);
                return [x, y + 9.0, z[3]];
            }
            let slot = used[floor];
            used[floor] += 1;
            let (x, y) = [(10.0, 0), (30.0, 0), (30.0, 1), (10.0, 1)][slot % 4];
            [x, ROWS[y], z[floor]]
        })
        .collect();
    let kept = (0..s.kept.len())
        .map(|k| [[10.0, 35.0], [31.0, 35.0], [31.0, 11.0], [10.0, 11.0]][k % 4])
        .map(|p| [p[0], p[1], 0.0])
        .collect();
    Site {
        at,
        kept,
        model: [-20.0, 29.0, z[2]],
        lane: 42.0,
        size: (45.0, 50.0),
    }
}

/// How wide a row of tools may be.
const CARDS: f64 = 39.0;

/// The left back corner of a tool's block on the cube's top floor.
fn card(s: &Spec, k: usize) -> (f64, f64) {
    let Some(t) = s.tools.get(k) else {
        return (18.0, 14.0);
    };
    let row = |r: u8| s.tools.iter().filter(move |o| o.0 == r).count();
    let most = (0..3).map(row).max().unwrap_or(1).max(4) as f64;
    let before = s.tools[..k].iter().filter(|o| o.0 == t.0).count() as f64;
    (1.6 + CARDS / most * before, 3.0 + 16.0 * f64::from(t.0))
}

/// Turns on one level get a round corner, so a crate can ride through them.
pub fn soften(way: &[P3]) -> Vec<P3> {
    const R: f64 = 3.0;
    let far = |a: P3, b: P3| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
    let mut out = Vec::new();
    for (k, &p) in way.iter().enumerate() {
        if k == 0 || k + 1 == way.len() {
            out.push(p);
            continue;
        }
        let (a, b) = (way[k - 1], way[k + 1]);
        let (l, m) = (far(a, p), far(p, b));
        let flat = a[2] == p[2] && b[2] == p[2] && l > 1e-6 && m > 1e-6;
        let (u, v) = (
            [(a[0] - p[0]) / l, (a[1] - p[1]) / l],
            [(b[0] - p[0]) / m, (b[1] - p[1]) / m],
        );
        if !flat || (u[0] * v[0] + u[1] * v[1]).abs() > 0.5 {
            out.push(p);
            continue;
        }
        let r = R.min(l / 2.0).min(m / 2.0);
        out.extend((0..=6).map(|n| {
            let (s, c) = pen::sin_cos(15.0 * f64::from(n));
            let at = |i: usize| p[i] + r * (u[i] * (1.0 - s) + v[i] * (1.0 - c));
            [at(0), at(1), p[2]]
        }));
    }
    out
}

/// The way from one place to another: along the belts, over the lane, up or down beside it.
fn way(a: P3, b: P3, lane: f64) -> Vec<P3> {
    if a[1] == b[1] && a[2] == b[2] {
        return vec![a, b];
    }
    let mut out = vec![
        a,
        [lane, a[1], a[2]],
        [lane, b[1], a[2]],
        [lane, b[1], b[2]],
        b,
    ];
    out.dedup_by(|p, q| p == q);
    out
}

fn put(solids: &mut Vec<Solid>, parts: Vec<Solid>, at: P3, part: u8) {
    solids.extend(parts.into_iter().map(|p| p.place(at, part)));
}

/// The tools as cards on their floor, as high as what each one weighs; the one picked says its name.
fn cards(p: &mut Plan, s: &Spec, tale: &Story, floor: f64, part: u8) {
    let top = s.tools.iter().map(|t| t.1).fold(1.0, f64::max);
    let most = (0..3)
        .map(|r| s.tools.iter().filter(|t| t.0 == r).count())
        .max()
        .unwrap_or(1)
        .max(4) as f64;
    for (n, t) in s.tools.iter().enumerate() {
        let (x, y) = card(s, n);
        let high = 0.8 + 6.4 * t.1 / top;
        let mine = if n == tale.pick { part } else { CARD };
        p.solids.push(
            cube(
                x,
                y + 3.0,
                floor + 0.2,
                CARDS / most * 0.86,
                0.8,
                high,
                STRIPS[usize::from(t.0) % 3],
            )
            .place([0.0; 3], mine),
        );
        // The others say their names when pointed at.
        if n == tale.pick {
            p.labels.push((
                t.2.clone(),
                [x + CARDS / 2.0 / most * 0.8, y + 3.4, floor + 0.2 + high],
                mine,
                "name",
            ));
        }
    }
}

/// The machines, each on its place, with their names.
fn machines(p: &mut Plan, s: &Spec, tale: &Story, site: &Site, z: &[f64], as_cards: bool) {
    let tools: Vec<(u8, f64)> = s.tools.iter().map(|t| (t.0, t.1)).collect();
    for (k, (kind, _, name)) in s.places.iter().enumerate() {
        let (at, part) = (site.at[k], k as u8 + 1);
        if as_cards && kind == "tools" {
            cards(p, s, tale, z[3], part);
            continue;
        }
        put(
            &mut p.solids,
            parts::machine(kind, &tools, s.strips.len().max(1), tale.pick, &tale.pins),
            at,
            part,
        );
        p.labels.push((
            name.clone(),
            [
                at[0],
                at[1] - 6.7,
                at[2]
                    + if matches!(kind.as_str(), "press" | "stamp") {
                        8.4
                    } else {
                        7.2
                    },
            ],
            part,
            "name",
        ));
        if kind == "far" {
            p.ghosts.push((
                [at[0] - HALF - 0.4, at[1] - 11.4, at[2]],
                [at[0] + HALF + 0.4, at[1] - 2.2, at[2] + 8.0],
                parts::OUT,
            ));
        }
    }
}

/// What stands around them: the model, what is kept, the person and what is planned.
fn around(p: &mut Plan, s: &Spec, site: &Site, you: P3) {
    put(&mut p.solids, parts::model(), site.model, M);
    p.labels.push((
        "Model".into(),
        [site.model[0], site.model[1], site.model[2] + 12.0],
        M,
        "name",
    ));
    let m = site.model;
    p.ghosts.push((
        [m[0] - 7.0, m[1] - 7.0, m[2]],
        [m[0] + 7.0, m[1] + 7.0, m[2] + 14.5],
        parts::MODEL,
    ));
    p.labels.push((
        s.outside.clone(),
        [m[0] - 7.0, m[1] + 7.0, m[2] + 14.5],
        0,
        "far",
    ));
    for (k, name) in s.kept.iter().enumerate() {
        put(&mut p.solids, parts::kept(), site.kept[k], KEPT + k as u8);
        let c = site.kept[k];
        p.labels
            .push((name.clone(), [c[0], c[1], 5.6], KEPT + k as u8, "name"));
    }
    if s.wires.iter().any(|w| w.0 == "you") {
        put(&mut p.solids, parts::person(), you, YOU);
        p.labels
            .push(("You".into(), [you[0], you[1], you[2] + 6.4], YOU, "name"));
    }

    if !s.planned.is_empty() {
        let (x, y, h) = (site.size.0 + 6.0, 1.0, you[2]);
        p.ghosts
            .push(([x, y, h], [x + 9.0, y + 11.0, h + 7.0], parts::STEEL));
        p.labels
            .push((s.planned.clone(), [x + 4.5, y + 5.5, h + 7.0], 0, "far"));
    }
}

/// Where a wire's end stands, by its name in the plan, and the part it belongs to.
fn end_of(name: &str, site: &Site, you: P3) -> (P3, u8) {
    if name == "you" {
        return (you, YOU);
    }
    if let Some(k) = name.strip_prefix('k').and_then(|n| n.parse::<usize>().ok()) {
        let c = site
            .kept
            .get(k.wrapping_sub(1))
            .copied()
            .unwrap_or_default();
        return ([c[0], c[1], 5.7], KEPT + k as u8 - 1);
    }
    let k: usize = name.parse().unwrap_or(1);
    (
        site.at.get(k.wrapping_sub(1)).copied().unwrap_or_default(),
        k as u8,
    )
}

/// One wire, the `n`th: along the plane, or straight down from a machine and across. Each end is a
/// place and whether the person stands there.
fn wire(n: usize, (a, a_is_you): (P3, bool), (b, b_is_you): (P3, bool)) -> Vec<P3> {
    let off = 0.9 * n as f64 - 2.0;
    if a[2] == b[2] {
        let y = AISLE + 0.8 * n as f64 - 1.0;
        let edge = |p: P3, you: bool| {
            if you {
                [p[0], y, p[2]]
            } else {
                [p[0] + off, p[1] - 2.0, p[2]]
            }
        };
        let (p, q) = (edge(a, a_is_you), edge(b, b_is_you));
        vec![p, [p[0], y, p[2]], [q[0], y, q[2]], q]
    } else {
        let (top, low, up) = if a[2] > b[2] {
            (a, b, false)
        } else {
            (b, a, true)
        };
        let mid = low[2] + 1.6 + 0.7 * n as f64;
        let s = [top[0] + off, top[1] - 5.0, top[2]];
        let mut v = vec![
            s,
            [s[0], s[1], mid],
            [low[0], s[1], mid],
            [low[0], low[1], mid],
            [low[0], low[1], low[2]],
        ];
        if up {
            v.reverse();
        }
        v
    }
}

/// Every wire; back come the parts at the ends of each.
fn wires(p: &mut Plan, s: &Spec, site: &Site, you: P3) -> Vec<[u8; 2]> {
    let mut ends = Vec::new();
    for (n, (from, to, kind)) in s.wires.iter().enumerate() {
        let ((a, pa), (b, pb)) = (end_of(from, site, you), end_of(to, site, you));
        let points = wire(n, (a, from == "you"), (b, to == "you"));
        p.wires.push(Wire {
            points,
            kind: kind.clone(),
        });
        ends.push([pa, pb]);
    }

    ends
}

/// The way of a refusal: from the machine that says no to the last place, by the aisle.
fn refusal(a: P3, b: P3) -> Vec<P3> {
    let mut v = vec![
        a,
        [a[0] + 4.0, a[1], a[2]],
        [a[0] + 4.0, AISLE + 2.0, a[2]],
        [a[0] + 4.0, AISLE + 2.0, b[2]],
        [1.6, AISLE + 2.0, b[2]],
        [1.6, b[1], b[2]],
        b,
    ];
    v.dedup_by(|p, q| p == q);
    v
}

/// The legs of a story. A jump to the last place is a refusal, and gets a belt of its own.
fn legs(p: &mut Plan, s: &Spec, tale: &Story, site: &Site, ends: &[[u8; 2]]) {
    let m = site.model;
    let last = s.places.len();
    let out = [m[0], ROWS[0], m[2]];
    let back = [m[0], ROWS[1], m[2]];
    let mut here = 0usize;
    let mut load: Vec<u8> = Vec::new();
    for (n, (place, pack, wires)) in tale.steps.iter().enumerate() {
        let to = |k: usize| site.at[k - 1];
        let way = match (n, here, *place) {
            (0, ..) => vec![[m[0], m[1] - 6.0, m[2]]],
            (_, 0, 0) => vec![[m[0], m[1] - 6.0, m[2]], out],
            (_, 0, k) => way(out, to(k), site.lane),
            (_, k, 0) => {
                let mut v = way(to(k), back, site.lane);
                v.push([m[0], m[1] + 6.0, m[2]]);
                v
            }
            (_, k, j) if j == last && k + 1 < last => {
                let v = refusal(to(k), to(j));
                p.belts.push(Belt {
                    points: v.clone(),
                    side: true,
                });
                v
            }
            (_, k, j) => way(to(k), to(j), site.lane),
        };
        let mut lit = vec![if *place == 0 { M } else { *place as u8 }];
        lit.extend(wires.iter().filter_map(|&w| ends.get(w)).flatten());
        let before = std::mem::replace(&mut load, pack.clone());
        p.legs.push(Leg {
            way: soften(&way),
            load: (
                if n == 0 || (n == 1) {
                    Vec::new()
                } else {
                    before
                },
                pack.clone(),
            ),
            lit,
            wires: wires.clone(),
        });
        here = *place;
    }
}

/// The belt lies where a call that works goes: one line, from the model and back to it.
fn belt(s: &Spec, site: &Site) -> Belt {
    let (m, last) = (site.model, s.places.len());
    let out = [m[0], ROWS[0], m[2]];
    let back = [m[0], ROWS[1], m[2]];
    let mut line = vec![[m[0], m[1] - 6.0, m[2]], out];
    for leg in 0..=last {
        let (a, b) = (
            if leg == 0 { out } else { site.at[leg - 1] },
            if leg == last { back } else { site.at[leg] },
        );
        line.extend(way(a, b, site.lane));
    }
    line.push([m[0], m[1] + 6.0, m[2]]);
    line.dedup_by(|p, q| p == q);
    Belt {
        points: line,
        side: false,
    }
}

pub fn plan(text: &str, draft: u32, story: u32) -> Plan {
    let s = read(text);
    let Some(tale) = s.stories.get(story as usize) else {
        return Plan::default();
    };
    let z: Vec<f64> = if draft == 0 {
        vec![0.0, 25.0]
    } else {
        vec![0.0, 14.0, 28.0, 42.0]
    };
    let site = if draft == 0 {
        factory(&s, z[1])
    } else {
        cube_of(&s, &z, tale.pick)
    };
    let (w, d) = site.size;
    let you = [w + 7.0, AISLE, z[z.len().min(3) - 1]];
    let mut p = Plan {
        levels: z.clone(),
        ..Plan::default()
    };
    p.planes = z.iter().map(|&h| ([0.0, 0.0, h], [w, d, h])).collect();
    // As near a cube as what it holds allows.
    p.hull = ([0.0; 3], [w, d, if draft == 0 { 50.0 } else { 52.0 }]);

    machines(&mut p, &s, tale, &site, &z, draft == 1);
    around(&mut p, &s, &site, you);
    let ends = wires(&mut p, &s, &site, you);
    legs(&mut p, &s, tale, &site, &ends);
    p.belts.push(belt(&s, &site));
    let names: &[&str] = if draft == 0 {
        &["kept", "at work"]
    } else {
        &["kept", "the work", "the checks", "the tools"]
    };
    p.floors = z
        .iter()
        .zip(names)
        .map(|(&h, n)| ((*n).to_owned(), [0.0, d, h]))
        .collect();
    p
}
