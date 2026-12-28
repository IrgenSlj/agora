//! One frame: shapes and names for a camera, a step and how far the step has come. Line weights and
//! dashes are classes here; the page gives them the pens of drawing practice.
use crate::geom::{Eye, P3, Solid};
use crate::parts;
use crate::plan::{self, Plan};
use pen::{BOX, Camera, Pt, along, bounds, edges, num, outline, put, run, spot, strips};
use std::borrow::Cow;

pub struct Frame {
    pub shapes: Vec<(String, String)>,
    /// Class, place, and whether it shows.
    pub names: Vec<(String, (f64, f64), bool)>,
    /// Blocks that hid one another in a ring: should be none.
    pub rings: usize,
}

pub struct Now {
    pub step: usize,
    /// How far the package has come on its way, 0 to 1.
    pub t: f64,
    /// How far the machine is in its work once the package is there, 0 to 1.
    pub beat: f64,
}

type Shapes = Vec<(String, String)>;
const LAYERS: usize = 6;
/// Half a belt's width.
const HALF: f64 = 2.05;

/// How far a crate has gone since the start: the belts move with it.
fn gone_by(plan: &Plan, now: &Now) -> f64 {
    let long = |w: &[P3]| {
        w.windows(2)
            .map(|w| {
                (0..3)
                    .map(|k| (w[0][k] - w[1][k]).powi(2))
                    .sum::<f64>()
                    .sqrt()
            })
            .sum::<f64>()
    };
    let before: f64 = plan.legs[..now.step]
        .iter()
        .skip(1)
        .map(|l| long(&l.way))
        .sum();
    before
        + if now.step == 0 {
            0.0
        } else {
            now.t * long(&plan.legs[now.step].way)
        }
}

/// The package: a crate for each layer. While the machine works, what is taken off lifts away first,
/// then what is new settles from above.
fn package(now: &Now, plan: &Plan, at: P3) -> Solid {
    let (was, is) = &plan.legs[now.step].load;
    let same = was.iter().zip(is).take_while(|(a, b)| a == b).count();
    let there = now.t >= 0.999;
    let early = !there || (now.beat < 0.5 && was.len() > same);
    let load = if early { was } else { is };
    let far = if !there {
        0.0
    } else if early {
        9.0 * now.beat
    } else {
        4.0 * (1.0 - now.beat)
    };
    let layers: Vec<(Option<u8>, f64)> = (0..LAYERS)
        .map(|k| (load.get(k).copied(), if k >= same { far } else { 0.0 }))
        .collect();
    let mut p = parts::package(&layers).place(at, PACK);
    if load.is_empty() {
        p.gone = true;
        p.inside.iter_mut().for_each(|i| i.gone = true);
    }
    p
}

/// The part number of the package.
pub const PACK: u8 = 99;

