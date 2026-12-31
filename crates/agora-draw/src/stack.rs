//! The stack as one inline SVG: layers down, one column per repository.

use crate::risers::{self, GAP, LANE, Riser, Spot};
use crate::text::{esc, shorten, slot_in, wrap};
use agora_graph::Graph;
use agora_layout::StackLayout;
use agora_model::{NodeId, Vocab};
use std::collections::BTreeMap;

const BOX_H: usize = 22;
const PAD: usize = 8;
const LABEL_W: usize = 150;
const COL_GAP: usize = 14;
const HEAD_H: usize = 44;
const MAX_CHARS: usize = 26;
const EMPTY_H: usize = 30;

/// One layer, top first, or the row of crates that need a plate.
pub(crate) struct Band {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) plate: bool,
    /// Its crates, a cell per repository.
    pub(crate) cells: Vec<Vec<NodeId>>,
}

/// An approximate width in pixels of text in 12 pixel monospace.
fn text_w(chars: usize) -> usize {
    chars * 37 / 5 + 1
}

pub(crate) fn bands(layout: &StackLayout, vocab: &Vocab) -> Vec<Band> {
    let empty = || vec![Vec::new(); layout.columns.len()];
    let mut out: Vec<Band> = (0..=7u8)
        .rev()
        .map(|layer| Band {
            id: format!("L{layer}"),
            name: vocab.layer(layer).map_or(String::new(), |l| l.name.clone()),
            plate: false,
            cells: layout
                .layered
                .iter()
                .find(|r| r.layer == layer)
                .map_or_else(empty, |r| r.cells.clone()),
        })
        .collect();
    let cells: Vec<Vec<NodeId>> = layout
        .unlabelled
        .iter()
        .map(|rows| rows.iter().flat_map(|r| r.1.iter().cloned()).collect())
        .collect();
    if cells.iter().any(|c| !c.is_empty()) {
        out.push(Band {
            id: "?".to_string(),
            name: "needs a plate".to_string(),
            plate: true,
            cells,
        });
    }
    out
}

/// The label a crate's box shows: its name without the column's shared prefix.
pub(crate) fn box_label(name: &str, prefix: Option<&String>) -> String {
    let rest = prefix
        .and_then(|p| name.strip_prefix(p.as_str()))
        .filter(|r| !r.is_empty())
        .unwrap_or(name);
    shorten(rest, MAX_CHARS)
}

/// Where everything on the stack stands, in pixels.
struct Places {
    width: usize,
    height: usize,
    /// The left edge of each column, and the gutter after it.
    columns: Vec<usize>,
    gutters: Vec<usize>,
    /// The upper edge of each band; the first is `top`.
    tops: Vec<usize>,
    top: usize,
    spots: BTreeMap<NodeId, Spot>,
}

/// The width of a box in each column, from its longest label, and how many stand in a row,
/// from its fullest cell.
fn box_sizes(graph: &Graph, layout: &StackLayout, bands: &[Band]) -> (Vec<usize>, Vec<usize>) {
    let cols = layout.columns.len();
    let mut box_w = vec![90usize; cols];
    let mut per_row = vec![1usize; cols];
    for c in 0..cols {
        let prefix = layout.prefixes.get(c).and_then(Option::as_ref);
        let mut longest = shorten(&layout.columns[c], MAX_CHARS).chars().count();
        let mut most = 0;
        for band in bands {
            most = most.max(band.cells[c].len());
            for id in &band.cells[c] {
                if let Some(n) = graph.node(id) {
                    longest = longest.max(box_label(&n.name, prefix).chars().count());
                }
            }
        }
        box_w[c] = box_w[c].max(text_w(longest) + 16);
        per_row[c] = match most {
            0..=4 => 1,
            5..=12 => 2,
            _ => 3,
        };
    }
    (box_w, per_row)
}

