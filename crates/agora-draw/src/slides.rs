//! Slides: the map as a 16:9 deck for a talk, a pitch or a review, with no drawing by hand.
//!
//! A title, the shape of every repository by layer, one sheet per repository (crates in layer
//! bands, a line from each crate to each one it uses directly), then the longest chain of uses
//! as a journey, then pictures: the cube and the stills the caller brings. Layout is done here; the page has no script but the theme's. Hovering a box lights its lines
//! with CSS, scrolling snaps from slide to slide, and printing gives one slide per page.

use crate::text::{esc, plural, shorten, slot, slot_in, wrap};
use crate::{Stills, cube};
use agora_graph::Graph;
use agora_model::{Node, NodeId, Vocab};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

const W: f64 = 1600.0;
const H: f64 = 900.0;
const TOP: f64 = 150.0; // room for the heading
const FOOT: f64 = 56.0; // room for the footer
const LEFT: f64 = 210.0; // room for layer names
const BW: f64 = 236.0; // the widest box
const BH: f64 = 62.0; // box height
const GAP: f64 = 28.0; // between boxes in a band
const ROW: usize = 6; // boxes in a band before the sheet continues on another

/// The deck's own styles, after the theme's colours.
pub(crate) const CSS: &str = "\
html{scroll-snap-type:y mandatory}
body{padding:0}
.slide{min-height:100vh;display:flex;flex-direction:column;align-items:center;justify-content:center;\
scroll-snap-align:start;padding:2vh 2vw}
.sheet{display:block;width:min(96vw,calc(86vh*16/9));height:auto;aspect-ratio:16/9;\
background:var(--panel);border:1px solid var(--line);border-radius:10px}
.title{container-type:inline-size;display:flex;flex-direction:column;justify-content:center;padding:0 7cqw}
.title .wordmark{width:48cqw;margin:0 0 4cqw}
.title p{margin:0;font-size:1.6cqw;color:var(--dim)}
.title .big{font-family:var(--head);font-size:4cqw;color:var(--text);margin-bottom:1.2cqw}
.legend{display:flex;gap:2cqw;margin-top:2cqw!important}
.legend span::before{content:'';display:inline-block;width:1cqw;height:1cqw;border-radius:2px;\
background:var(--series);margin-right:.6cqw}
.shot{container-type:inline-size;position:relative;overflow:hidden}
.shot h2{margin:0;padding:2.4cqw 5cqw 0;font-size:2.5cqw;font-weight:normal;line-height:1.3;color:var(--accent)}
.shot .says{margin:0;padding:0 5cqw;font-size:1.2cqw;color:var(--dim)}
.shot .pic{position:absolute;inset:8.6cqw 5cqw 4cqw}
.shot .pic svg{display:block;width:100%;height:100%}
.shot .by{position:absolute;left:5cqw;right:5cqw;bottom:1cqw;margin:0;padding-top:.5cqw;border-top:1px solid var(--line);font-size:.875cqw;color:var(--faint)}
.shot .by span{float:right}
.nav{font-size:13px;color:var(--faint);margin-top:8px}
.nav a{margin:0 8px}
.sheet .h{font-family:var(--head);font-size:40px;fill:var(--accent)}
.sheet .sub{font-size:19px;fill:var(--dim)}
.sheet .foot{font-size:14px;fill:var(--faint)}
.sheet .rule,.sheet .band{stroke:var(--line)}
.sheet .col{font-size:17px;font-weight:bold;fill:var(--text)}
.sheet .lay{font-size:15px;font-weight:bold;fill:var(--text)}
.sheet .layn{font-size:12.5px;fill:var(--faint)}
.sheet .mark{fill:var(--series)}
.chip rect{fill:var(--series);fill-opacity:.16;stroke:var(--series);stroke-opacity:.6}
.chip text{font-size:12.5px;fill:var(--text)}
.bare{fill:var(--series);fill-opacity:.05;stroke:var(--series);stroke-opacity:.4;stroke-dasharray:4 4}
.lane0{fill:var(--raised);opacity:.55}
.lane1{fill:var(--raised);opacity:.3}
.bx{fill:var(--bg);stroke:var(--line)}
.tab{fill:var(--series)}
.nm{font-size:15px;font-weight:bold;fill:var(--text)}
.ds{font-size:11.5px;fill:var(--dim)}
.ln{fill:none;stroke:var(--faint);stroke-width:1.4;opacity:.6}
.ln.up{stroke:var(--fail);opacity:.95;stroke-dasharray:5 4}
.ah{fill:var(--faint)}
.ahu{fill:var(--fail)}
.sheet:has(.box:hover) .ln{opacity:.12}
.sheet:has(.box:hover) .box{opacity:.45}
.sheet .box:hover{opacity:1}
@media print{@page{size:1600px 900px;margin:0}html{scroll-snap-type:none}\
.slide{min-height:0;padding:0;break-after:page}.sheet{width:1600px;border:0;border-radius:0}.nav{display:none}}
";

