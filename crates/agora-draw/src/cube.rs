//! The cube page: every crate on a layer is a block on its floor, one strip per repository.
//! This is the still picture: one view, names where they fit at the still zoom. Rust
//! places and projects everything (`agora-layout`); this module only writes the SVG and the text.
//! Each crate carries its colour in every colour mode; the section's class picks the mode.

use crate::text::{esc, plural, slot};
use crate::{CubeView, cube_viewer};
use agora_graph::Graph;
use agora_layout::{
    Block, Callout, Cube, CubeLayout, FLOORS, Group, MIX, NAME_PX, Name, Projection, Rect, Role,
    SIDE, STILL_ZOOM, STRIP_PX, Size, View, floor_gap, strip_zooms,
};
use agora_model::{Node, Vocab};
use std::collections::BTreeMap;
use std::fmt::Write;

/// The cube page's styles and its main content.
pub(crate) fn page(
    graph: &Graph,
    vocab: &Vocab,
    public: bool,
    view: &CubeView,
) -> (String, String) {
    let cube = Cube::build(graph);
    let mut css = css();
    css.push_str(&theme());
    css.push_str(&paint(&cube, public));
    css.push_str(&cube_viewer::css());
    for (size, group, view) in pictures(public) {
        let (s, g, v) = (size.id(), group.id(), view.id());
        let _ = writeln!(
            css,
            "#cube.z-{s}.g-{g}.v-{v} #s-{s}-{g}-{v}{{display:block}}"
        );
    }
    (css, section(graph, vocab, &cube, public, view))
}

/// Every picture the page holds: one per size, grouping and view. The public page holds no
/// counts, so its blocks have one size.
fn pictures(public: bool) -> Vec<(Size, Group, View)> {
    let sizes: &[Size] = if public { &[Size::Items] } else { &Size::ALL };
    let mut out = Vec::new();
    for &size in sizes {
        for group in Group::ALL {
            for view in View::ALL {
                out.push((size, group, view));
            }
        }
    }
    out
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
    let (dark, light) = (vars("dark"), vars("light"));
    format!(
        ":root{{{dark}}}\n@media (prefers-color-scheme:light),print{{\n{}{{{light}}}\n}}\n{}{{{light}}}\n",
        crate::LIGHT_UNLESS_DARK,
        crate::BRIGHT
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
            slot(&cube.repos[p.repo], cube.repos.iter().map(String::as_str)),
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
svg.cube{{display:none;width:100%;height:auto;max-height:88vh}}
svg.cube .pl{{fill:var(--panel);fill-opacity:.4;stroke:var(--faint);stroke-width:.6}}
svg.cube .vp{{fill:var(--panel);fill-opacity:.14;stroke:none}}
svg.cube .layer{{fill:var(--dim);font-size:{}}}
svg.cube .f{{fill:var(--series);stroke:color-mix(in srgb,var(--series),var(--text) 45%);stroke-width:.5;stroke-linejoin:round}}
svg.cube .halo{{fill:var(--series);stroke:color-mix(in srgb,var(--series),var(--text) 65%);stroke-width:2.6;stroke-linejoin:round}}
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
svg.cube.v-iso .dist{{text-anchor:start}}
svg.cube .dist:not(.named){{display:none}}
svg.cube .edge{{fill:none;stroke:var(--text);stroke-width:3.4px;stroke-dasharray:15 10;vector-effect:non-scaling-stroke}}
svg.cube .ln{{display:none}}
.lb-lid svg.cube .c.named .ln{{display:inline}}
.lb-lid svg.cube .c.named .gl{{display:none}}
#cube:not(.lb-callouts) svg.cube .calls{{display:none}}
svg.cube .lead{{fill:none;stroke:var(--dim);stroke-width:.6}}
svg.cube .dot{{fill:var(--dim)}}
svg.cube .calls text{{fill:var(--text);font-size:{}}}
svg.cube .calls .n{{fill:var(--dim)}}
table.parts{{border-collapse:collapse;margin:4px 0 0}}
table.parts td{{padding:1px 12px 1px 0;vertical-align:top}}
table.parts td.r{{text-align:right;color:var(--dim)}}
@media screen and (max-width:760px){{table.parts :is(tbody,tr){{display:block}}table.parts tr{{padding:4px 0}}table.parts td{{display:inline-block;padding:0 8px 0 0}}table.parts td.r+td{{display:block}}}}
dl.roles{{margin:8px 0 0}}
",
        px(13.0),
        px(NAME_PX),
        px(2.4),
        px(STRIP_PX),
        px(NAME_PX),
    )
}