pub fn draw(plan: &Plan, camera: &Camera, now: &Now) -> Frame {
    let eye = Eye::new(camera.lens());
    let leg = &plan.legs[now.step];
    let there = now.step > 0 && now.t >= 0.999;
    let (at, gone) = along(&leg.way, if now.step == 0 { 1.0 } else { now.t });
    let mut shapes: Shapes = Vec::new();
    let mut rings = 0;
    let level = |z: f64| {
        plan.levels
            .iter()
            .rposition(|&l| z >= l - 1e-6)
            .unwrap_or(0)
    };
    let state = |part: u8| {
        if now.step == 0 {
            ""
        } else if there && leg.lit.contains(&part) {
            " on"
        } else {
            " dim"
        }
    };

    // Behind all that stands in it: the line says how far the program reaches and cuts nothing.
    shapes.push(("hull".into(), outline(&eye.lens, plan.hull.0, plan.hull.1)));
    // Only what works is copied and moved.
    let posed: Vec<Cow<Solid>> = plan
        .solids
        .iter()
        .map(|s| {
            if there && leg.lit.contains(&s.part) {
                Cow::Owned(s.pose(now.beat))
            } else {
                Cow::Borrowed(s)
            }
        })
        .collect();
    let moving = package(now, plan, at);
    let by = gone_by(plan, now);
    let saved: Vec<P3> = posed
        .iter()
        .filter(|s| there && s.lo[2] == 0.0 && s.part > plan::YOU && leg.lit.contains(&s.part))
        .map(|s| [(s.lo[0] + s.hi[0]) / 2.0, (s.lo[1] + s.hi[1]) / 2.0, 0.0])
        .collect();
    for l in 0..plan.levels.len() {
        plane(&mut shapes, &eye, plan.planes[l], l == 0, &saved);
        for b in &plan.belts {
            belt(&mut shapes, &eye, &b.points, b.side, plan.levels[l], by);
        }
        for (k, w) in plan.wires.iter().enumerate() {
            let flat = w.points.iter().all(|p| p[2] == w.points[0][2]);
            if flat && level(w.points[0][2]) == l {
                wire(
                    &mut shapes,
                    &eye,
                    &w.points,
                    &w.kind,
                    there && leg.wires.contains(&k),
                );
            }
        }
        trail(&mut shapes, &eye, &gone, |a, b| {
            level(a[2]) == l && (a[2] - b[2]).abs() < 1e-6
        });
        let rides = level(at[2]) == l;
        let mut stand: Vec<&Solid> = posed
            .iter()
            .map(AsRef::as_ref)
            .filter(|s: &&Solid| level(s.lo[2]) == l)
            .collect();
        let fixed = stand.len();
        if rides {
            stand.push(&moving);
        }
        let (order, broken) = eye.order(&stand);
        rings += broken;
        for i in order {
            solid(
                &mut shapes,
                &eye,
                stand[i],
                if i < fixed {
                    state(stand[i].part)
                } else {
                    " go"
                },
                true,
            );
        }
        if !rides {
            // The package keeps its places in the list, so each frame has as many shapes.
            let mut none = Vec::new();
            solid(&mut none, &eye, &moving, "", true);
            shapes.extend(
                none.into_iter()
                    .map(|_| ("f none".to_owned(), String::new())),
            );
        }
        for (lo, hi, hue) in plan.ghosts.iter().filter(|g| level(g.0[2]) == l) {
            shapes.push((format!("ghost h{hue}"), outline(&eye.lens, *lo, *hi)));
        }
        if l == 0 {
            for (k, w) in plan
                .wires
                .iter()
                .enumerate()
                .filter(|(_, w)| w.points.iter().any(|p| p[2] != w.points[0][2]))
            {
                wire(
                    &mut shapes,
                    &eye,
                    &w.points,
                    &w.kind,
                    there && leg.wires.contains(&k),
                );
            }
        }
        trail(&mut shapes, &eye, &gone, |a, b| {
            level(a[2].min(b[2])) == l && (a[2] - b[2]).abs() > 1e-6
        });
    }
    let (names, leaders) = names(plan, &eye, now);
    shapes.push(("lead".into(), leaders));
    Frame {
        shapes,
        names,
        rings,
    }
}

fn trail(shapes: &mut Shapes, eye: &Eye, gone: &[P3], keep: impl Fn(&P3, &P3) -> bool) {
    let mut path = String::new();
    for w in gone.windows(2).filter(|w| keep(&w[0], &w[1])) {
        let up = |p: P3| eye.at([p[0], p[1], p[2] + 0.1]);
        run(&mut path, &[up(w[0]), up(w[1])], false);
    }
    shapes.push(("way".into(), path));
}

fn wire(shapes: &mut Shapes, eye: &Eye, points: &[P3], kind: &str, on: bool) {
    let mut path = String::new();
    let pts: Vec<Pt> = points
        .iter()
        .map(|&p| eye.at([p[0], p[1], p[2] + 0.05]))
        .collect();
    run(&mut path, &pts, false);
    shapes.push((format!("wire {kind}{}", if on { " on" } else { "" }), path));
}

/// The class of a family of colour and its tone.
fn hue(h: u8) -> String {
    format!("h{} t{}", h % 16, h / 16)
}

