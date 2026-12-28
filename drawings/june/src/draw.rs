//! One frame: shapes and names for a camera, a step and how far the step has come.
use crate::geom::{Eye, P3, Solid, cube};
use crate::parts::{JUNE, MODEL, OUT, PAPER, PERSON, PLATE, TOOL};
use crate::plan::{Load, M, P, Plan};
use pen::{BOX, Camera, Pt, along, bounds, edges, num, outline, run, spot, strips};

pub struct Frame {
    pub shapes: Vec<(String, String)>,
    /// Class, place, and whether it shows.
    pub names: Vec<(String, (f64, f64), bool)>,
    /// Blocks that hid one another in a ring: should be none.
    pub rings: usize,
}

pub struct Now {
    pub step: usize,
    /// How far the packet has come on its way, 0 to 1.
    pub t: f64,
    /// A beat from 0 to 1 that lights the model's fins one by one.
    pub beat: f64,
}

fn packet(load: Load, at: P3) -> Solid {
    let [x, y, z] = at;
    let c = |w: f64, h: f64, hue| cube(x - w / 2.0, y - w / 2.0, z + 0.25, w, w, h, hue);
    match load {
        Load::Words => c(1.9, 1.5, PERSON),
        Load::Page => cube(x - 1.2, y - 1.2, z + 0.25, 2.4, 2.4, 0.5, PAPER),
        Load::Ask => c(1.9, 1.5, MODEL),
        Load::Result => c(1.9, 1.5, TOOL),
        Load::Answer | Load::Gone => c(1.9, 1.5, JUNE),
    }
}

/// How bright a solid stands: lit, plain or dim.
fn state(s: &Solid, plan: &Plan, now: &Now) -> &'static str {
    let leg = &plan.legs[now.step];
    let there = now.t >= 0.999;
    if s.part == P && s.nth > 0 {
        let shown = if there || now.step == 0 {
            leg.sheets
        } else {
            plan.legs[now.step - 1].sheets
        };
        if s.nth > shown {
            return " none";
        }
    }
    if now.step == 0 {
        return "";
    }
    if s.part == M && s.nth > 0 && leg.lit.contains(&M) && there {
        return if f64::from(s.nth) <= now.beat * 9.0 + 0.5 {
            " on"
        } else {
            ""
        };
    }
    if s.part > 0 && there && leg.lit.contains(&s.part) {
        " on"
    } else {
        " dim"
    }
}

pub fn draw(plan: &Plan, camera: &Camera, now: &Now) -> Frame {
    let eye = Eye::new(camera.lens());
    let leg = &plan.legs[now.step];
    let (at, gone) = along(&leg.way, if now.step == 0 { 1.0 } else { now.t });
    let load = if now.t >= 0.999 {
        leg.load.1
    } else {
        leg.load.0
    };
    let mut shapes: Vec<(String, String)> = Vec::new();
    let mut rings = 0;

    // Only the outline: no line of the computer's box crosses what stands in it.
    shapes.push(("hull".into(), outline(&eye.lens, plan.hull.0, plan.hull.1)));
    let level = |z: f64| {
        plan.levels
            .iter()
            .rposition(|&l| z >= l - 1e-6)
            .unwrap_or(0)
    };
    let moving = packet(load, at);
    for l in 0..plan.levels.len() {
        let here: Vec<&Solid> = plan.solids.iter().filter(|s| level(s.lo[2]) == l).collect();
        let (plates, mut stand): (Vec<&Solid>, Vec<&Solid>) =
            here.into_iter().partition(|s| s.hue == PLATE);
        for i in eye.order(&plates).0 {
            plane(&mut shapes, &eye, plates[i]);
        }
        for (lo, hi) in plan.ghosts.iter().filter(|g| level(g.0[2]) == l) {
            ghost(&mut shapes, &eye, *lo, *hi);
        }
        for b in plan.belts.iter().filter(|b| level(b.points[0][2]) == l) {
            belt(&mut shapes, &eye, &b.points, b.half, b.side);
        }
        trail(
            &mut shapes,
            &eye,
            &gone,
            |a, b| level(a[2]) == l && (a[2] - b[2]).abs() < 1e-6,
            "way",
        );
        let rides = level(at[2]) == l;
        if rides {
            stand.push(&moving);
        }
        let (order, broken) = eye.order(&stand);
        rings += broken;
        for i in order {
            let s = stand[i];
            let how = if rides && i == stand.len() - 1 {
                if load == Load::Gone { " none" } else { " go" }
            } else {
                state(s, plan, now)
            };
            solid(&mut shapes, &eye, s, how);
        }
        trail(
            &mut shapes,
            &eye,
            &gone,
            |a, b| level(a[2].min(b[2])) == l && (a[2] - b[2]).abs() > 1e-6,
            "way up",
        );
    }
    let (names, leaders) = names(plan, &eye, now);
    shapes.push(("lead".into(), leaders));
    Frame {
        shapes,
        names,
        rings,
    }
}