/// The cube from its corner with every name beside it, for a page that has its own frame: the
/// styles and the picture.
pub(crate) fn still(graph: &Graph, vocab: &Vocab, public: bool) -> Option<(String, String)> {
    let cube = Cube::build(graph);
    if cube.parts.is_empty() {
        return None;
    }
    let nodes: Vec<&Node> = cube
        .parts
        .iter()
        .filter_map(|p| graph.node(&p.id))
        .collect();
    let labels: Vec<String> = nodes.iter().map(|n| label(vocab, n)).collect();
    let layout = cube.layout(Size::Items, Group::Repo);
    let picture = Picture {
        graph,
        vocab,
        cube: &cube,
        nodes: &nodes,
        labels: &labels,
        layout: &layout,
        proj: Projection::new(View::Iso),
        size: Size::Items,
        group: Group::Repo,
        public,
        ghost: &vec![false; nodes.len()],
    };
    let mut svg = picture.svg();
    // The box with the names beside the cube is the one to show.
    let boxes = |key: &str| {
        let from = svg.find(key)? + key.len();
        Some(from..from + svg[from..].find('"')?)
    };
    if let (Some(plain), Some(wide)) = (boxes("viewBox=\""), boxes("data-vb=\"")) {
        let wide = svg[wide].to_string();
        svg.replace_range(plain, &wide);
    }
    Some((format!("{}{}{}", css(), theme(), paint(&cube, public)), svg))
}

/// The cube section and the text that stands for it: one still view, then what each crate is
/// for, floor by floor.
fn section(graph: &Graph, vocab: &Vocab, cube: &Cube, public: bool, view: &CubeView) -> String {
    let nodes: Vec<&Node> = cube
        .parts
        .iter()
        .map(|p| {
            graph
                .node(&p.id)
                .expect("every part is a crate of the graph")
        })
        .collect();
    // A crate the view does not pick stays in place, faint.
    let ghost: Vec<bool> = cube
        .parts
        .iter()
        .map(|p| view.pick.as_ref().is_some_and(|pick| !pick.contains(&p.id)))
        .collect();
    let spec = cube_viewer::spec(view.floors, &view.page);
    let mut out = format!(
        "<section id=\"cube\" class=\"{}\"{}>\n<h2>CUBE</h2>\n",
        cube_viewer::classes(&view.page),
        if spec.is_empty() {
            String::new()
        } else {
            format!(" data-spec=\"{}\"", esc(&spec))
        }
    );
    if cube.parts.is_empty() {
        out.push_str("<p class=\"hint\">No crate has a layer from L0 to L7 yet.</p>\n");
    } else {
        let labels: Vec<String> = nodes.iter().map(|n| label(vocab, n)).collect();
        out.push_str(&cube_viewer::bar(public));
        out.push_str(&cube_viewer::frame_open(cube.repos.len()));
        let mut laid: Option<((Size, Group), CubeLayout)> = None;
        for (size, group, view) in pictures(public) {
            // The pictures come grouped by size and grouping: one layout serves four views.
            if laid.as_ref().is_none_or(|(k, _)| *k != (size, group)) {
                laid = Some(((size, group), cube.layout(size, group)));
            }
            let (_, layout) = laid.as_ref().expect("laid out above");
            let picture = Picture {
                graph,
                vocab,
                cube,
                nodes: &nodes,
                labels: &labels,
                layout,
                proj: Projection::new(view),
                size,
                group,
                public,
                ghost: &ghost,
            };
            out.push_str(&picture.svg());
        }
        out.push_str(&cube_viewer::frame_close());
        if !view.words.is_empty() {
            let picked = ghost.iter().filter(|g| !**g).count();
            let count = match view.pick {
                Some(_) if picked < ghost.len() => format!(
                    ": {picked} of {} picked; the rest are faint",
                    plural(ghost.len(), "crate", "crates")
                ),
                Some(_) => format!(": {} picked", plural(picked, "crate", "crates")),
                None => String::new(),
            };
            let _ = writeln!(
                out,
                "<p class=\"note\">The view: {}{count}.</p>",
                esc(&view.words)
            );
        }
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

/// A polygon; `attrs` holds its class and any data marks, as attribute text.
fn poly(out: &mut String, points: &[(f64, f64)], attrs: &str) {
    let points: Vec<String> = points
        .iter()
        .map(|(x, y)| format!("{x:.1},{y:.1}"))
        .collect();
    let _ = write!(out, "<polygon points=\"{}\" {attrs}/>", points.join(" "));
}

/// One view of the cube for one size and grouping, with what it needs to draw it.
struct Picture<'a> {
    graph: &'a Graph,
    vocab: &'a Vocab,
    cube: &'a Cube,
    /// Each part's node, in the cube's order.
    nodes: &'a [&'a Node],
    /// Each part's name on its block.
    labels: &'a [String],
    layout: &'a CubeLayout,
    proj: Projection,
    size: Size,
    group: Group,
    public: bool,
    /// For each part, whether the view leaves it faint.
    ghost: &'a [bool],
}