/// Its shadow on the page: the faces that are seen, as one path. Drawn wide and first, only its outer
/// half stays in sight, and that is the outline of the whole machine.
fn shade(out: &mut String, eye: &Eye, s: &Solid) {
    if s.gone {
        return;
    }
    let foot = s.foot();
    let n = foot.len();
    let (top, low): (Vec<Pt>, Vec<Pt>) = foot
        .iter()
        .map(|p| (eye.at([p.0, p.1, s.hi[2]]), eye.at([p.0, p.1, s.lo[2]])))
        .unzip();
    for k in 0..n {
        let j = (k + 1) % n;
        if eye.sees([foot[j].1 - foot[k].1, foot[k].0 - foot[j].0, 0.0]) {
            run(out, &[low[k], low[j], top[j], top[k]], true);
        }
    }
    run(out, &top, true);
}

/// Two sides, the lid, the edges, then the marks. A pad: its ground, the outline of all that stands on
/// it, then each part.
fn solid(shapes: &mut Shapes, eye: &Eye, s: &Solid, how: &str, alone: bool) {
    let (lo, hi, h) = (s.lo, s.hi, hue(s.hue));
    let foot = s.foot();
    let n = foot.len();
    let face = |k: usize| {
        let (p, q) = (foot[k], foot[(k + 1) % n]);
        [q.1 - p.1, p.0 - q.0, 0.0]
    };
    let top: Vec<Pt> = foot.iter().map(|p| eye.at([p.0, p.1, hi[2]])).collect();
    let low: Vec<Pt> = foot.iter().map(|p| eye.at([p.0, p.1, lo[2]])).collect();
    if !s.inside.is_empty() {
        let (mut ground, mut halo) = (String::new(), String::new());
        if s.part != PACK {
            run(&mut ground, &low, true);
        }
        if !s.gone {
            s.inside.iter().for_each(|i| shade(&mut halo, eye, i));
        }
        shapes.push((format!("ground {h}{how}"), ground));
        shapes.push((format!("halo {h}{how}"), halo));
        let parts: Vec<&Solid> = s.inside.iter().collect();
        for i in eye.order(&parts).0 {
            solid(shapes, eye, parts[i], how, false);
        }
        return;
    }
    if alone {
        let mut halo = String::new();
        shade(&mut halo, eye, s);
        shapes.push((format!("halo {h}{how}"), halo));
    }
    let seen: Vec<bool> = (0..n).map(|k| eye.sees(face(k))).collect();
    let (mut a, mut b, mut lid, mut edge) =
        (String::new(), String::new(), String::new(), String::new());
    if !s.gone {
        // A round wall has no edges of its own; a box and a tooth do.
        let soft = n > 4 && s.teeth == 0;
        for k in 0..n {
            let j = (k + 1) % n;
            if seen[k] {
                let m = face(k);
                run(
                    if m[0].abs() > m[1].abs() {
                        &mut a
                    } else {
                        &mut b
                    },
                    &[low[k], low[j], top[j], top[k]],
                    true,
                );
                run(&mut edge, &[low[k], low[j]], false);
            }
            if (seen[k] != seen[j]) || (!soft && seen[k] && seen[j]) {
                run(&mut edge, &[low[j], top[j]], false);
            }
        }
        if eye.sees([0.0, 0.0, 1.0]) {
            run(&mut lid, &top, true);
            run(&mut edge, &top, true);
        }
    }
    shapes.push((format!("f sx {h}{how}"), a));
    shapes.push((format!("f sy {h}{how}"), b));
    shapes.push((format!("f lid {h}{how}"), lid));
    // The marks of one kind that follow each other are one path.
    let mut k = 0;
    while k < s.marks.len() {
        let class = s.marks[k].class;
        let mut path = String::new();
        while k < s.marks.len() && s.marks[k].class == class {
            let m = &s.marks[k];
            if eye.sees(m.normal) && !s.gone {
                for stroke in &m.strokes {
                    run(
                        &mut path,
                        &stroke.iter().map(|&p| eye.at(p)).collect::<Vec<_>>(),
                        m.shut,
                    );
                }
            }
            k += 1;
        }
        shapes.push((format!("m {class} {h}{how}"), path));
    }
    shapes.push((format!("edge {h}{how}"), edge));
}