/// A crate on a slide.
struct Part<'a> {
    node: &'a Node,
    /// The colour slot of its repository.
    series: usize,
    glyph: String,
    /// What its box says under the name: the description, else the kind.
    says: String,
}

/// The deck's hover styles and its sections: one per slide, each with links back and on.
pub(crate) fn deck(
    graph: &Graph,
    vocab: &Vocab,
    (notice, wordmark): (&str, &str),
    public: bool,
    stills: Option<&Stills>,
) -> (String, String) {
    let repos: Vec<String> = graph.repos().iter().map(|r| r.name.clone()).collect();
    let crates: Vec<&Node> = graph.nodes().iter().filter(|n| n.id.is_crate()).collect();
    let index: BTreeMap<&NodeId, usize> =
        crates.iter().enumerate().map(|(i, n)| (&n.id, i)).collect();
    let parts: Vec<Part> = crates
        .iter()
        .map(|n| {
            let kind = vocab.kind(&n.kind);
            Part {
                node: n,
                series: slot_in(graph, &n.repo),
                glyph: kind.map_or(String::new(), |k| k.glyph.clone()),
                says: n
                    .description
                    .clone()
                    .unwrap_or_else(|| kind.map_or(String::new(), |k| k.label.clone())),
            }
        })
        .collect();
    let mut uses: BTreeSet<(usize, usize)> = BTreeSet::new();
    for (i, n) in crates.iter().enumerate() {
        for to in graph.uses(&n.id) {
            if let Some(&j) = index.get(to) {
                uses.insert((i, j));
            }
        }
    }
    let audience = if public { "public" } else { "local, private" };

    let mut sheets: Vec<String> = Vec::new();
    sheets.push(shape(&parts, &repos, vocab));
    for repo in &repos {
        sheets.extend(sheets_for(&parts, &uses, repo, slot_in(graph, repo), vocab));
    }
    if let Some(chain) = journey(&uses, parts.len()) {
        sheets.push(journey_sheet(&parts, &chain, &repos, vocab));
    }
    // The drawings after the sheets: the cube, then the stills given.
    let mut css = String::new();
    let mut shots = Vec::new();
    if let Some((style, svg)) = cube::still(graph, vocab, public) {
        css.push_str(&style);
        css.push_str(".shot svg.cube{display:block;max-height:none}\n");
        let says = "Every crate as a block on its layer's floor, one strip per repository. A lower floor never uses a higher one.";
        shots.push(shot("The cube", says, &svg));
    }
    if let Some(given) = stills {
        let _ = writeln!(css, ".still{{\n{}\n}}", given.style);
        shots.extend(
            given
                .pictures
                .iter()
                .map(|p| shot(&p.title, &p.says, &p.svg)),
        );
    }
    let total = sheets.len() + shots.len() + 1;

    let mut out = String::new();
    out.push_str(
        "<svg width=\"0\" height=\"0\" style=\"position:absolute\" aria-hidden=\"true\"><defs>\
<marker id=\"ah\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" \
orient=\"auto-start-reverse\"><path d=\"M0 1L10 5L0 9z\" class=\"ah\"/></marker>\
<marker id=\"ahu\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" \
orient=\"auto-start-reverse\"><path d=\"M0 1L10 5L0 9z\" class=\"ahu\"/></marker></defs></svg>\n",
    );
    out.push_str(notice);
    out.push('\n');
    out.push_str(&title(&parts, &uses, &repos, wordmark, vocab, audience));
    out.push_str(&nav(1, total));
    for (k, body) in sheets.iter().enumerate() {
        let n = k + 2;
        let _ = write!(
            out,
            "<section class=\"slide\" id=\"s{n}\">\n<svg class=\"sheet\" viewBox=\"0 0 {W} {H}\" role=\"img\">{body}{}</svg>\n{}",
            footer(n, total, audience),
            nav(n, total)
        );
    }
    for (k, body) in shots.iter().enumerate() {
        let n = k + sheets.len() + 2;
        let _ = write!(
            out,
            "<section class=\"slide\" id=\"s{n}\">\n<div class=\"sheet shot\">{body}<p class=\"by\">Drawn by Agora from the code · {audience}<span>{n} / {total}</span></p></div>\n{}",
            nav(n, total)
        );
    }
    css.push_str(&hover_rules(&uses, parts.len()));
    (css, out)
}

