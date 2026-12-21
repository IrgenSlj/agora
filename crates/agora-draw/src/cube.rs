//! The cube page: every crate on a layer is a block on its floor, one strip per repository.
//! This is the still picture: one view, no script, names where they fit at the still zoom. Rust
//! places and projects everything (`agora-layout`); this module only writes the SVG and the text.
//! Each crate carries its colour in every colour mode; the section's class picks the mode.

use crate::text::{esc, plural};
use agora_graph::Graph;
use agora_layout::{
    Block, Cube, CubeLayout, FLOORS, Group, MIX, NAME_PX, Projection, Rect, Role, SIDE, STILL_ZOOM,
    Size, View, floor_gap,
};
use agora_model::{Node, Vocab};
use std::collections::BTreeMap;
use std::fmt::Write;

/// The cube page's styles and its main content.
pub(crate) fn page(graph: &Graph, vocab: &Vocab, public: bool) -> (String, String) {
    let cube = Cube::build(graph);
    let mut css = css();
    css.push_str(&theme());
    css.push_str(&paint(&cube, public));
    (css, section(graph, vocab, &cube, public))
}

/// The colour modes' colours from `theme.json`: dark by default, light when the reader asks.
fn theme() -> String {
    let cube = agora_model::theme("cube");
    let vars = |mode: &str| -> String {
        let colours = cube
            .get(mode)
            .and_then(agora_model::Value::as_object)
            .expect("the theme has cube colours for each mode");
        colours
            .iter()
            .map(|(k, v)| format!("--{k}:{};", v.as_str().expect("embedded CSS colour")))
            .collect()
    };
    format!(
        ":root{{{}}}\n@media (prefers-color-scheme:light),print{{\n:root{{{}}}\n}}\n",
        vars("dark"),
        vars("light")
    )
}

/// Each crate's colour in each mode, as a class its block and its uses share (a use takes its
/// user's repository colour, and a neutral one in other modes): repository, role, reach (a ramp to the crate most depended on) and balance (a ramp to 0.8 from the line).
/// The public page leaves out balance: it needs item kinds, which the public page does not hold.
fn paint(cube: &Cube, public: bool) -> String {
    let most = cube.parts.iter().map(|p| p.reach).max().unwrap_or(0).max(1);
    let mut out = String::new();
    for (i, p) in cube.parts.iter().enumerate() {
        let reach = (p.reach as f64 / most as f64).sqrt() * 100.0;
        let _ = write!(
            out,
            ".i{i}{{--c-repo:var(--repo{});--c-role:var(--role-{});--c-reach:color-mix(in srgb,var(--reach-high) {reach:.0}%,var(--reach-low))",
            p.repo % 4,
            p.role.id()
        );
        if !public {
            match p.balance {
                Some(b) => {
                    let off = (b / 0.8).clamp(0.0, 1.0) * 100.0;
                    let _ = write!(
                        out,
                        ";--c-balance:color-mix(in srgb,var(--balance-off) {off:.0}%,var(--balance-on))"
                    );
                }
                None => out.push_str(";--c-balance:var(--balance-none)"),
            }
        }
        out.push_str("}\n");
    }
    out
}

