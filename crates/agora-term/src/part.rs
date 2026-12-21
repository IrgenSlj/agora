//! Part cards: what one crate or format is, where it sits and what it leans on.

use super::*;
use agora_layout::depths;
use agora_model::agora_json::{self, Object};
use agora_model::{EdgeKind, Value};

/// The width of the field names, and the gap after them.
pub(crate) const LABEL_W: usize = 9;
/// Where values start: two spaces of indent plus the field name column.
pub(crate) const VALUE_COL: usize = 2 + LABEL_W;

/// Crates whose name is `name`, or whose `repo/name` is `name`, then formats whose id,
/// `ID@V` or node id is `name`, in graph order.
pub fn find_parts<'a>(graph: &'a Graph, name: &str) -> Vec<&'a Node> {
    graph
        .nodes()
        .iter()
        .filter(|n| match n.id.is_crate() {
            true => n.name == name || format!("{}/{}", n.repo, n.name) == name,
            false => {
                n.id.is_format()
                    && (n.id.0 == name
                        || format::handle(n) == name
                        || attr_str(n, "format.id").is_some_and(|id| id == name))
            }
        })
        .collect()
}

/// Up to three crate names or format handles that start like `text` or contain it, best
/// match first.
pub fn near_names(graph: &Graph, text: &str) -> Vec<String> {
    let text = text.to_lowercase();
    let mut names: Vec<String> = graph
        .nodes()
        .iter()
        .filter_map(|n| match n.id.is_format() {
            true => Some(format::handle(n).to_string()),
            false => n.id.is_crate().then(|| n.name.clone()),
        })
        .filter(|name| {
            let name = name.to_lowercase();
            name.contains(&text) || common_prefix(&name, &text) >= 3
        })
        .collect();
    names.sort();
    names.dedup();
    names.sort_by_key(|n| std::cmp::Reverse(common_prefix(&n.to_lowercase(), &text)));
    names.truncate(3);
    names
}

fn common_prefix(a: &str, b: &str) -> usize {
    a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count()
}

/// A crate with what the card shows about its neighbours.
struct Part<'a> {
    node: &'a Node,
    depth: usize,
    uses: Vec<&'a Node>,
    used_by: Vec<&'a Node>,
}

fn collect<'a>(graph: &'a Graph, ids: &[NodeId]) -> Vec<Part<'a>> {
    let depth = depths(graph);
    let nodes = |list: Vec<&NodeId>| -> Vec<&'a Node> {
        let mut v: Vec<&'a Node> = list.into_iter().filter_map(|id| graph.node(id)).collect();
        v.sort_by(|a, b| (&a.name, &a.repo).cmp(&(&b.name, &b.repo)));
        v.dedup_by(|a, b| a.id == b.id);
        v
    };
    ids.iter()
        .filter(|id| id.is_crate())
        .filter_map(|id| graph.node(id))
        .map(|node| Part {
            node,
            depth: depth.get(&node.id).copied().unwrap_or(0),
            uses: nodes(graph.uses(&node.id)),
            used_by: nodes(graph.used_by(&node.id)),
        })
        .collect()
}

fn plated(n: &Node) -> Option<u8> {
    n.layer.filter(|l| *l <= 7)
}

fn from_config(n: &Node) -> bool {
    attr_str(n, "layer.from").is_some_and(|f| f == "config")
}

/// A name as the card writes it: with its repository when that differs.
fn shown_name(of: &Node, from: &Node) -> String {
    if of.repo == from.repo {
        of.name.clone()
    } else {
        format!("{}/{}", of.repo, of.name)
    }
}

pub(crate) fn words(text: &str, tone: Tone) -> Vec<Line> {
    text.split_whitespace()
        .map(|w| vec![cell(w, tone)])
        .collect()
}