/// A slide that is one picture under its title.
fn shot(title: &str, says: &str, svg: &str) -> String {
    format!(
        "<h2>{}</h2><p class=\"says\">{}</p><div class=\"pic\">{svg}</div>",
        esc(title),
        esc(says)
    )
}

/// One rule per crate: hovering its box lights its own lines and the boxes at their far ends.
fn hover_rules(uses: &BTreeSet<(usize, usize)>, count: usize) -> String {
    let linked: BTreeSet<usize> = uses.iter().flat_map(|&(a, b)| [a, b]).collect();
    let mut out = String::new();
    for i in (0..count).filter(|i| linked.contains(i)) {
        let _ = writeln!(
            out,
            ".sheet:has(.k{i}:hover) :is(.e{i},.m{i}){{opacity:1;stroke-width:2.2}}"
        );
    }
    out
}

fn nav(n: usize, total: usize) -> String {
    let prev = if n > 1 {
        format!("<a href=\"#s{}\">&larr; back</a>", n - 1)
    } else {
        String::new()
    };
    let next = if n < total {
        format!("<a href=\"#s{}\">next &rarr;</a>", n + 1)
    } else {
        "<a href=\"#s1\">to the start</a>".to_string()
    };
    format!("<p class=\"nav\">{prev}{n} / {total}{next}</p>\n</section>\n")
}

fn footer(n: usize, total: usize, audience: &str) -> String {
    let y = H - 22.0;
    format!(
        "<line x1=\"80\" x2=\"{x2}\" y1=\"{r}\" y2=\"{r}\" class=\"rule\"/>\
<text x=\"80\" y=\"{y}\" class=\"foot\">Drawn by Agora from the code · {audience}</text>\
<text x=\"{x2}\" y=\"{y}\" class=\"foot\" text-anchor=\"end\">{n} / {total}</text>",
        x2 = W - 80.0,
        r = H - FOOT + 8.0,
    )
}

fn heading(text: &str, sub: &str) -> String {
    format!(
        "<text x=\"80\" y=\"86\" class=\"h\">{}</text><text x=\"80\" y=\"118\" class=\"sub\">{}</text>",
        esc(text),
        esc(sub)
    )
}

/// The first slide: the wordmark, what the map holds and the repositories' colours.
fn title(
    parts: &[Part],
    uses: &BTreeSet<(usize, usize)>,
    repos: &[String],
    wordmark: &str,
    vocab: &Vocab,
    audience: &str,
) -> String {
    let layers: BTreeSet<u8> = parts.iter().filter_map(|p| p.node.layer).collect();
    let mut legend = String::new();
    for name in repos {
        let _ = write!(
            legend,
            "<span style=\"--series:var(--repo{})\">{}</span>",
            slot(name, parts.iter().map(|p| p.node.repo.as_str())),
            esc(name)
        );
    }
    format!(
        "<section class=\"slide\" id=\"s1\">\n<div class=\"sheet title\">\n{wordmark}\n\
<p class=\"big\">Architecture</p>\n<p>{} · {} · {} · {} of {} layers in use</p>\n\
<p class=\"legend\">{legend}</p>\n<p>Drawn by Agora from the code · {audience}</p>\n</div>\n",
        plural(repos.len(), "repository", "repositories"),
        plural(parts.len(), "crate", "crates"),
        plural(uses.len(), "use", "uses"),
        layers.len(),
        vocab.layers.len(),
    )
}

/// The layer name, or the note for crates with none yet.
fn layer_name(vocab: &Vocab, layer: Option<u8>) -> (String, String) {
    match layer {
        Some(l) => (
            format!("L{l}"),
            vocab.layer(l).map_or(String::new(), |d| d.name.clone()),
        ),
        None => ("—".to_string(), "no layer yet".to_string()),
    }
}

/// A layer name as lines of at most `max` characters, 15 units apart.
fn tspans(name: &str, x: f64, max: usize) -> String {
    wrap(name, max)
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let dy = if i == 0 { 0 } else { 15 };
            format!("<tspan x=\"{x}\" dy=\"{dy}\">{}</tspan>", esc(l))
        })
        .collect()
}

/// One end of a line on a box edge: the far end's x, the line, and whether this is the user.
type End = (f64, usize, bool);