/// A clear plane with square corners. Under the floor it carries data points, filled where something is
/// written; a floor where work is done carries nothing of its own.
fn plane(shapes: &mut Shapes, eye: &Eye, (lo, hi): (P3, P3), data: bool, saved: &[P3]) {
    let (mut wash, mut points, mut fresh) = (String::new(), String::new(), String::new());
    let z = lo[2];
    run(
        &mut wash,
        &[
            [lo[0], lo[1], z],
            [hi[0], lo[1], z],
            [hi[0], hi[1], z],
            [lo[0], hi[1], z],
        ]
        .map(|p| eye.at(p)),
        true,
    );
    if data {
        let steps = |k: usize| {
            (0..)
                .map(|n| 2.0 + 2.0 * f64::from(n))
                .take_while(move |v| *v < hi[k] - 1.0)
        };
        for x in steps(0) {
            for y in steps(1) {
                let near = saved
                    .iter()
                    .any(|s| (s[0] - x).abs().max((s[1] - y).abs()) < 7.5);
                let to = if near { &mut fresh } else { &mut points };
                put(to, 'M', eye.at([x, y, z]));
                to.push_str("h0");
            }
        }
    }
    shapes.push(("wash".into(), wash.clone()));
    shapes.push(("points".into(), points));
    shapes.push(("points on h5".into(), fresh));
    // The lowest floor is the cube's own bottom: its outline is drawn already.
    shapes.push(("rim".into(), if data { String::new() } else { wash }));
}

/// A belt on one level: a band between two rails, and arrows on it that move with the package; or a
/// single track for what is refused. Between two levels, the rails of a lift.
fn belt(shapes: &mut Shapes, eye: &Eye, points: &[P3], side: bool, z: f64, by: f64) {
    const STEP: f64 = 3.0;
    let (mut band, mut rails, mut rolls) = (String::new(), String::new(), String::new());
    let dir = |a: P3, b: P3| {
        let l = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2))
            .sqrt()
            .max(1e-9);
        ((b[0] - a[0]) / l, (b[1] - a[1]) / l, l)
    };
    // Pieces on this level that do not turn back on themselves.
    let mut runs: Vec<Vec<P3>> = Vec::new();
    for w in points
        .windows(2)
        .filter(|w| w[0] != w[1] && w[0][2] == z && w[1][2] == z)
    {
        let on = runs.last().is_some_and(|r: &Vec<P3>| {
            let (p, q) = (dir(r[r.len() - 2], r[r.len() - 1]), dir(w[0], w[1]));
            r[r.len() - 1] == w[0] && p.0 * q.0 + p.1 * q.1 > -0.5
        });
        if on {
            runs.last_mut().unwrap().push(w[1])
        } else {
            runs.push(vec![w[0], w[1]])
        }
    }
    for r in &runs {
        let mut r = plan::soften(r);
        r.dedup_by(|a, b| dir(*a, *b).2 < 1e-6);
        if side {
            run(
                &mut rails,
                &r.iter().map(|p| eye.at(*p)).collect::<Vec<_>>(),
                false,
            );
            continue;
        }
        let rail = |k: f64| -> Vec<Pt> {
            (0..r.len())
                .map(|i| {
                    let (a, b) = (
                        dir(r[i.saturating_sub(1)], r[i.max(1)]),
                        dir(r[i.min(r.len() - 2)], r[(i + 1).min(r.len() - 1)]),
                    );
                    let (x, y) = (a.0 + b.0, a.1 + b.1);
                    let l = (x * x + y * y).sqrt().max(1e-9);
                    eye.at([r[i][0] - y / l * k, r[i][1] + x / l * k, z])
                })
                .collect()
        };
        let (left, mut right) = (rail(HALF), rail(-HALF));
        run(&mut rails, &left, false);
        run(&mut rails, &right, false);
        right.reverse();
        run(&mut band, &[left, right].concat(), true);
        let mut at = by % STEP;
        for w in r.windows(2) {
            let (u, v, l) = dir(w[0], w[1]);
            while at < l {
                let on = |f: f64, k: f64| {
                    eye.at([
                        w[0][0] + u * (at + f) - v * k,
                        w[0][1] + v * (at + f) + u * k,
                        z,
                    ])
                };
                run(
                    &mut rolls,
                    &[on(-0.55, 1.35), on(0.25, 0.0), on(-0.55, -1.35)],
                    false,
                );
                at += STEP;
            }
            at -= l;
        }
    }
    for w in points
        .windows(2)
        .filter(|w| w[0][2] != w[1][2] && w[0][2].min(w[1][2]) == z)
    {
        for k in [HALF, -HALF] {
            run(
                &mut rails,
                &[
                    eye.at([w[0][0], w[0][1] + k, w[0][2]]),
                    eye.at([w[1][0], w[1][1] + k, w[1][2]]),
                ],
                false,
            );
        }
    }
    let s = if side { " side" } else { "" };
    shapes.push(("band".into(), band));
    shapes.push(("rolls".into(), rolls));
    shapes.push((format!("rails{s}"), rails));
}