/// Give every column, band and box its place, with room for the risers.
fn places(graph: &Graph, layout: &StackLayout, bands: &[Band], risers: &[Riser]) -> Places {
    let cols = layout.columns.len();
    let (box_w, per_row) = box_sizes(graph, layout, bands);
    let lanes = risers::lanes(risers, cols);
    let col_w: Vec<usize> = (0..cols)
        .map(|c| per_row[c] * box_w[c] + (per_row[c] - 1) * GAP + 2 * PAD)
        .collect();
    let mut col_x = Vec::with_capacity(cols);
    let mut gutters = Vec::with_capacity(cols);
    let mut x = LABEL_W;
    for (w, lanes) in col_w.iter().zip(&lanes) {
        col_x.push(x);
        gutters.push(x + w);
        x += w + lanes * LANE + COL_GAP;
    }
    let width = x.max(LABEL_W + 40);

    // Band heights and box positions.
    let mut spots: BTreeMap<NodeId, Spot> = BTreeMap::new();
    let mut tops = Vec::new();
    let top = HEAD_H + risers::label_room(risers);
    let mut y = top;
    for band in bands {
        let label_lines = wrap(&band.name, 18).len();
        let label_h = 18 + label_lines * 12 + 6;
        let rows = (0..cols)
            .map(|c| band.cells[c].len().div_ceil(per_row[c]))
            .max()
            .unwrap_or(0);
        let content_h = if rows > 0 {
            rows * (BOX_H + GAP) + GAP
        } else {
            0
        };
        tops.push(y);
        for c in 0..cols {
            for (i, id) in band.cells[c].iter().enumerate() {
                let (row, col) = (i / per_row[c], i % per_row[c]);
                spots.insert(
                    id.clone(),
                    Spot {
                        x: col_x[c] + PAD + col * (box_w[c] + GAP),
                        y: y + GAP + row * (BOX_H + GAP),
                        w: box_w[c],
                    },
                );
            }
        }
        y += content_h.max(label_h).max(EMPTY_H);
    }
    Places {
        width,
        height: y + 4,
        columns: col_x,
        gutters,
        tops,
        top,
        spots,
    }
}

/// The SVG for the whole stack. Every crate box links to `#card-<slug>`.
pub fn svg(
    graph: &Graph,
    layout: &StackLayout,
    vocab: &Vocab,
    slugs: &BTreeMap<NodeId, String>,
) -> String {
    let bands = bands(layout, vocab);
    let column_of: BTreeMap<NodeId, usize> = bands
        .iter()
        .flat_map(|b| b.cells.iter().enumerate())
        .flat_map(|(c, cell)| cell.iter().map(move |id| (id.clone(), c)))
        .collect();
    let risers = risers::plan(graph, &column_of);
    let places = places(graph, layout, &bands, &risers);
    let (width, height) = (places.width, places.height);

    let mut out = String::new();
    out.push_str(&format!(
        "<svg id=\"stack\" viewBox=\"0 0 {width} {height}\" \
width=\"{width}\" height=\"{height}\" role=\"img\" aria-label=\"The stack: layers down, repositories across\">\n"
    ));
    out.push_str(
        "<defs><marker id=\"arrow\" viewBox=\"0 0 8 8\" refX=\"7\" refY=\"4\" markerWidth=\"7\" \
markerHeight=\"7\" orient=\"auto\"><path d=\"M0 0 L8 4 L0 8 z\" class=\"head\"/></marker></defs>\n",
    );
    heads(&mut out, graph, layout, &places);
    rules(&mut out, &bands, &places);
    // Behind the boxes.
    upward_uses(&mut out, graph, &places);
    boxes(&mut out, graph, layout, &bands, &places, slugs);
    out.push_str(&risers::svg(
        &risers,
        &places.spots,
        &places.gutters,
        places.top,
    ));
    out.push_str("</svg>\n");
    out
}