/// Bands top first: layers high to low, then the crates with no layer.
fn bands_of(layers: impl Iterator<Item = Option<u8>>) -> Vec<Option<u8>> {
    let set: BTreeSet<Option<u8>> = layers.collect();
    let mut bands: Vec<Option<u8>> = set.iter().rev().copied().filter(Option::is_some).collect();
    if set.contains(&None) {
        bands.push(None);
    }
    bands
}

/// From one row of chips to the next.
const CHIP_ROW: f64 = 24.0;

/// The least height of a layer with this many rows of chips: never less than its name needs.
fn band_height(rows: usize, f: f64) -> f64 {
    (10.0 + rows as f64 * CHIP_ROW * f).max(56.0)
}

/// Each chip's place in a cell of width `cw`, as its offset, its row and its width, at scale
/// `f`; then the count of rows.
fn chips(cell: &[&Part], cw: f64, f: f64) -> (Vec<(f64, usize, f64)>, usize) {
    let (mut x, mut row) = (0.0, 0);
    let mut out = Vec::with_capacity(cell.len());
    for p in cell {
        let w = (p.node.name.chars().count() as f64 * 7.6 + 18.0) * f;
        if x > 0.0 && x + w > cw - 16.0 {
            (x, row) = (0.0, row + 1);
        }
        out.push((x, row, w));
        x += w + 6.0 * f;
    }
    let rows = if cell.is_empty() { 0 } else { row + 1 };
    (out, rows)
}

/// The layer cake: layers down the side, repositories across, each crate a chip in its cell.
fn shape(parts: &[Part], repos: &[String], vocab: &Vocab) -> String {
    let mut o = heading(
        "The shape",
        "Every crate by repository and layer: lower layers are used by higher ones",
    );
    let bare: Vec<usize> = (0..repos.len())
        .filter(|&r| !parts.iter().any(|p| p.node.repo == repos[r]))
        .collect();
    let full: Vec<usize> = (0..repos.len()).filter(|r| !bare.contains(r)).collect();
    // A repository without crates gets a narrow column, so the others keep their room.
    const NARROW: f64 = 130.0;
    let cw = (W - 80.0 - LEFT - NARROW * bare.len() as f64) / full.len().max(1) as f64;
    let x_of = |r: usize| match full.iter().position(|&f| f == r) {
        Some(k) => (LEFT + k as f64 * cw, cw),
        None => {
            let k = bare.iter().position(|&b| b == r).unwrap_or(0);
            (LEFT + full.len() as f64 * cw + k as f64 * NARROW, NARROW)
        }
    };
    for (r, name) in repos.iter().enumerate() {
        let (x, w) = x_of(r);
        let _ = write!(
            o,
            "<g style=\"--series:var(--repo{})\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"5\" rx=\"2\" class=\"mark\"/>\
<text x=\"{}\" y=\"{}\" class=\"col\">{}</text>",
            slot(name, parts.iter().map(|p| p.node.repo.as_str())),
            x + 6.0,
            TOP + 4.0,
            w - 12.0,
            x + 8.0,
            TOP + 30.0,
            esc(&shorten(name, (w / 10.0) as usize))
        );
        if bare.contains(&r) {
            let (y0, y1) = (TOP + 50.0, H - FOOT - 12.0);
            let _ = write!(
                o,
                "<rect x=\"{}\" y=\"{y0}\" width=\"{}\" height=\"{}\" rx=\"10\" class=\"bare\"/>\
<text x=\"{}\" y=\"{}\" class=\"layn\" text-anchor=\"middle\">no crates</text>",
                x + 8.0,
                w - 16.0,
                y1 - y0,
                x + w / 2.0,
                (y0 + y1) / 2.0
            );
        }
        o.push_str("</g>");
    }
    let bands = bands_of(parts.iter().map(|p| p.node.layer));
    let cells: Vec<Vec<Vec<&Part>>> = bands
        .iter()
        .map(|&layer| {
            let cell = |&r: &usize| {
                let mut here: Vec<&Part> = parts
                    .iter()
                    .filter(|p| p.node.layer == layer && p.node.repo == repos[r])
                    .collect();
                here.sort_by(|a, b| a.node.name.cmp(&b.node.name));
                here
            };
            full.iter().map(cell).collect()
        })
        .collect();
    // Each layer is as tall as its fullest cell needs, and the room left over is shared. When
    // the layers need more than the sheet has, every chip shrinks until they fit.
    let room = H - TOP - FOOT - 50.0;
    let mut f = 1.0;
    let (rows, spare) = loop {
        let fullest = |cells: &Vec<Vec<&Part>>| cells.iter().map(|c| chips(c, cw, f).1).max();
        let rows: Vec<usize> = cells.iter().map(|b| fullest(b).unwrap_or(0)).collect();
        let need: f64 = rows.iter().map(|&n| band_height(n, f)).sum();
        if need <= room || f < 0.1 {
            break (rows, (room - need).max(0.0) / bands.len().max(1) as f64);
        }
        f *= 0.95;
    };
    let mut y = TOP + 44.0;
    for ((&layer, cells), rows) in bands.iter().zip(&cells).zip(rows) {
        let (id, name) = layer_name(vocab, layer);
        let _ = write!(
            o,
            "<line x1=\"80\" x2=\"{}\" y1=\"{y:.1}\" y2=\"{y:.1}\" class=\"band\"/>\
<text x=\"80\" y=\"{:.1}\" class=\"lay\">{id}</text><text x=\"80\" y=\"{:.1}\" class=\"layn\">{}</text>",
            W - 80.0,
            y + 22.0,
            y + 40.0,
            tspans(&name, 80.0, 16)
        );
        for (&r, cell) in full.iter().zip(cells) {
            let left = x_of(r).0 + 8.0;
            for (p, (dx, row, w)) in cell.iter().zip(chips(cell, cw, f).0) {
                let (cx, cy) = (left + dx, y + 10.0 + row as f64 * CHIP_ROW * f);
                let size = if f < 1.0 {
                    format!(" style=\"font-size:{:.1}px\"", 12.5 * f)
                } else {
                    String::new()
                };
                let _ = write!(
                    o,
                    "<g class=\"chip\" style=\"--series:var(--repo{})\"><title>{}</title>\
<rect x=\"{cx:.1}\" y=\"{cy:.1}\" width=\"{w:.1}\" height=\"{:.1}\" rx=\"{:.1}\"/>\
<text x=\"{:.1}\" y=\"{:.1}\"{size}>{}</text></g>",
                    p.series,
                    esc(&p.says),
                    20.0 * f,
                    10.0 * f,
                    cx + 9.0 * f,
                    cy + 14.0 * f,
                    esc(&p.node.name)
                );
            }
        }
        y += band_height(rows, f) + spare;
    }
    o
}