/// Cuts one atom that is wider than `w` into lines.
fn split_atom(atom: Line, w: usize) -> Vec<Line> {
    if atom.len() == 1 {
        let Cell(text, tone) = &atom[0];
        return chunks(text, w)
            .into_iter()
            .map(|c| vec![cell(&c, *tone)])
            .collect();
    }
    let mut cells = atom.into_iter();
    let glyph = cells.next().expect("an atom has a glyph");
    let name = cells.next().expect("an atom has a name");
    let rest: Vec<Cell> = cells.collect();
    let mut lines: Vec<Line> = split_name(&name.0, w.saturating_sub(2))
        .into_iter()
        .enumerate()
        .map(|(i, piece)| {
            let lead = if i == 0 {
                Cell(glyph.0.clone(), glyph.1)
            } else {
                cell("  ", Tone::Normal)
            };
            vec![lead, Cell(piece, name.1)]
        })
        .collect();
    if !rest.is_empty() {
        let last = lines.last_mut().expect("a name has one piece");
        if line_len(last) + line_len(&rest) <= w {
            last.extend(rest);
        } else {
            let mut next: Line = vec![cell("  ", Tone::Normal)];
            next.extend(rest);
            lines.push(next);
        }
    }
    lines
}

/// Lays atoms side by side, `sep` between them, in lines of at most `w`.
pub(crate) fn flow(atoms: Vec<Line>, sep: &str, w: usize) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    let mut cur: Line = Vec::new();
    for atom in atoms {
        if line_len(&atom) > w {
            if !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
            }
            let mut pieces = split_atom(atom, w);
            cur = pieces.pop().unwrap_or_default();
            lines.extend(pieces);
            continue;
        }
        if cur.is_empty() {
            cur = atom;
        } else if line_len(&cur) + len(sep) + line_len(&atom) <= w {
            cur.push(cell(sep, Tone::Normal));
            cur.extend(atom);
        } else {
            lines.push(std::mem::replace(&mut cur, atom));
        }
    }
    if !cur.is_empty() || lines.is_empty() {
        lines.push(cur);
    }
    lines
}

pub(crate) fn row(out: &mut String, style: &Style, label: &str, lines: &[Line]) {
    for (i, line) in lines.iter().enumerate() {
        out.push_str("  ");
        if i == 0 {
            out.push_str(&style.paint(Tone::Muted, &pad(label, LABEL_W)));
        } else {
            out.push_str(&" ".repeat(LABEL_W));
        }
        out.push_str(&paint_line(style, line, 0));
        out.push('\n');
    }
}

pub(crate) fn glyph_of(vocab: &Vocab, style: &Style, kind: &str) -> String {
    vocab.kind(kind).map_or("?".to_string(), |k| {
        if style.ascii {
            k.ascii.clone()
        } else {
            k.glyph.clone()
        }
    })
}

/// A list of crates as `glyph name` atoms, with ` L1` after a labelled one.
fn crate_atoms(list: &[&Node], from: &Node, vocab: &Vocab, style: &Style) -> Vec<Line> {
    list.iter()
        .map(|n| {
            let mut atom: Line = vec![
                cell(
                    &format!("{} ", glyph_of(vocab, style, &n.kind)),
                    Tone::Normal,
                ),
                cell(&shown_name(n, from), Tone::Bright),
            ];
            if let Some(l) = plated(n) {
                atom.push(cell(&format!(" L{l}"), Tone::Muted));
            }
            atom
        })
        .collect()
}

fn strings(v: &Value) -> Option<Vec<String>> {
    v.as_array()?
        .iter()
        .map(|x| x.as_str().map(str::to_string))
        .collect()
}

/// What `cargo.third_party` says: a count, or a list of names.
fn outside_line(n: &Node, w: usize) -> Vec<Line> {
    let dim = |t: &str| vec![vec![cell(t, Tone::Dim)]];
    match n.attrs.get("cargo.third_party") {
        None => dim("not read"),
        Some(v) => {
            if let Some(names) = strings(v) {
                if names.is_empty() {
                    return dim("none");
                }
                let head = format!("{}:", plural(names.len(), "crate", "crates"));
                let mut atoms = words(&head, Tone::Normal);
                atoms.extend(names.iter().map(|s| vec![cell(s, Tone::Bright)]));
                flow(atoms, " ", w)
            } else {
                match v.as_u64() {
                    Some(0) => dim("none"),
                    Some(c) => vec![vec![cell(
                        &plural(c as usize, "crate", "crates"),
                        Tone::Normal,
                    )]],
                    None => dim("not read"),
                }
            }
        }
    }
}