impl Picture<'_> {
    /// The view as SVG: floors and walls behind everything, then floor by floor its uses and its
    /// blocks, far first; strip names and the cube's edges on top.
    fn svg(&self) -> String {
        let blocks = &self.layout.blocks;
        let chars: Vec<usize> = self.labels.iter().map(|l| l.chars().count()).collect();
        let names = self.proj.names(blocks, &chars);
        let calls = self.proj.callouts(blocks);
        let uses = self.uses();
        let order = self.proj.draw_order(blocks);

        let mut out = self.head(&calls);
        self.floors(&mut out);
        for l in 0..FLOORS {
            if self.proj.view != View::Top {
                self.layer_name(&mut out, l);
            }
            // Uses whose lower end stands on this floor.
            for &(a, b) in &uses {
                if blocks[a].floor.min(blocks[b].floor) == l {
                    self.use_line(&mut out, a, b);
                }
            }
            for &i in order.iter().filter(|&&i| blocks[i].floor == l) {
                self.block(&mut out, i, &names[i]);
            }
        }
        // A side view looks along the strips.
        if self.proj.view != View::Side {
            self.strip_names(&mut out);
        }
        self.edges(&mut out);
        self.callouts(&mut out, &calls);
        out.push_str("</svg>\n");
        out
    }

    fn at(&self, x: f64, y: f64, z: f64) -> (f64, f64) {
        self.proj.at(x, y, z)
    }

    /// What the names inside this picture start with, so that several pictures share a page.
    fn id(&self) -> String {
        let view = self.proj.view.id();
        format!("s-{}-{}-{view}", self.size.id(), self.group.id())
    }

    /// Uses between two crates on the floors, each once.
    fn uses(&self) -> Vec<(usize, usize)> {
        let parts = || self.cube.parts.iter().enumerate();
        let index: BTreeMap<&agora_model::NodeId, usize> =
            parts().map(|(i, p)| (&p.id, i)).collect();
        let mut uses: Vec<(usize, usize)> = Vec::new();
        for (a, p) in parts() {
            for id in self.graph.uses(&p.id) {
                if let Some(&b) = index.get(id)
                    && b != a
                {
                    uses.push((a, b));
                }
            }
        }
        uses.sort_unstable();
        uses.dedup();
        uses
    }

    /// The page box with the callouts, the strips' names and the section box's corners: what a
    /// script needs to cut and refit the picture without projecting anything itself.
    fn head(&self, calls: &[Callout]) -> String {
        let (id, strips) = (self.id(), &self.layout.strips);
        let [bx, by, bw, bh] = self.proj.cube_box();
        let [cx, cy, cw, ch] = self.proj.callout_box(calls);
        let grid: Vec<String> = self
            .proj
            .section_grid(&self.layout.walls, floor_gap())
            .iter()
            .map(|(x, y)| format!("{x:.1},{y:.1}"))
            .collect();
        let per = match self.group {
            Group::Repo => "repository",
            Group::Role => "role",
        };
        format!(
            "<svg id=\"{id}\" class=\"cube v-{v}\" viewBox=\"{bx:.0} {by:.0} {bw:.0} {bh:.0}\" data-vb=\"{cx:.0} {cy:.0} {cw:.0} {ch:.0}\" data-n=\"{}\" data-names=\"{}\" data-grid=\"{}\" role=\"img\" aria-labelledby=\"{id}-title\">\n\
<title id=\"{id}-title\">Every crate on a layer as a block on its floor, one strip per {per}; the {v} view</title>\n\
<defs><marker id=\"{id}-up\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto-start-reverse\"><path d=\"M0,0 L10,5 L0,10 z\" class=\"head\"/></marker></defs>\n",
            strips.len(),
            esc(&strips.join("|")),
            grid.join(" "),
            v = self.proj.view.id()
        )
    }

    /// Floors and the walls between the strips, before the blocks, so no floor veils those below it.
    fn floors(&self, out: &mut String) {
        let (walls, strips, gap) = (&self.layout.walls, self.layout.strips.len(), floor_gap());
        for l in 0..FLOORS {
            let z = f64::from(l) * gap;
            for d in 0..strips {
                let (x0, x1) = (walls[d], walls[d + 1]);
                let floor = [(x0, 0.0), (x1, 0.0), (x1, SIDE), (x0, SIDE)];
                poly(
                    out,
                    &floor.map(|(x, y)| self.at(x, y, z)),
                    &format!("class=\"pl\" data-l=\"{l}\" data-d=\"{d}\""),
                );
            }
            for (k, &x) in walls.iter().enumerate().take(strips).skip(1) {
                let wall = [(0.0, z), (SIDE, z), (SIDE, z + gap), (0.0, z + gap)];
                poly(
                    out,
                    &wall.map(|(y, z)| self.at(x, y, z)),
                    &format!("class=\"vp\" data-l=\"{l}\" data-b=\"{k}\""),
                );
            }
        }
        out.push('\n');
    }

    fn layer_name(&self, out: &mut String, l: u8) {
        let (x, y) = self.at(0.0, SIDE, f64::from(l) * floor_gap());
        let name = self.vocab.layer(l).map_or("", |d| d.name.as_str());
        let _ = writeln!(
            out,
            "<text x=\"{:.1}\" y=\"{:.1}\" class=\"layer\" text-anchor=\"end\" data-l=\"{l}\">L{l}<title>L{l} {}</title></text>",
            x - 8.0,
            y + 4.0,
            esc(name)
        );
    }

    /// The line from a part to one that it uses; an arrow marks a use of a higher layer.
    fn use_line(&self, out: &mut String, a: usize, b: usize) {
        let (pa, pb) = (&self.layout.blocks[a], &self.layout.blocks[b]);
        let (x1, y1) = self.at(pa.x + pa.side / 2.0, pa.y + pa.side / 2.0, pa.z);
        let (x2, y2) = self.at(pb.x + pb.side / 2.0, pb.y + pb.side / 2.0, pb.z + pb.height);
        let (class, bend, end, why) = if pb.floor > pa.floor {
            let end = format!(" marker-end=\"url(#{}-up)\"", self.id());
            ("up", 50.0, end, ", a higher layer")
        } else {
            ("u", -24.0, String::new(), "")
        };
        let (mx, my) = ((x1 + x2) / 2.0 + bend, (y1 + y2) / 2.0);
        let gh = if self.ghost[a] || self.ghost[b] {
            " gh"
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "<path d=\"M{x1:.1},{y1:.1} Q{mx:.1},{my:.1} {x2:.1},{y2:.1}\" class=\"{class} i{a}{gh}\" data-a=\"{a}\" data-b=\"{b}\" data-l=\"{}\" data-d=\"{}\" data-l2=\"{}\" data-d2=\"{}\"{end}><title>{} uses {}{why}</title></path>",
            pa.floor,
            pa.strip,
            pb.floor,
            pb.strip,
            esc(&self.nodes[a].name),
            esc(&self.nodes[b].name)
        );
    }

    /// Strip names above the cube's back edge, each from the zoom where it clears the others.
    fn strip_names(&self, out: &mut String) {
        let strips = &self.layout.strips;
        let middles: Vec<(f64, f64)> = self
            .layout
            .walls
            .windows(2)
            .map(|w| self.at((w[0] + w[1]) / 2.0, 0.0, SIDE))
            .collect();
        let chars: Vec<usize> = strips.iter().map(|s| s.chars().count()).collect();
        let zooms = strip_zooms(&middles, &chars);
        for (k, name) in strips.iter().enumerate() {
            let ((tx, ty), zoom) = (middles[k], zooms[k]);
            let named = if zoom <= STILL_ZOOM { " named" } else { "" };
            let _ = writeln!(
                out,
                "<text x=\"{tx:.1}\" y=\"{:.1}\" class=\"dist{named}\" data-z=\"{zoom:.2}\" style=\"--series:var(--repo{})\" data-d=\"{k}\">{}</text>",
                ty - 8.0,
                slot(name, self.cube.repos.iter().map(String::as_str)),
                esc(name)
            );
        }
    }

    /// The cube's outline alone: the six edges that meet neither the far corner nor the near
    /// one, so no line of it crosses what stands inside.
    fn edges(&self, out: &mut String) {
        const EDGES: [[(f64, f64, f64); 2]; 6] = [
            [(1.0, 0.0, 0.0), (1.0, 1.0, 0.0)],
            [(0.0, 1.0, 0.0), (1.0, 1.0, 0.0)],
            [(1.0, 0.0, 0.0), (1.0, 0.0, 1.0)],
            [(0.0, 1.0, 0.0), (0.0, 1.0, 1.0)],
            [(0.0, 0.0, 1.0), (1.0, 0.0, 1.0)],
            [(0.0, 0.0, 1.0), (0.0, 1.0, 1.0)],
        ];
        for edge in EDGES {
            let [(x1, y1), (x2, y2)] = edge.map(|(x, y, z)| self.at(x * SIDE, y * SIDE, z * SIDE));
            let _ = write!(
                out,
                "<line x1=\"{x1:.1}\" y1=\"{y1:.1}\" x2=\"{x2:.1}\" y2=\"{y2:.1}\" class=\"edge\"/>"
            );
        }
        out.push('\n');
    }

    /// Every block's name beside the cube, joined to it by a leader; the local page adds its
    /// item count.
    fn callouts(&self, out: &mut String, calls: &[Callout]) {
        out.push_str("<g class=\"calls\">");
        for c in calls {
            let (part, node) = (&self.cube.parts[c.block], self.nodes[c.block]);
            let (ax, ay) = c.from;
            let ((ex, ey), (tx, ty)) = (c.to, c.name);
            let anchor = if c.left { "end" } else { "start" };
            let count = if self.public || part.items == 0 {
                String::new()
            } else {
                format!(" <tspan class=\"n\">{}</tspan>", part.items)
            };
            let _ = write!(
                out,
                "<g{} data-l=\"{}\" data-d=\"{}\"><path class=\"lead\" d=\"M{ax:.1},{ay:.1} L{ex:.1},{ey:.1}\"/><circle cx=\"{ax:.1}\" cy=\"{ay:.1}\" r=\"1.6\" class=\"dot\"/><text x=\"{tx:.1}\" y=\"{ty:.1}\" text-anchor=\"{anchor}\">{}{count}</text></g>",
                if self.ghost[c.block] {
                    " class=\"gh\""
                } else {
                    ""
                },
                part.floor,
                self.layout.blocks[c.block].strip,
                esc(&node.name)
            );
        }
        out.push_str("</g>\n");
    }

    /// One block: its faces cut into its files, its kind's glyph and its name. The marks tell a
    /// script from which zoom the name fits (`data-z`) and which blocks cover it (`data-o`,
    /// floor.strip); `named` marks a name the still picture shows.
    fn block(&self, out: &mut String, i: usize, name: &Name) {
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
        let covers: Vec<String> = name
            .covers
            .iter()
            .map(|(l, d)| format!("{l}.{d}"))
            .collect();
        let _ = write!(
            out,
            "<g class=\"c i{i}{}{}\" data-i=\"{i}\" data-z=\"{:.2}\"{} data-l=\"{}\" data-d=\"{}\"><title>{}</title>",
            if name.shows_still() { " named" } else { "" },
            if self.ghost[i] { " gh" } else { "" },
            name.zoom,
            if covers.is_empty() {
                String::new()
            } else {
                format!(" data-o=\"{}\"", covers.join(" "))
            },
            part.floor,
            b.strip,
            esc(&tip)
        );
        let (x, y, z, sd, h) = (b.x, b.y, b.z, b.side, b.height);
        // Each file is a group of the faces it shows, with its main kind for the item-mix mode;
        // a file with no face in this view draws nothing.
        let mut cells: Vec<(Option<usize>, Rect)> = part
            .cut(self.size, b)
            .into_iter()
            .map(|(f, r)| (Some(f), r))
            .collect();
        if cells.is_empty() {
            cells.push((None, Rect { x, y, w: sd, d: sd }));
        }
        let view = proj.view;
        // Its outline first: the block seen as one shape, drawn wide, so the outer half stays.
        let (x1, y1, z1) = (x + sd, y + sd, z + h);
        let outline = match view {
            View::Iso => vec![
                at(x, y, z1),
                at(x1, y, z1),
                at(x1, y, z),
                at(x1, y1, z),
                at(x, y1, z),
                at(x, y1, z1),
            ],
            View::Top => vec![at(x, y, z1), at(x1, y, z1), at(x1, y1, z1), at(x, y1, z1)],
            View::Front => vec![at(x, y1, z), at(x1, y1, z), at(x1, y1, z1), at(x, y1, z1)],
            View::Side => vec![at(x1, y, z), at(x1, y1, z), at(x1, y1, z1), at(x1, y, z1)],
        };
        poly(out, &outline, "class=\"halo\"");
        for (file, r) in cells {
            let east = (r.x + r.w - (x + sd)).abs() < 1e-6;
            let south = (r.y + r.d - (y + sd)).abs() < 1e-6;
            let seen = match view {
                View::Iso | View::Top => true,
                View::Front => south,
                View::Side => east,
            };
            if !seen {
                continue;
            }
            if let Some(f) = file {
                let kind = part.files[f]
                    .most()
                    .map_or(String::new(), |k| format!(" class=\"k{k}\""));
                let _ = write!(out, "<g{kind} data-f=\"{f}\">");
            }
            let class = |face: &str| format!("class=\"f {face}\"");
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
            if file.is_some() {
                out.push_str("</g>");
            }
        }
        if sd > 0.9 && matches!(view, View::Iso | View::Top) && !glyph(vocab, node).is_empty() {
            let (gx, gy) = at(x + sd / 2.0, y + sd / 2.0, z + h);
            let _ = write!(
                out,
                "<text x=\"{gx:.1}\" y=\"{:.1}\" class=\"gl\" font-size=\"{:.0}\">{}</text>",
                gy + 4.0,
                (5.0 + sd * 2.2).min(22.0),
                glyph(vocab, node)
            );
        }
        let (nx, ny) = proj.anchor(b);
        let _ = write!(
            out,
            "<text x=\"{nx:.1}\" y=\"{ny:.1}\" class=\"ln\">{}</text>",
            esc(&labels[i])
        );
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
A name shows where it fits; hover or tap a block for its name.</p>\n"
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
        .map(|name| {
            sw(
                &format!("repo{}", slot(name, cube.repos.iter().map(String::as_str))),
                name,
            )
        })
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