/// The uses not implied by a longer path among `edges`: a transitive reduction.
fn direct(edges: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let reaches = |from: usize, to: usize, skip: (usize, usize)| {
        let mut seen = BTreeSet::from([from]);
        let mut stack = vec![from];
        while let Some(x) = stack.pop() {
            for &(a, b) in edges {
                if a == x && (a, b) != skip && seen.insert(b) {
                    if b == to {
                        return true;
                    }
                    stack.push(b);
                }
            }
        }
        false
    };
    edges
        .iter()
        .copied()
        .filter(|&e| !reaches(e.0, e.1, e))
        .collect()
}

/// A repository's sheets: one, or more when a band holds more than `ROW` crates.
fn sheets_for(
    parts: &[Part],
    uses: &BTreeSet<(usize, usize)>,
    repo: &str,
    series: usize,
    vocab: &Vocab,
) -> Vec<String> {
    let mine: Vec<usize> = (0..parts.len())
        .filter(|&i| parts[i].node.repo == repo)
        .collect();
    if mine.is_empty() {
        return Vec::new();
    }
    let edges: Vec<(usize, usize)> = uses
        .iter()
        .copied()
        .filter(|(a, b)| parts[*a].node.repo == repo && parts[*b].node.repo == repo)
        .collect();
    let drawn = direct(&edges);
    let implied = edges.len() - drawn.len();
    let bands = bands_of(mine.iter().map(|&i| parts[i].node.layer));
    let mut rows: Vec<Vec<usize>> = bands
        .iter()
        .map(|l| {
            mine.iter()
                .copied()
                .filter(|&i| parts[i].node.layer == *l)
                .collect()
        })
        .collect();
    for row in &mut rows {
        row.sort_by(|a, b| parts[*a].node.name.cmp(&parts[*b].node.name));
    }
    let count = rows
        .iter()
        .map(|r| r.len().div_ceil(ROW))
        .max()
        .unwrap_or(1);
    (0..count)
        .map(|k| {
            let rows: Vec<Vec<usize>> = rows
                .iter()
                .map(|r| r.iter().copied().skip(k * ROW).take(ROW).collect())
                .collect();
            let name = if count > 1 {
                format!("{repo} ({} of {count})", k + 1)
            } else {
                repo.to_string()
            };
            let sheet = Sheet {
                parts,
                series,
                vocab,
            };
            sheet.draw(&name, &bands, rows, &drawn, implied)
        })
        .collect()
}