fn modules_line(n: &Node, w: usize) -> Vec<Line> {
    let Some(mods) = n.attrs.get("cargo.modules").and_then(strings) else {
        return vec![vec![cell("not read", Tone::Dim)]];
    };
    if mods.is_empty() {
        return vec![vec![cell("none", Tone::Dim)]];
    }
    let head = format!("{}:", plural(mods.len(), "module", "modules"));
    let mut atoms = words(&head, Tone::Normal);
    atoms.extend(mods.iter().map(|s| vec![cell(s, Tone::Bright)]));
    flow(atoms, " ", w)
}

/// Reads and edits agents made in the crate, when the view was asked for them.
fn spend_line(n: &Node, w: usize) -> Option<Vec<Line>> {
    let (reads, edits, sessions) = spend(n)?;
    if reads + edits == 0 {
        return Some(vec![vec![cell("no reads or edits", Tone::Dim)]]);
    }
    let text = format!(
        "{}, {} in {}",
        plural(reads as usize, "read", "reads"),
        plural(edits as usize, "edit", "edits"),
        plural(sessions as usize, "session", "sessions"),
    );
    Some(flow(words(&text, Tone::Normal), " ", w))
}

/// Reads, edits and sessions from the `spend.` attributes, which only `--spend` sets.
pub(crate) fn spend(n: &Node) -> Option<(u64, u64, u64)> {
    Some((
        attr_u64(n, "spend.reads")?,
        attr_u64(n, "spend.edits")?,
        attr_u64(n, "spend.sessions")?,
    ))
}

fn release_line(n: &Node, w: usize) -> Vec<Line> {
    let mut atoms: Vec<Line> = Vec::new();
    if let Some(v) = attr_str(n, "cargo.version") {
        atoms.push(vec![cell(&v, Tone::Normal)]);
    }
    if let Some(l) = attr_str(n, "cargo.license") {
        atoms.extend(words(&l, Tone::Muted));
    }
    if atoms.is_empty() {
        return vec![vec![cell("not set", Tone::Dim)]];
    }
    flow(atoms, " ", w)
}

/// The two checks a card can show, each as words.
fn check_groups(graph: &Graph, p: &Part, vocab: &Vocab) -> Vec<Vec<Line>> {
    let Some(layer) = plated(p.node) else {
        return Vec::new();
    };
    let mut groups = Vec::new();
    let broken: Vec<&Node> = graph
        .layer_violations()
        .into_iter()
        .filter(|(from, _)| *from == p.node.id)
        .filter_map(|(_, to)| graph.node(&to))
        .collect();
    if broken.is_empty() {
        groups.push(words(
            "layer rule ok: every dependency points down",
            Tone::Bright,
        ));
    } else {
        let names: Vec<String> = broken
            .iter()
            .map(|b| format!("{} (L{})", shown_name(b, p.node), b.layer.unwrap_or(0)))
            .collect();
        groups.push(words(
            &format!(
                "layer rule broken: L{layer} depends upward on {}",
                names.join(", ")
            ),
            Tone::Alert,
        ));
    }
    if vocab.kind(&p.node.kind).is_some() {
        let origin = if from_config(p.node) { " (config)" } else { "" };
        groups.push(words(
            &format!("plate ok: layer {layer}, kind {}{origin}", p.node.kind),
            Tone::Bright,
        ));
    } else {
        groups.push(words(
            &format!("plate wrong: kind {} is not in the vocabulary", p.node.kind),
            Tone::Alert,
        ));
    }
    if let Some((_, own, plate)) = graph
        .plate_conflicts()
        .into_iter()
        .find(|(id, _, _)| *id == p.node.id)
    {
        groups.push(words(
            &format!("plate conflict: crate says L{own}, config says L{plate}; the crate wins"),
            Tone::Amber,
        ));
    }
    groups
}