fn trail(
    shapes: &mut Vec<(String, String)>,
    eye: &Eye,
    gone: &[P3],
    keep: impl Fn(&P3, &P3) -> bool,
    class: &str,
) {
    let mut path = String::new();
    for w in gone.windows(2).filter(|w| keep(&w[0], &w[1])) {
        let up = |p: P3| eye.at([p[0], p[1], p[2] + 0.3]);
        run(&mut path, &[up(w[0]), up(w[1])], false);
    }
    shapes.push((class.into(), path));
}

/// A floor: a clear plane with square corners and nothing on it.
fn plane(shapes: &mut Vec<(String, String)>, eye: &Eye, s: &Solid) {
    let mut path = String::new();
    run(
        &mut path,
        &s.foot()
            .iter()
            .map(|p| eye.at([p.0, p.1, s.hi[2]]))
            .collect::<Vec<_>>(),
        true,
    );
    shapes.push(("wash".into(), path.clone()));
    shapes.push(("rim".into(), path));
}

/// Five shapes, then one for each mark: all that is seen as one outline, drawn wide so that its outer
/// half stays; a side towards x, one towards y, the lid; the grooves.
fn solid(shapes: &mut Vec<(String, String)>, eye: &Eye, s: &Solid, how: &str) {
    let (lo, hi) = (s.lo, s.hi);
    let (mut a, mut b, mut lid, mut cut) =
        (String::new(), String::new(), String::new(), String::new());
    let foot = s.foot();
    if how != " none" {
        for k in 0..foot.len() {
            let (p, q) = (foot[k], foot[(k + 1) % foot.len()]);
            let n = [q.1 - p.1, p.0 - q.0, 0.0];
            if !eye.sees(n) {
                continue;
            }
            let face = [
                eye.at([p.0, p.1, lo[2]]),
                eye.at([q.0, q.1, lo[2]]),
                eye.at([q.0, q.1, hi[2]]),
                eye.at([p.0, p.1, hi[2]]),
            ];
            run(
                if n[0].abs() > n[1].abs() {
                    &mut a
                } else {
                    &mut b
                },
                &face,
                true,
            );
            let across = if s.sides > 0 {
                1
            } else {
                s.cuts[if n[0].abs() > n[1].abs() { 1 } else { 0 }]
            };
            for c in 1..across {
                let t = f64::from(c) / f64::from(across);
                let (x, y) = (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t);
                run(
                    &mut cut,
                    &[eye.at([x, y, lo[2]]), eye.at([x, y, hi[2]])],
                    false,
                );
            }
            for c in 1..s.cuts[2] {
                let z = lo[2] + (hi[2] - lo[2]) * f64::from(c) / f64::from(s.cuts[2]);
                run(
                    &mut cut,
                    &[eye.at([p.0, p.1, z]), eye.at([q.0, q.1, z])],
                    false,
                );
            }
        }
        if eye.sees([0.0, 0.0, 1.0]) {
            let top: Vec<Pt> = foot.iter().map(|p| eye.at([p.0, p.1, hi[2]])).collect();
            run(&mut lid, &top, true);
            for c in 1..s.cuts[0] {
                let x = lo[0] + (hi[0] - lo[0]) * f64::from(c) / f64::from(s.cuts[0]);
                run(
                    &mut cut,
                    &[eye.at([x, lo[1], hi[2]]), eye.at([x, hi[1], hi[2]])],
                    false,
                );
            }
            for c in 1..s.cuts[1] {
                let y = lo[1] + (hi[1] - lo[1]) * f64::from(c) / f64::from(s.cuts[1]);
                run(
                    &mut cut,
                    &[eye.at([lo[0], y, hi[2]]), eye.at([hi[0], y, hi[2]])],
                    false,
                );
            }
        }
    }
    // Wood, steel and the model stand in their light tone; paper is white.
    let h = format!("{} t{}", s.hue, u8::from(matches!(s.hue, 0 | 3 | 5 | 7)));
    shapes.push((format!("halo h{h}{how}"), format!("{a}{b}{lid}")));
    shapes.push((format!("f sx h{h}{how}"), a));
    shapes.push((format!("f sy h{h}{how}"), b));
    shapes.push((format!("f lid h{h}{how}"), lid));
    shapes.push((format!("m det h{h}{how}"), cut));
    for m in &s.marks {
        let mut path = String::new();
        if how != " none" && eye.sees(m.normal) {
            let pts: Vec<Pt> = m.points.iter().map(|&p| eye.at(p)).collect();
            run(&mut path, &pts, true);
        }
        shapes.push((format!("m {} h{h}{how}", m.class), path));
    }
}