struct Sheet<'a, 'p> {
    parts: &'a [Part<'p>],
    series: usize,
    vocab: &'a Vocab,
}

impl Sheet<'_, '_> {
    /// One sheet: bands of boxes and the lines between the boxes it holds.
    fn draw(
        &self,
        name: &str,
        bands: &[Option<u8>],
        mut rows: Vec<Vec<usize>>,
        drawn: &[(usize, usize)],
        implied: usize,
    ) -> String {
        let here: BTreeSet<usize> = rows.iter().flatten().copied().collect();
        let lines: Vec<(usize, usize)> = drawn
            .iter()
            .copied()
            .filter(|(a, b)| here.contains(a) && here.contains(b))
            .collect();
        let away = drawn.len() - lines.len();
        let pitch = ((H - TOP - FOOT - 20.0) / bands.len() as f64).min(130.0);
        let span = W - 80.0 - LEFT;
        let most = rows.iter().map(Vec::len).max().unwrap_or(1).max(1) as f64;
        let bw = BW.min((span - 20.0 - (most - 1.0) * GAP) / most);
        let place = |rows: &[Vec<usize>]| {
            let mut x: BTreeMap<usize, f64> = BTreeMap::new();
            for row in rows {
                let w = row.len() as f64 * bw + (row.len() as f64 - 1.0) * GAP;
                for (k, &i) in row.iter().enumerate() {
                    x.insert(
                        i,
                        LEFT + (span - w) / 2.0 + k as f64 * (bw + GAP) + bw / 2.0,
                    );
                }
            }
            x
        };
        // Six sweeps of the barycentre rule: each box moves toward the mean of its neighbours.
        for _ in 0..6 {
            let x = place(&rows);
            for row in &mut rows {
                let key = |i: usize| {
                    let near: Vec<f64> = lines
                        .iter()
                        .filter_map(|&(a, b)| match (a == i, b == i) {
                            (true, _) => Some(x[&b]),
                            (_, true) => Some(x[&a]),
                            _ => None,
                        })
                        .collect();
                    if near.is_empty() {
                        x[&i]
                    } else {
                        near.iter().sum::<f64>() / near.len() as f64
                    }
                };
                let mut keyed: Vec<(f64, usize)> = row.iter().map(|&i| (key(i), i)).collect();
                keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                *row = keyed.into_iter().map(|k| k.1).collect();
            }
        }
        let x = place(&rows);
        let band_of: BTreeMap<usize, usize> = rows
            .iter()
            .enumerate()
            .flat_map(|(r, row)| row.iter().map(move |&i| (i, r)))
            .collect();
        let y = |i: usize| TOP + 10.0 + band_of[&i] as f64 * pitch + (pitch - BH) / 2.0;

        let total = here.len();
        let mut sub = format!(
            "{} in {} · each line points from a crate to one it uses",
            plural(total, "crate", "crates"),
            plural(bands.len(), "layer", "layers")
        );
        if implied > 0 {
            let _ = write!(sub, " · {implied} implied by longer paths not drawn");
        }
        if away > 0 {
            let _ = write!(sub, " · {away} to another sheet");
        }
        let mut o = heading(name, &sub);
        let _ = write!(
            o,
            "<rect x=\"56\" y=\"54\" width=\"8\" height=\"40\" rx=\"3\" class=\"mark\" style=\"--series:var(--repo{})\"/>",
            self.series
        );
        for (r, &l) in bands.iter().enumerate() {
            let top = TOP + 10.0 + r as f64 * pitch;
            let (id, lname) = layer_name(self.vocab, l);
            let _ = write!(
                o,
                "<rect x=\"80\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" class=\"lane{}\"/>\
<text x=\"96\" y=\"{}\" class=\"lay\">{id}</text><text x=\"96\" y=\"{}\" class=\"layn\">{}</text>",
                top + 3.0,
                W - 160.0,
                pitch - 6.0,
                r % 2,
                top + pitch / 2.0 - 2.0,
                top + pitch / 2.0 + 15.0,
                tspans(&lname, 96.0, 14)
            );
        }
        // A use leaves the top of a box when it points up a band or along one, else the bottom.
        let rank = |i: usize| bands.len() - band_of[&i];
        let top_side = |i: usize, other: usize, from: bool| {
            let (user, used) = if from { (i, other) } else { (other, i) };
            match rank(used).cmp(&rank(user)) {
                std::cmp::Ordering::Equal => true,
                std::cmp::Ordering::Less => !from,
                std::cmp::Ordering::Greater => from,
            }
        };
        // Each line end gets its own place along the edge, ordered by where the far end is.
        // Keyed by (box, top side?); each end is (far end's x, line, is it the user's end?).
        let mut ports: BTreeMap<(usize, bool), Vec<End>> = BTreeMap::new();
        for (k, &(a, b)) in lines.iter().enumerate() {
            ports
                .entry((a, top_side(a, b, true)))
                .or_default()
                .push((x[&b], k, true));
            ports
                .entry((b, top_side(b, a, false)))
                .or_default()
                .push((x[&a], k, false));
        }
        let mut at: BTreeMap<(usize, bool), f64> = BTreeMap::new();
        for ((i, _), list) in &mut ports {
            list.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.1.cmp(&q.1)));
            let n = list.len() as f64;
            for (j, &(_, k, from)) in list.iter().enumerate() {
                at.insert(
                    (k, from),
                    x[i] - bw * 0.35 + bw * 0.7 * (j as f64 + 0.5) / n,
                );
            }
        }
        o.push_str("<g>");
        for (k, &(a, b)) in lines.iter().enumerate() {
            let (x1, x2) = (at[&(k, true)], at[&(k, false)]);
            let up = rank(b) > rank(a);
            let d = if rank(a) == rank(b) {
                let y1 = y(a);
                format!(
                    "M{x1:.1} {y1:.1}C{x1:.1} {:.1} {x2:.1} {:.1} {x2:.1} {y1:.1}",
                    y1 - 40.0,
                    y1 - 40.0
                )
            } else if up {
                let (y1, y2) = (y(a), y(b) + BH);
                let m = (y1 - y2) / 2.0;
                format!(
                    "M{x1:.1} {y1:.1}C{x1:.1} {:.1} {x2:.1} {:.1} {x2:.1} {y2:.1}",
                    y1 - m,
                    y2 + m
                )
            } else {
                let (y1, y2) = (y(a) + BH, y(b));
                let m = (y2 - y1) / 2.0;
                format!(
                    "M{x1:.1} {y1:.1}C{x1:.1} {:.1} {x2:.1} {:.1} {x2:.1} {y2:.1}",
                    y1 + m,
                    y2 - m
                )
            };
            let (class, head) = if up { ("ln up", "ahu") } else { ("ln", "ah") };
            let _ = write!(
                o,
                "<path d=\"{d}\" class=\"{class} e{a} e{b}\" marker-end=\"url(#{head})\"/>"
            );
        }
        o.push_str("</g>");
        let chars = ((bw - 26.0) / 6.9) as usize;
        for &i in &here {
            let near: String = lines
                .iter()
                .filter_map(|&(a, b)| match (a == i, b == i) {
                    (true, _) => Some(format!(" m{b}")),
                    (_, true) => Some(format!(" m{a}")),
                    _ => None,
                })
                .collect();
            o.push_str(&self.boxed(i, x[&i] - bw / 2.0, y(i), bw, chars, &near));
        }
        o
    }

    /// A crate's box: its glyph and name, then two lines of what it does.
    fn boxed(&self, i: usize, bx: f64, by: f64, bw: f64, chars: usize, near: &str) -> String {
        let p = &self.parts[i];
        let name = shorten(&format!("{} {}", p.glyph, p.node.name), (bw / 9.2) as usize);
        let mut o = format!(
            "<g class=\"box k{i}{near}\" style=\"--series:var(--repo{})\"><title>{}</title>\
<rect x=\"{bx:.1}\" y=\"{by:.1}\" width=\"{bw:.1}\" height=\"{BH}\" rx=\"8\" class=\"bx\"/>\
<rect x=\"{bx:.1}\" y=\"{by:.1}\" width=\"5\" height=\"{BH}\" rx=\"2\" class=\"tab\"/>\
<text x=\"{:.1}\" y=\"{:.1}\" class=\"nm\">{}</text>",
            p.series,
            esc(&format!("{}: {}", p.node.name, p.says)),
            bx + 16.0,
            by + 22.0,
            esc(&name)
        );
        for (k, line) in two_lines(&p.says, chars).iter().enumerate() {
            let _ = write!(
                o,
                "<text x=\"{:.1}\" y=\"{:.1}\" class=\"ds\">{}</text>",
                bx + 16.0,
                by + 40.0 + k as f64 * 14.0,
                esc(line)
            );
        }
        o.push_str("</g>");
        o
    }
}