fn card(graph: &Graph, p: &Part, vocab: &Vocab, style: &Style) -> String {
    let w = style.width.saturating_sub(VALUE_COL).max(12);
    let n = p.node;
    let mut out = String::new();

    let (badge, badge_tone) = match plated(n) {
        Some(l) => (format!("L{l}"), Tone::Bright),
        None => ("NEEDS A PLATE".to_string(), Tone::Amber),
    };
    let mut head: Vec<Line> = split_name(&n.name, style.width.max(1))
        .into_iter()
        .map(|piece| vec![cell(&piece, Tone::Bright)])
        .collect();
    let last = head.last_mut().expect("a name has one piece");
    if line_len(last) + 2 + len(&badge) <= style.width {
        last.push(cell("  ", Tone::Normal));
        last.push(cell(&badge, badge_tone));
    } else {
        head.push(vec![cell(&badge, badge_tone)]);
    }
    for line in &head {
        out.push_str(&paint_line(style, line, 0));
        out.push('\n');
    }

    let kind = match vocab.kind(&n.kind) {
        Some(k) => {
            let g = if style.ascii { &k.ascii } else { &k.glyph };
            let mut atoms: Vec<Line> = vec![
                vec![cell(g, Tone::Normal)],
                vec![cell(&k.label, Tone::Bright), cell(",", Tone::Muted)],
            ];
            atoms.extend(words(&k.meaning, Tone::Muted));
            flow(atoms, " ", w)
        }
        None => vec![vec![cell(&n.kind, Tone::Bright)]],
    };
    row(&mut out, style, "KIND", &kind);

    let mut repo: Vec<Line> = vec![vec![cell(&n.repo, Tone::Normal)]];
    if let Some(dir) = attr_str(n, "cargo.manifest_dir").filter(|d| d != ".") {
        repo.push(vec![cell(&dir, Tone::Muted)]);
    }
    row(&mut out, style, "REPO", &flow(repo, "  ", w));

    let layer = match plated(n) {
        Some(l) => {
            let mut atoms = vec![vec![cell(&format!("L{l}"), Tone::Bright)]];
            if let Some(def) = vocab.layer(l) {
                atoms.extend(words(&def.name, Tone::Normal));
            }
            if from_config(n) {
                atoms.push(vec![
                    cell(" ", Tone::Normal),
                    cell("from config", Tone::Muted),
                ]);
            }
            flow(atoms, " ", w)
        }
        None => vec![vec![cell("not labelled", Tone::Amber)]],
    };
    row(&mut out, style, "LAYER", &layer);

    let mut atoms = vec![vec![cell(&format!("d{},", p.depth), Tone::Bright)]];
    atoms.extend(words(&depth_name(p.depth), Tone::Muted));
    row(&mut out, style, "DEPTH", &flow(atoms, " ", w));

    let says = match &n.description {
        Some(d) => flow(words(d, Tone::Normal), " ", w),
        None => vec![vec![cell("no description yet", Tone::Dim)]],
    };
    row(&mut out, style, "SAYS", &says);

    let uses = if p.uses.is_empty() {
        vec![vec![cell("nothing", Tone::Dim)]]
    } else {
        flow(crate_atoms(&p.uses, n, vocab, style), "  ", w)
    };
    row(&mut out, style, "USES", &uses);
    let used_by = if p.used_by.is_empty() {
        vec![vec![cell("nothing in its repo", Tone::Dim)]]
    } else {
        flow(crate_atoms(&p.used_by, n, vocab, style), "  ", w)
    };
    row(&mut out, style, "USED BY", &used_by);
    for (label, role) in [("WRITES", EdgeKind::Writes), ("READS", EdgeKind::Reads)] {
        let atoms = format::of_crate(graph, &n.id, role, vocab, style);
        if !atoms.is_empty() {
            row(&mut out, style, label, &flow(atoms, "  ", w));
        }
    }
    row(&mut out, style, "OUTSIDE", &outside_line(n, w));
    row(&mut out, style, "PARTS", &modules_line(n, w));
    row(&mut out, style, "RELEASE", &release_line(n, w));
    if let Some(line) = spend_line(n, w) {
        row(&mut out, style, "SPEND", &line);
    }

    let groups = check_groups(graph, p, vocab);
    if !groups.is_empty() {
        let one_line = groups
            .iter()
            .map(|g| g.iter().map(line_len).sum::<usize>() + g.len() - 1)
            .sum::<usize>()
            + 3 * (groups.len() - 1);
        let lines: Vec<Line> = if one_line <= w {
            let atoms: Vec<Line> = groups
                .into_iter()
                .enumerate()
                .map(|(i, g)| {
                    let mut text: Line = Vec::new();
                    if i > 0 {
                        text.push(cell("   ", Tone::Normal));
                    }
                    for (j, word) in g.into_iter().flatten().enumerate() {
                        if j > 0 {
                            text.push(cell(" ", Tone::Normal));
                        }
                        text.push(word);
                    }
                    text
                })
                .collect();
            vec![atoms.into_iter().flatten().collect()]
        } else {
            groups.into_iter().flat_map(|g| flow(g, " ", w)).collect()
        };
        row(&mut out, style, "checks", &lines);
    }

    if plated(n).is_none() {
        let line =
            |tone: Tone, indent: &str, text: &str| format!("{indent}{}\n", style.paint(tone, text));
        out.push_str(&line(
            Tone::Muted,
            "  ",
            "to place it, add to its Cargo.toml:",
        ));
        out.push_str(&line(Tone::Normal, "    ", "[package.metadata.agora]"));
        out.push_str(&line(Tone::Normal, "    ", "layer = N   # 0 to 7"));
        out.push_str(&line(
            Tone::Muted,
            "  ",
            "or to the configuration (N is 0 to 7):",
        ));
        let full = format!("\"plates\": {{\"{}\": {{\"{}\": N}}}}", n.repo, n.name);
        if 4 + len(&full) <= style.width {
            out.push_str(&line(Tone::Normal, "    ", &full));
        } else {
            let head = format!("\"plates\": {{\"{}\": {{", n.repo);
            for piece in split_name(&head, style.width.saturating_sub(4)) {
                out.push_str(&line(Tone::Normal, "    ", &piece));
            }
            let tail = format!("\"{}\": N}}}}", n.name);
            for piece in split_name(&tail, style.width.saturating_sub(6)) {
                out.push_str(&line(Tone::Normal, "      ", &piece));
            }
        }
    }
    out
}