/// The cube's styles. Text is sized in page units for the still zoom, so a name that fits its
/// block at that zoom fits it at any zoom.
fn css() -> String {
    let px = |screen: f64| format!("{:.1}px", screen / STILL_ZOOM);
    format!(
        "\
svg.cube{{display:block;width:100%;height:auto;max-height:88vh}}
svg.cube .pl{{fill:var(--panel);fill-opacity:.55;stroke:var(--faint);stroke-width:.9;stroke-dasharray:7 5}}
svg.cube .vp{{fill:var(--panel);fill-opacity:.2;stroke:var(--line);stroke-width:.7;stroke-dasharray:3 5}}
svg.cube .layer{{fill:var(--dim);font-size:{}}}
svg.cube .f{{fill:var(--series);stroke:var(--bg);stroke-opacity:.5;stroke-width:.5}}
svg.cube .lid{{filter:brightness(1.18)}}
svg.cube .sx{{filter:brightness(.78)}}
svg.cube .sy{{filter:brightness(.6)}}
svg.cube.v-front .sy,svg.cube.v-side .sx{{filter:brightness(1.05)}}
svg.cube .gl{{fill:var(--bg);fill-opacity:.55;text-anchor:middle}}
svg.cube .ln{{font-size:{};text-anchor:middle;dominant-baseline:central;fill:var(--text);paint-order:stroke;stroke:var(--bg);stroke-opacity:.75;stroke-width:{}}}
svg.cube :is(.c,.u){{--series:var(--c-repo)}}
.m-role svg.cube .c{{--series:var(--c-role)}}
.m-reach svg.cube .c{{--series:var(--c-reach)}}
.m-balance svg.cube .c{{--series:var(--c-balance)}}
#cube:not(.m-repo) svg.cube .u{{--series:var(--dim)}}
.m-mix svg.cube .c .k0{{--series:var(--mix-types)}}
.m-mix svg.cube .c .k1{{--series:var(--mix-functions)}}
.m-mix svg.cube .c .k2{{--series:var(--mix-constants)}}
.m-mix svg.cube .c .k3{{--series:var(--mix-traits)}}
#cube .lg{{display:none}}
#cube.m-repo .lg-repo,#cube.m-role .lg-role,#cube.m-reach .lg-reach,#cube.m-balance .lg-balance,#cube.m-mix .lg-mix{{display:block}}
.sw{{display:inline-block;width:.9em;height:.9em;margin:0 4px 0 12px;vertical-align:-.1em;border-radius:2px;background:var(--series)}}
svg.cube .u{{fill:none;stroke:var(--series);stroke-width:.9;stroke-opacity:.45}}
svg.cube .up{{fill:none;stroke:var(--fail);stroke-width:2.6}}
svg.cube .dist{{fill:var(--series);font-size:{};font-weight:bold;text-anchor:middle;paint-order:stroke;stroke:var(--bg);stroke-width:4px}}
svg.cube .edge{{stroke:var(--dim);stroke-width:1;stroke-dasharray:6 5}}
svg.cube .edge.hid{{stroke-opacity:.35}}
table.parts{{border-collapse:collapse;margin:4px 0 0}}
table.parts td{{padding:1px 12px 1px 0;vertical-align:top}}
table.parts td.r{{text-align:right;color:var(--dim)}}
dl.roles{{margin:8px 0 0}}
",
        px(13.0),
        px(NAME_PX),
        px(2.4),
        px(15.0),
    )
}

/// The cube section and the text that stands for it: one still view, then what each crate is
/// for, floor by floor.
fn section(graph: &Graph, vocab: &Vocab, cube: &Cube, public: bool) -> String {
    let nodes: Vec<&Node> = cube
        .parts
        .iter()
        .map(|p| {
            graph
                .node(&p.id)
                .expect("every part is a crate of the graph")
        })
        .collect();
    let mut out = String::from("<section id=\"cube\" class=\"m-repo\">\n<h2>CUBE</h2>\n");
    if cube.parts.is_empty() {
        out.push_str("<p class=\"hint\">No crate has a layer from L0 to L7 yet.</p>\n");
    } else {
        let (size, group, view) = (Size::Items, Group::Repo, View::Iso);
        let layout = cube.layout(size, group);
        let picture = Picture {
            graph,
            vocab,
            cube,
            nodes: &nodes,
            labels: nodes.iter().map(|n| label(vocab, n)).collect(),
            layout: &layout,
            proj: Projection::new(view),
            size,
            public,
        };
        out.push_str("<div class=\"scroll\">\n");
        out.push_str(&picture.svg());
        out.push_str("</div>\n");
        out.push_str(&legend(vocab, cube, &nodes, public));
    }
    if !cube.off_floor.is_empty() {
        let names: Vec<&str> = cube
            .off_floor
            .iter()
            .filter_map(|id| graph.node(id))
            .map(|n| n.name.as_str())
            .collect();
        let (have, stand) = if names.len() == 1 {
            ("has", "stands")
        } else {
            ("have", "stand")
        };
        let _ = writeln!(
            out,
            "<p class=\"note\">{} {have} no layer from L0 to L7 and {stand} outside the cube: {}.</p>",
            plural(names.len(), "crate", "crates"),
            esc(&names.join(", "))
        );
    }
    out.push_str("</section>\n");
    out.push_str(&summary(vocab, cube, &nodes, public));
    out
}