/// Where things are on the page once the step's package is there: a line each with the part and its
/// left, top, right and bottom; the belts as part 0, in small pieces. The page finds room between them.
pub fn spots(plan: &Plan, camera: &Camera, step: usize) -> String {
    let eye = Eye::new(camera.lens());
    let mut out = String::new();
    let mut say =
        |part: u8, points: &[P3]| spot(&mut out, part, bounds(points.iter().map(|&p| eye.at(p))));
    for s in &plan.solids {
        say(
            s.part,
            &edges(s.lo, s.hi)
                .into_iter()
                .flat_map(|(a, b)| [a, b])
                .collect::<Vec<_>>(),
        );
    }
    let now = Now {
        step,
        t: 1.0,
        beat: 1.0,
    };
    let way = &plan.legs[step].way;
    let p = package(&now, plan, way[way.len() - 1]);
    say(
        PACK,
        &edges(p.lo, p.hi)
            .into_iter()
            .flat_map(|(a, b)| [a, b])
            .collect::<Vec<_>>(),
    );
    for w in plan.belts.iter().flat_map(|b| b.points.windows(2)) {
        let n = ((0..3).map(|k| (w[0][k] - w[1][k]).abs()).sum::<f64>() / 5.0)
            .ceil()
            .max(1.0) as u32;
        for k in 0..n {
            let on = |t: f64| [0, 1, 2].map(|i| w[0][i] + (w[1][i] - w[0][i]) * t / f64::from(n));
            say(0, &[on(f64::from(k)), on(f64::from(k + 1))]);
        }
    }
    for (lo, hi) in std::iter::once(plan.hull).chain(plan.ghosts.iter().map(|g| (g.0, g.1))) {
        for s in strips(&eye.lens, lo, hi) {
            spot(&mut out, BOX, s);
        }
    }
    out
}

const CHAR: f64 = 7.3;