/// One card per named crate, then the kinds of part and a footer.
pub fn render_parts(graph: &Graph, ids: &[NodeId], vocab: &Vocab, style: &Style) -> String {
    let parts = collect(graph, ids);
    let note = "what each part is, where it sits, what it leans on";
    let mut out = if len("PART CARDS") + 2 + len(note) <= style.width {
        heading(style, "PART CARDS", Tone::Bright, note)
    } else {
        let mut head = heading(style, "PART CARDS", Tone::Bright, "");
        head.push_str(&style.paint(Tone::Muted, note));
        head.push('\n');
        head
    };
    let formats: Vec<&Node> = ids
        .iter()
        .filter(|id| id.is_format())
        .filter_map(|id| graph.node(id))
        .collect();
    // Cards follow the order asked for, crates and formats alike.
    for id in ids {
        let text = match parts.iter().find(|p| &p.node.id == id) {
            Some(p) => card(graph, p, vocab, style),
            None => match formats.iter().find(|f| &f.id == id) {
                Some(f) => format::card(graph, f, vocab, style),
                None => continue,
            },
        };
        out.push('\n');
        out.push_str(&text);
    }

    out.push('\n');
    out.push_str(&heading(style, "KINDS OF PART", Tone::Bright, ""));
    let label_w = vocab.kinds.iter().map(|k| len(&k.label)).max().unwrap_or(0);
    let w = style.width.saturating_sub(4 + label_w + 2).max(12);
    for k in &vocab.kinds {
        let g = if style.ascii { &k.ascii } else { &k.glyph };
        let meaning = flow(words(&k.meaning, Tone::Muted), " ", w);
        for (i, line) in meaning.iter().enumerate() {
            if i == 0 {
                out.push_str(&format!(
                    "  {} {}  ",
                    style.paint(Tone::Normal, g),
                    style.paint(Tone::Bright, &pad(&k.label, label_w))
                ));
            } else {
                out.push_str(&" ".repeat(4 + label_w + 2));
            }
            out.push_str(&paint_line(style, line, 0));
            out.push('\n');
        }
    }

    out.push('\n');
    let on_layers = parts.iter().filter(|p| plated(p.node).is_some()).count();
    let need = parts.len() - on_layers;
    out.push_str(&footer(
        style,
        &[
            (
                "SHOWN",
                (parts.len() + formats.len()).to_string(),
                Tone::Bright,
            ),
            ("ON LAYERS", on_layers.to_string(), Tone::Bright),
            ("NEED A PLATE", need.to_string(), attention(need as u64)),
        ],
    ));
    let mut trimmed: Vec<&str> = out.lines().map(str::trim_end).collect();
    trimmed.push("");
    trimmed.join("\n")
}