fn ghost(shapes: &mut Vec<(String, String)>, eye: &Eye, lo: P3, hi: P3) {
    let floor = [
        [lo[0], lo[1]],
        [hi[0], lo[1]],
        [hi[0], hi[1]],
        [lo[0], hi[1]],
    ]
    .map(|p| eye.at([p[0], p[1], lo[2]]));
    let mut ground = String::new();
    run(&mut ground, &floor, true);
    shapes.push((format!("yard h{OUT}"), ground));
    shapes.push((format!("ghost h{OUT}"), outline(&eye.lens, lo, hi)));
}

/// A belt on the floor: a dark ribbon, its rollers and two rails.
fn belt(shapes: &mut Vec<(String, String)>, eye: &Eye, points: &[P3], half: f64, side: bool) {
    let n = points.len();
    let closed = n > 3 && points[0] == points[n - 1];
    let unit = |a: P3, b: P3| {
        let (x, y) = (b[0] - a[0], b[1] - a[1]);
        let l = (x * x + y * y).sqrt().max(1e-9);
        (x / l, y / l)
    };
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for k in 0..n {
        let into = if k > 0 {
            Some(unit(points[k - 1], points[k]))
        } else if closed {
            Some(unit(points[n - 2], points[0]))
        } else {
            None
        };
        let from = if k + 1 < n {
            Some(unit(points[k], points[k + 1]))
        } else if closed {
            Some(unit(points[0], points[1]))
        } else {
            None
        };
        let (a, b) = (
            into.or(from).unwrap_or((1.0, 0.0)),
            from.or(into).unwrap_or((1.0, 0.0)),
        );
        // The mitre: half the width across each leg, whatever the turn.
        let (nx, ny) = (-(a.1 + b.1), a.0 + b.0);
        let scale = half * 2.0 / (nx * nx + ny * ny).max(1e-9);
        let p = points[k];
        left.push(eye.at([p[0] + nx * scale, p[1] + ny * scale, p[2] + 0.05]));
        right.push(eye.at([p[0] - nx * scale, p[1] - ny * scale, p[2] + 0.05]));
    }
    let (mut bed, mut rails, mut rolls) = (String::new(), String::new(), String::new());
    for k in 0..n - 1 {
        run(
            &mut bed,
            &[left[k], left[k + 1], right[k + 1], right[k]],
            true,
        );
        if side {
            continue;
        }
        let (a, b) = (points[k], points[k + 1]);
        let (u, l) = (
            unit(a, b),
            ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt(),
        );
        let count = (l / 1.3).floor() as u32;
        for r in 1..count {
            let t = l * f64::from(r) / f64::from(count);
            let (x, y, w) = (a[0] + u.0 * t, a[1] + u.1 * t, half * 0.8);
            run(
                &mut rolls,
                &[
                    eye.at([x - u.1 * w, y + u.0 * w, a[2] + 0.05]),
                    eye.at([x + u.1 * w, y - u.0 * w, a[2] + 0.05]),
                ],
                false,
            );
        }
    }
    run(&mut rails, &left, false);
    run(&mut rails, &right, false);
    let s = if side { " side" } else { "" };
    shapes.push((format!("band{s}"), bed));
    shapes.push(("rolls".into(), rolls));
    shapes.push((format!("rails{s}"), rails));
}

const CHAR: f64 = 7.3;