/// A crate's name on its block: its kind's glyph, then its name.
fn label(vocab: &Vocab, node: &Node) -> String {
    match vocab.kind(&node.kind) {
        Some(k) if !k.glyph.is_empty() => format!("{} {}", k.glyph, node.name),
        _ => node.name.clone(),
    }
}

fn glyph<'v>(vocab: &'v Vocab, node: &Node) -> &'v str {
    vocab.kind(&node.kind).map_or("", |k| k.glyph.as_str())
}

fn poly(out: &mut String, points: &[(f64, f64)], class: &str) {
    let points: Vec<String> = points
        .iter()
        .map(|(x, y)| format!("{x:.1},{y:.1}"))
        .collect();
    let _ = write!(
        out,
        "<polygon points=\"{}\" class=\"{class}\"/>",
        points.join(" ")
    );
}

/// One view of the cube for one size and grouping, with what it needs to draw it.
struct Picture<'a> {
    graph: &'a Graph,
    vocab: &'a Vocab,
    cube: &'a Cube,
    /// Each part's node, in the cube's order.
    nodes: &'a [&'a Node],
    /// Each part's name on its block.
    labels: Vec<String>,
    layout: &'a CubeLayout,
    proj: Projection,
    size: Size,
    public: bool,
}

impl Picture<'_> {
    /// The view as SVG: floors and walls behind everything, then floor by floor its uses and its
    /// blocks, far first; strip names and the cube's edges on top.
    fn svg(&self) -> String {
        let Picture {
            graph,
            vocab,
            cube,
            nodes,
            layout,
            proj,
            ..
        } = self;
        let view = proj.view;
        let at = |x: f64, y: f64, z: f64| proj.at(x, y, z);
        let blocks = &layout.blocks;
        let chars: Vec<usize> = self.labels.iter().map(|l| l.chars().count()).collect();
        let names = proj.names(blocks, &chars);
        let gap = floor_gap();
        let strips = layout.strips.len();
        let walls = &layout.walls;

        // Uses between two crates on the floors, each once.
        let index: BTreeMap<&agora_model::NodeId, usize> = cube
            .parts
            .iter()
            .enumerate()
            .map(|(i, p)| (&p.id, i))
            .collect();
        let mut uses: Vec<(usize, usize)> = Vec::new();
        for (a, p) in cube.parts.iter().enumerate() {
            for id in graph.uses(&p.id) {
                if let Some(&b) = index.get(id)
                    && b != a
                {
                    uses.push((a, b));
                }
            }
        }
        uses.sort_unstable();
        uses.dedup();

        let [bx, by, bw, bh] = proj.cube_box();
        let mut out = format!(
            "<svg class=\"cube v-{}\" viewBox=\"{bx:.0} {by:.0} {bw:.0} {bh:.0}\" role=\"img\" aria-labelledby=\"cube-title\">\n\
<title id=\"cube-title\">Every crate on a layer as a block on its floor, one strip per repository</title>\n\
<defs><marker id=\"cube-up\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto-start-reverse\"><path d=\"M0,0 L10,5 L0,10 z\" class=\"head\"/></marker></defs>\n",
            view.id()
        );

        // Floors and walls first, so no floor veils the blocks below it.
        for l in 0..FLOORS {
            let z = f64::from(l) * gap;
            for d in 0..strips {
                let (x0, x1) = (walls[d], walls[d + 1]);
                poly(
                    &mut out,
                    &[
                        at(x0, 0.0, z),
                        at(x1, 0.0, z),
                        at(x1, SIDE, z),
                        at(x0, SIDE, z),
                    ],
                    "pl",
                );
            }
            for &x in &walls[1..strips] {
                poly(
                    &mut out,
                    &[
                        at(x, 0.0, z),
                        at(x, SIDE, z),
                        at(x, SIDE, z + gap),
                        at(x, 0.0, z + gap),
                    ],
                    "vp",
                );
            }
        }
        out.push('\n');

        let order = proj.draw_order(blocks);
        for l in 0..FLOORS {
            let z = f64::from(l) * gap;
            if view != View::Top {
                let (lx, ly) = at(0.0, SIDE, z);
                let name = vocab.layer(l).map_or("", |d| d.name.as_str());
                let _ = writeln!(
                    out,
                    "<text x=\"{:.1}\" y=\"{:.1}\" class=\"layer\" text-anchor=\"end\">L{l}<title>L{l} {}</title></text>",
                    lx - 8.0,
                    ly + 4.0,
                    esc(name)
                );
            }
            // Uses whose lower end stands on this floor.
            for &(a, b) in &uses {
                let (pa, pb) = (&blocks[a], &blocks[b]);
                if pa.floor.min(pb.floor) != l {
                    continue;
                }
                let (x1, y1) = at(pa.x + pa.side / 2.0, pa.y + pa.side / 2.0, pa.z);
                let (x2, y2) = at(pb.x + pb.side / 2.0, pb.y + pb.side / 2.0, pb.z + pb.height);
                let up = pb.floor > pa.floor;
                let (mx, my) = (
                    (x1 + x2) / 2.0 + if up { 50.0 } else { -24.0 },
                    (y1 + y2) / 2.0,
                );
                let (class, end, why) = if up {
                    ("up", " marker-end=\"url(#cube-up)\"", ", a higher layer")
                } else {
                    ("u", "", "")
                };
                let _ = writeln!(
                    out,
                    "<path d=\"M{x1:.1},{y1:.1} Q{mx:.1},{my:.1} {x2:.1},{y2:.1}\" class=\"{class} i{a}\"{end}><title>{} uses {}{why}</title></path>",
                    esc(&nodes[a].name),
                    esc(&nodes[b].name)
                );
            }
            for &i in order.iter().filter(|&&i| blocks[i].floor == l) {
                self.block(&mut out, i, names[i].shows_still());
            }
        }

        // Strip names above the cube's back edge; a side view looks along them.
        if view != View::Side {
            for (k, name) in layout.strips.iter().enumerate() {
                let (tx, ty) = at((walls[k] + walls[k + 1]) / 2.0, 0.0, SIDE);
                let _ = writeln!(
                    out,
                    "<text x=\"{tx:.1}\" y=\"{:.1}\" class=\"dist\" style=\"--series:var(--repo{})\">{}</text>",
                    ty - 8.0,
                    k % 4,
                    esc(name)
                );
            }
        }
        // The cube's twelve edges; the three that meet at the far corner are fainter.
        for (a, b) in [
            ((0, 0, 0), (1, 0, 0)),
            ((0, 0, 0), (0, 1, 0)),
            ((0, 0, 0), (0, 0, 1)),
            ((1, 0, 0), (1, 1, 0)),
            ((0, 1, 0), (1, 1, 0)),
            ((1, 0, 0), (1, 0, 1)),
            ((0, 1, 0), (0, 1, 1)),
            ((1, 1, 0), (1, 1, 1)),
            ((0, 0, 1), (1, 0, 1)),
            ((0, 0, 1), (0, 1, 1)),
            ((1, 0, 1), (1, 1, 1)),
            ((0, 1, 1), (1, 1, 1)),
        ] {
            let corner = |(x, y, z): (u8, u8, u8)| {
                at(
                    f64::from(x) * SIDE,
                    f64::from(y) * SIDE,
                    f64::from(z) * SIDE,
                )
            };
            let ((x1, y1), (x2, y2)) = (corner(a), corner(b));
            let hid = if a == (0, 0, 0) { " hid" } else { "" };
            let _ = write!(
                out,
                "<line x1=\"{x1:.1}\" y1=\"{y1:.1}\" x2=\"{x2:.1}\" y2=\"{y2:.1}\" class=\"edge{hid}\"/>"
            );
        }
        out.push_str("\n</svg>\n");
        out
    }

    /// One block: its faces cut into its files, then its name if it shows, else its kind's glyph.
    fn block(&self, out: &mut String, i: usize, named: bool) {
        let Picture {
            cube,
            nodes,
            labels,
            vocab,
            proj,
            ..
        } = self;
        let b: &Block = &self.layout.blocks[i];
        let part = &cube.parts[i];
        let node = nodes[i];
        let at = |x: f64, y: f64, z: f64| proj.at(x, y, z);
        let layer = vocab.layer(part.floor).map_or("", |d| d.name.as_str());
        let mut tip = format!(
            "{}\nL{} {layer} · {} · {}",
            labels[i],
            part.floor,
            cube.repos[part.repo],
            part.role.id()
        );
        // Only the counts the scan found: a crate whose source was not read has none.
        let counts: Vec<String> = [
            (part.items, "item", "items"),
            (part.lines, "line", "lines"),
            (part.files.len(), "file", "files"),
        ]
        .into_iter()
        .filter(|&(n, _, _)| n > 0 && !self.public)
        .map(|(n, one, many)| plural(n, one, many))
        .collect();
        if !counts.is_empty() {
            let _ = write!(tip, "\n{}", counts.join(", "));
        }
        let _ = write!(out, "<g class=\"c i{i}\"><title>{}</title>", esc(&tip));
        let (x, y, z, sd, h) = (b.x, b.y, b.z, b.side, b.height);
        // Each cell carries its file's main kind for the item-mix mode.
        let mut cells: Vec<(String, Rect)> = part
            .cut(self.size, b)
            .into_iter()
            .map(|(f, r)| {
                let kind = part.files[f]
                    .most()
                    .map_or(String::new(), |k| format!(" k{k}"));
                (kind, r)
            })
            .collect();
        if cells.is_empty() {
            cells.push((String::new(), Rect { x, y, w: sd, d: sd }));
        }
        let view = proj.view;
        for (kind, r) in cells {
            let class = |face: &str| format!("f {face}{kind}");
            let east = (r.x + r.w - (x + sd)).abs() < 1e-6;
            let south = (r.y + r.d - (y + sd)).abs() < 1e-6;
            if matches!(view, View::Iso | View::Side) && east {
                poly(
                    out,
                    &[
                        at(x + sd, r.y, z),
                        at(x + sd, r.y + r.d, z),
                        at(x + sd, r.y + r.d, z + h),
                        at(x + sd, r.y, z + h),
                    ],
                    &class("sx"),
                );
            }
            if matches!(view, View::Iso | View::Front) && south {
                poly(
                    out,
                    &[
                        at(r.x, y + sd, z),
                        at(r.x + r.w, y + sd, z),
                        at(r.x + r.w, y + sd, z + h),
                        at(r.x, y + sd, z + h),
                    ],
                    &class("sy"),
                );
            }
            if matches!(view, View::Iso | View::Top) {
                poly(
                    out,
                    &[
                        at(r.x, r.y, z + h),
                        at(r.x + r.w, r.y, z + h),
                        at(r.x + r.w, r.y + r.d, z + h),
                        at(r.x, r.y + r.d, z + h),
                    ],
                    &class("lid"),
                );
            }
        }
        if named {
            let (nx, ny) = proj.anchor(b);
            let _ = write!(
                out,
                "<text x=\"{nx:.1}\" y=\"{ny:.1}\" class=\"ln\">{}</text>",
                esc(&labels[i])
            );
        } else if sd > 0.9
            && matches!(view, View::Iso | View::Top)
            && !glyph(vocab, node).is_empty()
        {
            let (gx, gy) = at(x + sd / 2.0, y + sd / 2.0, z + h);
            let _ = write!(
                out,
                "<text x=\"{gx:.1}\" y=\"{:.1}\" class=\"gl\" font-size=\"{:.0}\">{}</text>",
                gy + 4.0,
                (5.0 + sd * 2.2).min(22.0),
                glyph(vocab, node)
            );
        }
        out.push_str("</g>\n");
    }
}