/// At most two lines of `width` characters; the second ends in … when the text runs on.
fn two_lines(text: &str, width: usize) -> Vec<String> {
    let mut lines = wrap(text, width.max(4));
    if lines.len() > 2 {
        lines.truncate(2);
        let last = &lines[1];
        let keep: String = last.chars().take(width.max(4) - 1).collect();
        lines[1] = format!("{}…", keep.trim_end_matches([',', ';', ':', ' ']));
    }
    lines.retain(|l| !l.is_empty());
    lines
}

/// The longest chain of uses, from the crate that starts it to the one it ends on. A use that
/// closes a cycle is left out of the search; ties go to the chain met first.
fn journey(uses: &BTreeSet<(usize, usize)>, count: usize) -> Option<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); count];
    for &(a, b) in uses {
        out[a].push(b);
    }
    // Memoised depth-first search; `open` marks the crates on the current path.
    fn longest(
        i: usize,
        out: &[Vec<usize>],
        memo: &mut [Option<Vec<usize>>],
        open: &mut [bool],
    ) -> Vec<usize> {
        if let Some(chain) = &memo[i] {
            return chain.clone();
        }
        open[i] = true;
        let mut best: Vec<usize> = Vec::new();
        for &j in &out[i] {
            if open[j] {
                continue;
            }
            let chain = longest(j, out, memo, open);
            if chain.len() > best.len() {
                best = chain;
            }
        }
        open[i] = false;
        best.insert(0, i);
        memo[i] = Some(best.clone());
        best
    }
    let mut memo = vec![None; count];
    let mut open = vec![false; count];
    let mut best: Vec<usize> = Vec::new();
    for i in 0..count {
        let chain = longest(i, &out, &mut memo, &mut open);
        if chain.len() > best.len() {
            best = chain;
        }
    }
    (best.len() > 1).then_some(best)
}