/// A fact as JSON: text, whole number or list; anything else is null.
fn json_of(v: Option<&Value>) -> Value {
    match v {
        Some(v) if v.as_str().is_some() || v.as_u64().is_some() => v.clone(),
        Some(v) => match v.as_array() {
            Some(items) => Value::Array(items.iter().map(|i| json_of(Some(i))).collect()),
            None => Value::Null,
        },
        None => Value::Null,
    }
}

fn names_json(list: &[&Node], from: &Node) -> Vec<String> {
    list.iter().map(|n| shown_name(n, from)).collect()
}

/// The same fields as the cards, as a pretty JSON array with a closing newline.
/// Its shape is in `docs/json.md`: `{"v": 1, "parts": [...]}`.
pub fn render_parts_json(graph: &Graph, ids: &[NodeId]) -> String {
    let parts: Vec<Value> = collect(graph, ids)
        .iter()
        .map(|p| {
            let n = p.node;
            Value::Object(
                Object::new()
                    .with("name", &n.name)
                    .with("repo", &n.repo)
                    .with("kind", &n.kind)
                    .with("layer", plated(n))
                    .with("layer_from", attr_str(n, "layer.from"))
                    .with("depth", p.depth)
                    .with("description", &n.description)
                    .with("uses", names_json(&p.uses, n))
                    .with("used_by", names_json(&p.used_by, n))
                    .with("writes", format::handles(graph, &n.id, EdgeKind::Writes))
                    .with("reads", format::handles(graph, &n.id, EdgeKind::Reads))
                    .with("outside", json_of(n.attrs.get("cargo.third_party")))
                    .with("modules", json_of(n.attrs.get("cargo.modules")))
                    .with("version", json_of(n.attrs.get("cargo.version")))
                    .with("license", json_of(n.attrs.get("cargo.license")))
                    .with("items", agora_graph::library::items(n))
                    .with(
                        "spend",
                        spend(n).map(|(reads, edits, sessions)| {
                            Object::new()
                                .with("reads", reads)
                                .with("edits", edits)
                                .with("sessions", sessions)
                        }),
                    ),
            )
        })
        .collect();
    let formats: Vec<Value> = ids
        .iter()
        .filter(|id| id.is_format())
        .filter_map(|id| graph.node(id))
        .map(format::json)
        .collect();
    let doc = Object::new()
        .with("v", 1u8)
        .with("parts", parts)
        .with("formats", formats);
    let mut out = agora_json::to_string_pretty(&Value::Object(doc));
    out.push('\n');
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::tests::{golden, style};
    use agora_model::Fact;
    use std::path::PathBuf;

    const LONG: &str = "alpha-a-deliberately-long-crate-name-that-keeps-going-and-going-on";

    pub(crate) fn graph() -> Graph {
        let f = |s: &str, k: &str, v: Value| Fact::new(s, k, v, "t", "t");
        let list = |items: &[&str]| -> Value {
            items
                .iter()
                .map(|s| Value::from(*s))
                .collect::<Vec<_>>()
                .into()
        };
        let facts = vec![
            f("crate:alpha/core", "cargo.layer", 1u32.into()),
            f("crate:alpha/core", "cargo.kind", "component".into()),
            f("crate:alpha/core", "cargo.description", "The core".into()),
            f(
                "crate:alpha/core",
                "cargo.manifest_dir",
                "crates/core".into(),
            ),
            f("crate:alpha/core", "cargo.version", "0.2.0".into()),
            f(
                "crate:alpha/core",
                "cargo.license",
                "MIT OR Apache-2.0".into(),
            ),
            f("crate:alpha/core", "cargo.third_party", 2u32.into()),
            f(
                "crate:alpha/core",
                "cargo.modules",
                list(&["graph", "model", "view"]),
            ),
            f("crate:alpha/app", "cargo.layer", 6u32.into()),
            f("crate:alpha/app", "cargo.targets", list(&["bin"])),
            f("crate:alpha/app", "cargo.uses", "crate:alpha/core".into()),
            f(
                "crate:alpha/app",
                "cargo.uses",
                format!("crate:alpha/{LONG}").into(),
            ),
            f("crate:alpha/app", "cargo.manifest_dir", "app".into()),
            f("crate:alpha/app", "cargo.third_party", list(&["lexopt"])),
            f(
                &format!("crate:alpha/{LONG}"),
                "cargo.targets",
                list(&["lib"]),
            ),
            f(
                &format!("crate:alpha/{LONG}"),
                "cargo.manifest_dir",
                "long".into(),
            ),
            f(
                &format!("crate:alpha/{LONG}"),
                "cargo.uses",
                "crate:alpha/core".into(),
            ),
            f(
                &format!("crate:alpha/{LONG}"),
                "cargo.third_party",
                0u32.into(),
            ),
            f("crate:alpha/low", "cargo.layer", 0u32.into()),
            f("crate:alpha/low", "cargo.targets", list(&["lib"])),
            f("crate:alpha/low", "cargo.uses", "crate:alpha/core".into()),
            f("crate:beta/core", "cargo.targets", list(&["lib"])),
        ];
        let repos = [
            ("alpha".to_string(), PathBuf::from("/r/alpha")),
            ("beta".to_string(), PathBuf::from("/r/beta")),
        ];
        Graph::from_facts(&facts, &repos)
    }

    fn ids(g: &Graph, names: &[&str]) -> Vec<NodeId> {
        names
            .iter()
            .flat_map(|n| find_parts(g, n))
            .map(|n| n.id.clone())
            .collect()
    }

    pub(crate) fn show(g: &Graph, style: &Style) -> String {
        let all = ids(g, &["app", "alpha/core", LONG, "beta/core"]);
        render_parts(g, &all, &Vocab::builtin(), style)
    }

    #[test]
    fn part_golden() {
        golden("part.txt", &show(&graph(), &style()));
    }

    #[test]
    fn part_ascii_golden() {
        let st = Style {
            ascii: true,
            ..style()
        };
        let out = show(&graph(), &st);
        assert!(out.is_ascii());
        golden("part_ascii.txt", &out);
    }

    #[test]
    fn part_narrow_golden() {
        let st = Style {
            width: 60,
            ..style()
        };
        let out = show(&graph(), &st);
        golden("part_narrow.txt", &out);
        assert!(out.lines().all(|l| len(l) <= 60), "a line is too wide");
    }

    #[test]
    fn part_with_spend_golden() {
        let f = |s: &str, k: &str, v: Value| Fact::new(s, k, v, "t", "t");
        let lib = || -> Value { vec![Value::from("lib")].into() };
        let mut facts = vec![
            f("crate:alpha/core", "cargo.layer", 1u32.into()),
            f("crate:alpha/core", "cargo.targets", lib()),
            f("crate:alpha/quiet", "cargo.layer", 2u32.into()),
            f("crate:alpha/quiet", "cargo.targets", lib()),
        ];
        for (id, reads, edits, sessions) in [
            ("crate:alpha/core", 41u32, 12u32, 3u32),
            ("crate:alpha/quiet", 0, 0, 0),
        ] {
            facts.push(f(id, "spend.reads", reads.into()));
            facts.push(f(id, "spend.edits", edits.into()));
            facts.push(f(id, "spend.sessions", sessions.into()));
        }
        let g = Graph::from_facts(&facts, &[("alpha".to_string(), PathBuf::from("/r/alpha"))]);
        let out = render_parts(
            &g,
            &ids(&g, &["core", "quiet"]),
            &Vocab::builtin(),
            &style(),
        );
        assert!(
            out.contains("SPEND    41 reads, 12 edits in 3 sessions"),
            "{out}"
        );
        assert!(out.contains("no reads or edits"), "{out}");
        golden("part_spend.txt", &out);
        let plain = render_parts(
            &graph(),
            &ids(&graph(), &["core"]),
            &Vocab::builtin(),
            &style(),
        );
        assert!(!plain.contains("SPEND"), "only --spend shows it");
    }

    #[test]
    fn part_with_plates_golden() {
        let f = |s: &str, k: &str, v: Value| Fact::new(s, k, v, "t", "t");
        let facts = vec![
            f("crate:alpha/core", "cargo.layer", 1u32.into()),
            f(
                "crate:alpha/core",
                "cargo.targets",
                vec![Value::from("lib")].into(),
            ),
            f("crate:alpha/core", "plate.layer", 5u32.into()),
            f(
                "crate:alpha/engine",
                "cargo.targets",
                vec![Value::from("lib")].into(),
            ),
            f("crate:alpha/engine", "plate.layer", 3u32.into()),
            f("crate:alpha/engine", "plate.kind", "machine".into()),
            f(
                "crate:alpha/bare",
                "cargo.targets",
                vec![Value::from("lib")].into(),
            ),
        ];
        let g = Graph::from_facts(&facts, &[("alpha".to_string(), PathBuf::from("/r/alpha"))]);
        let out = render_parts(
            &g,
            &ids(&g, &["core", "engine", "bare"]),
            &Vocab::builtin(),
            &style(),
        );
        assert!(out.contains("Engines  from config"));
        assert!(out.contains("plate ok: layer 3, kind machine (config)"));
        assert!(out.contains("plate conflict: crate says L1, config says L5; the crate wins"));
        assert!(out.contains("\"plates\": {\"alpha\": {\"bare\": N}}"));
        golden("part_plates.txt", &out);
        let json = render_parts_json(&g, &ids(&g, &["core", "engine"]));
        assert!(json.contains("\"layer_from\": \"crate\""));
        assert!(json.contains("\"layer_from\": \"config\""));
    }

    #[test]
    fn names_match_by_name_or_repo_slash_name() {
        let g = graph();
        assert_eq!(find_parts(&g, "core").len(), 2);
        assert_eq!(find_parts(&g, "beta/core").len(), 1);
        assert!(find_parts(&g, "nothing").is_empty());
        assert_eq!(near_names(&g, "cor"), ["core"]);
        assert_eq!(near_names(&g, "app"), ["app"]);
    }

    #[test]
    fn json_keeps_field_order() {
        let g = graph();
        let out = render_parts_json(&g, &ids(&g, &["beta/core"]));
        let head = "{\n  \"v\": 1,\n  \"parts\": [\n    {\n      \"name\": \"core\",\n      \"repo\": \"beta\",";
        assert!(out.starts_with(head), "{out}");
        assert!(out.contains("\"layer\": null"));
        assert!(out.contains("\"uses\": []"));
        assert!(out.contains("\"spend\": null"));
        assert!(out.ends_with("}\n  ],\n  \"formats\": []\n}\n"), "{out}");
    }
}