/// What the picture's marks mean, then one line for each colour mode; the section's class
/// shows the line of the mode in use.
fn legend(vocab: &Vocab, cube: &Cube, nodes: &[&Node], public: bool) -> String {
    let mut kinds: Vec<String> = Vec::new();
    for k in &vocab.kinds {
        if !k.glyph.is_empty() && nodes.iter().any(|n| n.kind == k.id) {
            kinds.push(format!("{} {}", k.glyph, k.label));
        }
    }
    let size = if public {
        "every block the same size (the public page holds no counts)"
    } else {
        "footprint = items, height = files, faces cut into files"
    };
    let mut out = format!(
        "<p class=\"legend\">Floors are layers, strips are repositories; {size}. \
A line joins a crate to each crate it uses; a red arrow points up the layers. \
A name shows where it fits; hover a block for its name.</p>\n"
    );
    if !kinds.is_empty() {
        let _ = writeln!(out, "<p class=\"legend\">{}</p>", esc(&kinds.join(" · ")));
    }
    let sw = |var: &str, name: &str| {
        format!(
            "<i class=\"sw\" style=\"--series:var(--{var})\"></i>{}",
            esc(name)
        )
    };
    let repos: String = cube
        .repos
        .iter()
        .enumerate()
        .map(|(r, name)| sw(&format!("repo{}", r % 4), name))
        .collect();
    let roles: String = Role::ALL
        .iter()
        .filter(|r| cube.parts.iter().any(|p| p.role == **r))
        .map(|r| sw(&format!("role-{}", r.id()), r.id()))
        .collect();
    let most = cube.parts.iter().map(|p| p.reach).max().unwrap_or(0);
    let _ = writeln!(
        out,
        "<p class=\"legend lg lg-repo\">Colour = repository:{repos}</p>\n\
<p class=\"legend lg lg-role\">Colour = role:{roles}</p>\n\
<p class=\"legend lg lg-reach\">Colour = reach, the crates that depend on it, directly or not:{}{}</p>",
        sw("reach-low", "none"),
        sw("reach-high", &plural(most, "crate", "crates")),
    );
    if !public {
        let kinds: String = MIX
            .iter()
            .map(|name| sw(&format!("mix-{name}"), name))
            .collect();
        let _ = writeln!(
            out,
            "<p class=\"legend lg lg-balance\">Colour = balance between abstract and stable:{}{}{}</p>\n\
<p class=\"legend lg lg-mix\">Colour = the kind of item each file has most of:{kinds}</p>",
            sw("balance-on", "balanced"),
            sw("balance-off", "off balance"),
            sw("balance-none", "no uses"),
        );
    }
    out
}