/// Each repository's name over its column, with what its crates' names share.
fn heads(out: &mut String, graph: &Graph, layout: &StackLayout, places: &Places) {
    for (c, name) in layout.columns.iter().enumerate() {
        out.push_str(&format!(
            "<text x=\"{}\" y=\"18\" class=\"repo\" style=\"--series:var(--repo{})\"><title>{}</title>{}</text>\n",
            places.columns[c] + PAD, slot_in(graph, name),
            esc(name),
            esc(&shorten(name, MAX_CHARS))
        ));
        let note = match layout.prefixes.get(c).and_then(Option::as_ref) {
            Some(p) => Some(p.clone()),
            None if graph.crates_in(name).is_empty() => Some("git only".to_string()),
            None => None,
        };
        if let Some(note) = note {
            out.push_str(&format!(
                "<text x=\"{}\" y=\"34\" class=\"muted small\">{}</text>\n",
                places.columns[c] + PAD,
                esc(&shorten(&note, MAX_CHARS))
            ));
        }
    }
}

/// The line over each band, and its layer's name.
fn rules(out: &mut String, bands: &[Band], places: &Places) {
    let width = places.width;
    for (band, top) in bands.iter().zip(&places.tops) {
        out.push_str(&format!(
            "<line x1=\"0\" y1=\"{top}\" x2=\"{width}\" y2=\"{top}\" class=\"rule\"/>\n"
        ));
        let tone = if band.plate { "amber" } else { "bright" };
        out.push_str(&format!(
            "<text x=\"4\" y=\"{}\" class=\"{tone}\">{}</text>\n",
            top + 16,
            esc(&band.id)
        ));
        for (i, line) in wrap(&band.name, 18).iter().enumerate() {
            out.push_str(&format!(
                "<text x=\"4\" y=\"{}\" class=\"muted small\">{}</text>\n",
                top + 30 + i * 12,
                esc(line)
            ));
        }
    }
}

/// The uses that depend upward.
fn upward_uses(out: &mut String, graph: &Graph, places: &Places) {
    for (a, b) in graph.layer_violations() {
        if let (Some(from), Some(to)) = (places.spots.get(&a), places.spots.get(&b)) {
            let title = format!(
                "{} uses {}",
                graph.node(&a).map_or(a.0.clone(), |n| n.name.clone()),
                graph.node(&b).map_or(b.0.clone(), |n| n.name.clone())
            );
            out.push_str(&format!(
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" class=\"bad\" marker-end=\"url(#arrow)\">\
<title>{}</title></line>\n",
                from.x + from.w / 2,
                from.y,
                to.x + to.w / 2,
                to.y + BOX_H,
                esc(&title)
            ));
        }
    }
}

/// The crates, in band order.
fn boxes(
    out: &mut String,
    graph: &Graph,
    layout: &StackLayout,
    bands: &[Band],
    places: &Places,
    slugs: &BTreeMap<NodeId, String>,
) {
    for band in bands {
        for (c, cell) in band.cells.iter().enumerate() {
            let series = slot_in(graph, &layout.columns[c]);
            let prefix = layout.prefixes.get(c).and_then(Option::as_ref);
            for id in cell {
                let (Some(n), Some(spot), Some(slug)) =
                    (graph.node(id), places.spots.get(id), slugs.get(id))
                else {
                    continue;
                };
                let class = if band.plate { "box plate" } else { "box" };
                out.push_str(&format!(
                    "<a href=\"#card-{slug}\" style=\"--series:var(--repo{series})\"><title>{}/{}</title>\
<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{BOX_H}\" rx=\"2\" class=\"{class}\"/>\
<text x=\"{}\" y=\"{}\" class=\"bright\">{}</text></a>\n",
                    esc(&n.repo),
                    esc(&n.name),
                    spot.x,
                    spot.y,
                    spot.w,
                    spot.x + 8,
                    spot.y + 15,
                    esc(&box_label(&n.name, prefix))
                ));
            }
        }
    }
}