/// Each machine's name over it on a leader line, higher when another stands there; a drawer's
/// name on its front, when the front shows.
fn names(plan: &Plan, eye: &Eye, now: &Now) -> (Vec<(String, Pt, bool)>, String) {
    let lit = |part: u8| now.step > 0 && now.t >= 0.999 && plan.legs[now.step].lit.contains(&part);
    let mut out: Vec<(String, Pt, bool)> = plan
        .labels
        .iter()
        .map(|_| (String::new(), (0.0, 0.0), false))
        .collect();
    let mut taken: Vec<(Pt, Pt)> = Vec::new();
    let mut lines = String::new();
    let free = |taken: &[(Pt, Pt)], c: Pt, h: Pt| {
        !taken
            .iter()
            .any(|(o, k)| (o.0 - c.0).abs() < h.0 + k.0 && (o.1 - c.1).abs() < h.1 + k.1)
    };
    // Lit names choose first, then from the front backwards.
    let mut by: Vec<usize> = (0..plan.labels.len()).collect();
    let depth = |p: P3| (0..3).map(|k| p[k] * eye.dir[k]).sum::<f64>();
    by.sort_by(|&a, &b| {
        let (p, q) = (&plan.labels[a], &plan.labels[b]);
        lit(q.2)
            .cmp(&lit(p.2))
            .then(depth(q.1).total_cmp(&depth(p.1)))
    });
    for i in by {
        let (text, p, part) = &plan.labels[i];
        let drawer = (crate::plan::HABITS..=crate::plan::RECEIPTS).contains(part);
        let c = eye.at(*p);
        let half = (CHAR * text.chars().count() as f64 / 2.0 + 5.0, 9.0);
        let class = format!(
            "{}{}",
            if drawer {
                "tag"
            } else if *part == crate::plan::CLOUD {
                "far"
            } else {
                "name"
            },
            if lit(*part) {
                " on"
            } else if now.step > 0 {
                " dim"
            } else {
                ""
            }
        );
        if drawer {
            let normal = if p[0] >= plan.hull.1[0] - 1e-6 {
                [1.0, 0.0, 0.0]
            } else {
                [0.0, 1.0, 0.0]
            };
            let wide = (eye
                .at([p[0] + 6.0 * normal[1], p[1] + 6.0 * normal[0], p[2]])
                .0
                - c.0)
                .abs();
            let on = eye.sees(normal) && wide > half.0 - 5.0;
            out[i] = (class, (c.0, c.1 + 4.0), on);
            continue;
        }
        let spot = (1..9)
            .map(|k| (c.0, c.1 - 4.0 - 14.0 * f64::from(k)))
            .find(|&s| free(&taken, s, half));
        if let Some(s) = spot {
            taken.push((s, half));
            run(&mut lines, &[(c.0, c.1 - 2.0), (s.0, s.1 + 8.0)], false);
            out[i] = (class, (s.0, s.1 + 4.0), true);
        } else {
            out[i] = (class, c, false);
        }
    }
    let left = plan.floors.iter().map(|(_, p)| {
        // The plate's corner that stands furthest left on the page.
        let (lo, hi) = plan.hull;
        let x1 = p[0].max(hi[0]);
        [[lo[0], p[1]], [lo[0], lo[1]], [x1, p[1]], [x1, lo[1]]]
            .into_iter()
            .map(|q| eye.at([q[0], q[1], p[2]]))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((0.0, 0.0))
    });
    for q in left {
        out.push((
            "layer left".into(),
            (q.0 - 10.0, q.1 + 4.0),
            eye.lens.lid < 0.9,
        ));
    }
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
            .map(|l| l.0)
            .chain(plan.floors.iter().map(|f| f.0));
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
        .flat_map(|&(a, b)| edges(a, b))
        .flat_map(|(a, b)| [a, b]);
    bounds(corners.chain(ghosts).map(|p| eye.at(p)))
}

/// Where things are on the page at the end of a step: a line each with the part and its left, top,
/// right and bottom; the package as part 99, the belts as part 0, the boxes of lines as `BOX`.
pub fn spots(plan: &Plan, camera: &Camera, step: usize) -> String {
    let eye = Eye::new(camera.lens());
    let mut out = String::new();
    let mut say = |part: u8, lo: P3, hi: P3| {
        spot(
            &mut out,
            part,
            bounds(
                edges(lo, hi)
                    .into_iter()
                    .flat_map(|(a, b)| [eye.at(a), eye.at(b)]),
            ),
        )
    };
    let mut parts: std::collections::BTreeMap<u8, (P3, P3)> = Default::default();
    for s in plan.solids.iter().filter(|s| s.part > 0) {
        let at = parts.entry(s.part).or_insert((s.lo, s.hi));
        for k in 0..3 {
            (at.0[k], at.1[k]) = (at.0[k].min(s.lo[k]), at.1[k].max(s.hi[k]));
        }
    }
    for (part, (lo, hi)) in parts {
        say(part, lo, hi);
    }
    let way = &plan.legs[step].way;
    let p = packet(plan.legs[step].load.1, way[way.len() - 1]);
    say(99, p.lo, p.hi);
    for (lo, hi) in std::iter::once(plan.hull).chain(plan.ghosts.iter().copied()) {
        for s in strips(&eye.lens, lo, hi) {
            spot(&mut out, BOX, s);
        }
    }
    out
}