/// The text that stands for the picture: what each crate is for, floor by floor, top first.
fn summary(vocab: &Vocab, cube: &Cube, nodes: &[&Node], public: bool) -> String {
    let mut out = String::from("<section id=\"parts\">\n<h2>WHAT EACH CRATE IS FOR</h2>\n");
    for l in (0..FLOORS).rev() {
        let mut here: Vec<usize> = (0..cube.parts.len())
            .filter(|&i| cube.parts[i].floor == l)
            .collect();
        if here.is_empty() {
            continue;
        }
        here.sort_by(|&a, &b| {
            cube.parts[b]
                .items
                .cmp(&cube.parts[a].items)
                .then_with(|| nodes[a].name.cmp(&nodes[b].name))
        });
        let layer = vocab.layer(l).map_or("", |d| d.name.as_str());
        let _ = writeln!(out, "<h3>L{l} {}</h3>\n<table class=\"parts\">", esc(layer));
        for i in here {
            let part = &cube.parts[i];
            // The public page holds no counts or descriptions: no cells for them.
            let local = if public {
                String::new()
            } else {
                format!(
                    "<td class=\"r\">{}</td><td class=\"muted\">{}</td>",
                    part.items,
                    esc(nodes[i].description.as_deref().unwrap_or(""))
                )
            };
            let _ = writeln!(
                out,
                "<tr><td>{}</td><td class=\"muted\">{}</td><td>{}</td>{local}</tr>",
                esc(&label(vocab, nodes[i])),
                esc(&cube.repos[part.repo]),
                part.role.id(),
            );
        }
        out.push_str("</table>\n");
    }
    out.push_str("<dl class=\"roles\">\n");
    for role in agora_layout::Role::ALL {
        if cube.parts.iter().any(|p| p.role == role) {
            let _ = writeln!(
                out,
                "<dt>{}</dt><dd>{}</dd>",
                role.id(),
                esc(role.meaning())
            );
        }
    }
    out.push_str("</dl>\n</section>\n");
    out
}