/// Each name over its machine on a leader line, higher when another stands there.
fn names(plan: &Plan, eye: &Eye, now: &Now) -> (Vec<(String, Pt, bool)>, String) {
    let lit = |part: u8| {
        part > 0 && now.step > 0 && now.t >= 0.999 && plan.legs[now.step].lit.contains(&part)
    };
    let mut out: Vec<(String, Pt, bool)> = plan
        .labels
        .iter()
        .map(|_| (String::new(), (0.0, 0.0), false))
        .collect();
    let mut taken: Vec<(Pt, Pt)> = Vec::new();
    let mut floors = Vec::new();
    for (text, p) in &plan.floors {
        let (lo, hi) = plan.hull;
        let q = [
            [lo[0], lo[1]],
            [lo[0], hi[1]],
            [hi[0], lo[1]],
            [hi[0], hi[1]],
        ]
        .into_iter()
        .map(|q| eye.at([q[0], q[1], p[2]]))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap_or((0.0, 0.0));
        let at = (q.0 + 12.0, q.1 + 4.0);
        let half = CHAR * text.chars().count() as f64 / 2.0;
        taken.push(((at.0 + half, at.1 - 4.0), (half, 9.0)));
        floors.push(("layer".into(), at, eye.lens.lid < 0.9));
    }
    let mut lines = String::new();
    let mut by: Vec<usize> = (0..plan.labels.len()).collect();
    let depth = |p: P3| (0..3).map(|k| p[k] * eye.dir[k]).sum::<f64>();
    by.sort_by(|&a, &b| {
        let (p, q) = (&plan.labels[a], &plan.labels[b]);
        lit(q.2)
            .cmp(&lit(p.2))
            .then(depth(q.1).total_cmp(&depth(p.1)))
    });
    for i in by {
        let (text, p, part, class) = &plan.labels[i];
        let c = eye.at(*p);
        let half = (CHAR * text.chars().count() as f64 / 2.0 + 5.0, 9.0);
        let class = format!(
            "{class}{}",
            if lit(*part) {
                " on"
            } else if now.step > 0 {
                " dim"
            } else {
                ""
            }
        );
        let free = |s: &Pt| {
            !taken
                .iter()
                .any(|(o, k)| (o.0 - s.0).abs() < half.0 + k.0 && (o.1 - s.1).abs() < half.1 + k.1)
        };
        let spot = (1..9)
            .map(|k| (c.0, c.1 - 4.0 - 14.0 * f64::from(k)))
            .find(free);
        out[i] = match spot {
            Some(s) => {
                taken.push((s, half));
                run(&mut lines, &[(c.0, c.1), (s.0, s.1 + 8.0)], false);
                (class, (s.0, s.1 + 4.0), true)
            }
            None => (class, c, false),
        };
    }
    out.extend(floors);
    (out, lines)
}

impl Frame {
    pub fn svg(&self, plan: &Plan) -> String {
        let mut out = String::new();
        for (class, path) in &self.shapes {
            out.push_str(&format!("<path class=\"{class}\" d=\"{path}\"/>\n"));
        }
        let texts = plan
            .labels
            .iter()
            .map(|l| &l.0)
            .chain(plan.floors.iter().map(|f| &f.0));
        for ((class, at, on), text) in self.names.iter().zip(texts) {
            let mut line = format!(
                "<text class=\"{class}{}\" x=\"",
                if *on { "" } else { " off" }
            );
            num(&mut line, at.0);
            line.push_str("\" y=\"");
            num(&mut line, at.1);
            out.push_str(&format!("{line}\">{text}</text>\n"));
        }
        out
    }
    pub fn patch(&self) -> String {
        let mut out = String::new();
        for (class, path) in &self.shapes {
            out.push_str(class);
            out.push('\t');
            out.push_str(path);
            out.push('\n');
        }
        for (class, at, on) in &self.names {
            out.push_str(class);
            out.push_str(if *on { "\t" } else { " off\t" });
            num(&mut out, at.0);
            out.push('\t');
            num(&mut out, at.1);
            out.push('\n');
        }
        out
    }
}

/// The plan's reach on the page for a camera with zoom 1 and no shift: left, top, right, bottom.
pub fn reach(plan: &Plan, yaw: f64, pitch: f64) -> [f64; 4] {
    let eye = Eye::new(
        Camera {
            yaw,
            pitch,
            zoom: 1.0,
            pan: (0.0, 0.0),
        }
        .lens(),
    );
    let (lo, hi) = plan.hull;
    let corners = edges(lo, hi).into_iter().flat_map(|(a, b)| [a, b]);
    let ghosts = plan
        .ghosts
        .iter()
        .flat_map(|&(a, b, _)| edges(a, b))
        .flat_map(|(a, b)| [a, b]);
    bounds(corners.chain(ghosts).map(|p| eye.at(p)))
}