/// The journey: each crate of the chain a step down, from the one that starts it to the one
/// every step rests on.
fn journey_sheet(parts: &[Part], chain: &[usize], repos: &[String], vocab: &Vocab) -> String {
    let first = &parts[chain[0]].node.name;
    let last = &parts[chain[chain.len() - 1]].node.name;
    let crossed: BTreeSet<&str> = chain.iter().map(|&i| parts[i].node.repo.as_str()).collect();
    let mut o = heading(
        "A journey",
        &format!(
            "The longest chain of uses: {first} down to {last}, {} in {} of {}",
            plural(chain.len(), "crate", "crates"),
            crossed.len(),
            plural(repos.len(), "repository", "repositories")
        ),
    );
    let n = chain.len() as f64;
    let span = W - 160.0;
    let bw = BW.min((span - (n - 1.0) * GAP) / n);
    let drop = ((H - TOP - FOOT - 40.0 - BH) / (n - 1.0).max(1.0)).min(110.0);
    let at = |k: usize| (80.0 + k as f64 * (bw + GAP), TOP + 20.0 + k as f64 * drop);
    for k in 1..chain.len() {
        let ((x0, y0), (x1, y1)) = (at(k - 1), at(k));
        let (a, b) = (chain[k - 1], chain[k]);
        let up = match (parts[a].node.layer, parts[b].node.layer) {
            (Some(la), Some(lb)) => lb > la,
            _ => false,
        };
        let (class, head) = if up { ("ln up", "ahu") } else { ("ln", "ah") };
        let (sx, sy, ex, ey) = (x0 + bw, y0 + BH / 2.0, x1 + bw / 2.0, y1);
        let _ = write!(
            o,
            "<path d=\"M{sx:.1} {sy:.1}C{:.1} {sy:.1} {ex:.1} {:.1} {ex:.1} {ey:.1}\" class=\"{class} e{a} e{b}\" marker-end=\"url(#{head})\"/>",
            ex,
            (sy + ey) / 2.0
        );
    }
    let sheet = Sheet {
        parts,
        series: 0,
        vocab,
    };
    let chars = ((bw - 26.0) / 6.9) as usize;
    for (k, &i) in chain.iter().enumerate() {
        let (x, y) = at(k);
        let mut near = String::new();
        if k > 0 {
            let _ = write!(near, " m{}", chain[k - 1]);
        }
        if k + 1 < chain.len() {
            let _ = write!(near, " m{}", chain[k + 1]);
        }
        o.push_str(&sheet.boxed(i, x, y, bw, chars, &near));
        let layer = parts[i]
            .node
            .layer
            .map_or("no layer".to_string(), |l| format!("L{l}"));
        let _ = write!(
            o,
            "<text x=\"{:.1}\" y=\"{:.1}\" class=\"layn\">{} · {}</text>",
            x,
            y + BH + 18.0,
            layer,
            esc(&parts[i].node.repo)
        );
    }
    o
}
