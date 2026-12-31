//! The page renderer: the stack and a card for every crate as one HTML file.
//!
//! The page has inline CSS and inline SVG and makes no network request. Its one script sets
//! the colour mode (`theme.js`); links and the CSS `:target` rule do the clicking.

#![cfg_attr(not(test), warn(clippy::unwrap_used))]
#![forbid(unsafe_code)]

mod base64;
mod cards;
mod cube;
mod cube_viewer;
mod one;
mod overview;
mod risers;
mod slides;
mod stack;
mod stills;
mod tabs;
mod text;

use agora_graph::Graph;
use agora_graph::catalogue::Catalogue;
use agora_layout::StackLayout;
use agora_model::{Node, NodeId, Vocab};
use std::collections::BTreeSet;
use std::fmt;
use std::path::PathBuf;
use text::{esc, plural};

pub use base64::encode as base64_encode;
pub use overview::{Checked, Mark, RepoState};
pub use stills::{StillError, Stills};
pub use text::slugs;

/// Why a font could not be used.
#[derive(Debug, PartialEq, Eq)]
pub enum DrawError {
    /// The font file has an extension this page cannot embed.
    UnsupportedFont(String),
}

impl fmt::Display for DrawError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DrawError::UnsupportedFont(ext) => {
                write!(
                    f,
                    "font type .{ext} is not supported (use woff2, woff, ttf or otf)"
                )
            }
        }
    }
}

impl std::error::Error for DrawError {}

/// A font file to embed for headings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFace {
    bytes: Vec<u8>,
    mime: &'static str,
    format: &'static str,
}

impl FontFace {
    /// A font from its file extension and bytes.
    pub fn new(extension: &str, bytes: Vec<u8>) -> Result<FontFace, DrawError> {
        let (mime, format) = match extension.to_ascii_lowercase().as_str() {
            "woff2" => ("font/woff2", "woff2"),
            "woff" => ("font/woff", "woff"),
            "ttf" => ("font/ttf", "truetype"),
            "otf" => ("font/otf", "opentype"),
            other => return Err(DrawError::UnsupportedFont(other.to_string())),
        };
        Ok(FontFace {
            bytes,
            mime,
            format,
        })
    }
}

const BODY_FONT: &str = "ui-monospace, monospace";

fn colours(css: &mut String, mode: &str, selector: &str) {
    css.push_str(&format!("{selector}{{color-scheme:{mode};"));
    for (role, value) in agora_model::theme(mode).iter() {
        let colour = value.as_str().expect("embedded CSS colour");
        css.push_str(&format!("--{role}:{colour};"));
    }
    css.push_str("}\n");
}

/// The script every page holds: it sets the colour mode a frame or the address asks for.
pub(crate) const THEME_SCRIPT: &str = include_str!("theme.js");

/// Where the light colours apply: the device asks for light or the page is printed, unless the
/// page was set dark; or the page was set bright.
pub(crate) const LIGHT_UNLESS_DARK: &str = ":root:not([data-theme=dark])";
pub(crate) const BRIGHT: &str = ":root[data-theme=bright]";

/// The wordmark, drawn from the Confu typeface by `scripts/wordmark.py`.
const WORDMARK: &str = include_str!("wordmark.svg");

/// The wordmark's letter colours from `theme.json`: each letter solid, its line in neon.
fn wordmark_colours(css: &mut String) {
    let theme = agora_model::theme("wordmark");
    for (layer, prop) in [("solid", "fill"), ("neon", "stroke")] {
        let colours = theme
            .get(layer)
            .and_then(|v| v.as_array())
            .expect("wordmark colours");
        let class = if layer == "solid" { 's' } else { 'n' };
        for (i, c) in colours.iter().enumerate() {
            let c = c.as_str().expect("embedded CSS colour");
            css.push_str(&format!(".wordmark .{class}{i}{{{prop}:{c}}}\n"));
        }
    }
}

const CSS: &str = "\
*{box-sizing:border-box}
body{margin:0;padding:24px;background:var(--bg);color:var(--text);font:14px/1.5 ui-monospace, monospace}
a{color:var(--accent)}
h1,h2,h3{font-family:var(--head);font-weight:normal;color:var(--accent);margin:0}
h1{font-size:44px;letter-spacing:.08em;line-height:0}
.wordmark{display:block;width:min(100%,520px);height:auto;margin:4px 0 14px}
.wordmark .n{fill:none;stroke-width:72;stroke-miterlimit:12;filter:url(#wm-glow);animation:wm-flicker 22s steps(1,end) infinite}
.wordmark .n0{animation-duration:14.6s;animation-delay:-4.2s}
.wordmark .n1{animation-duration:23.8s;animation-delay:-12.8s}
.wordmark .n2{animation-duration:19.4s;animation-delay:-1.6s}
.wordmark .n3{animation-duration:26.2s;animation-delay:-18.4s}
.wordmark .n4{animation-duration:34.6s;animation-delay:-9s}
@keyframes wm-flicker{0%{opacity:1}31%{opacity:.6}31.5%{opacity:1}32%{opacity:.75}32.6%{opacity:1}\
72%{opacity:.08}73.8%{opacity:1}74.2%{opacity:.3}74.7%{opacity:1}}
@media (prefers-reduced-motion:reduce){.wordmark .n{animation:none}}
@media print{.wordmark .n{filter:none;animation:none}}
h2{font-size:20px;margin:32px 0 8px}
h3{font-size:18px}
.counts{margin:4px 0 0;color:var(--dim)}
.counts b,.badge,b{color:var(--accent);font-weight:normal}
.muted{color:var(--dim)}
.dim{color:var(--faint)}
.amber{color:var(--warn)}
.alert{color:var(--fail)}
.small{font-size:10px}
.note{color:var(--warn);margin:8px 0 0}
body>.note{max-width:1280px;margin:0 auto 10px}
.legend{color:var(--dim);margin:8px 0 0}
.scroll{overflow-x:auto;border:1px solid var(--line);padding:8px}
svg#stack{display:block;margin:auto}
svg text{font:12px ui-monospace, monospace;fill:var(--text)}
svg .bright{fill:var(--accent)}
svg .muted{fill:var(--dim)}
svg .amber{fill:var(--warn)}
svg .small{font-size:10px}
svg .rule{stroke:var(--line);stroke-width:1}
svg .box{fill:var(--panel);stroke:var(--text)}
svg .box.plate{stroke:var(--warn)}
svg a:hover .box{fill:var(--raised);stroke:var(--accent)}
svg .bad{stroke:var(--fail);stroke-width:1.5}
svg .head{fill:var(--fail)}
.card{border:1px solid var(--line);padding:12px 16px;margin:12px 0}
.card:target{border-color:var(--accent);background:var(--panel);box-shadow:0 0 0 1px var(--accent)}
.back{margin:0 0 8px;font-size:12px}
dl{display:grid;grid-template-columns:max-content 1fr;gap:2px 16px;margin:0}
dt{color:var(--dim)}
dd{margin:0;overflow-wrap:anywhere}
ul{margin:0;padding:0;list-style:none}
li.ok{color:var(--ok)}
li.alert{color:var(--fail)}
li.amber{color:var(--warn)}
.hint{color:var(--dim);margin:8px 0 0}
code{color:var(--text)}
header,main{max-width:1280px;margin:auto}
header{border-top:3px solid var(--accent);padding-top:18px}
.scope{display:inline-block;font-size:12px;letter-spacing:.1em;border:1px solid currentColor;padding:3px 9px;margin:6px 0}
.local{color:var(--warn)}
.shared{color:var(--ok)}
.scroll,.card{border-radius:8px;background:var(--panel)}
.card:target{background:var(--raised)}
a:focus-visible{outline:2px solid var(--accent);outline-offset:3px}
svg a:focus .box{stroke:var(--accent);stroke-width:3}
svg .box{stroke:var(--series)}
svg .repo{fill:var(--text);font-weight:bold;text-decoration:underline;text-decoration-color:var(--series);text-underline-offset:5px}
@media print{body{padding:0}.card,header{break-inside:avoid}.scroll{overflow:visible}.scroll svg{max-width:100%;height:auto}.back{display:none}}
";

/// The stack page's own look, from the owner's sketch: sans-serif text (code and drawings stay
/// monospace), headings in the text colour with a small glowing square, a pink glow on the
/// opened card and a glow on the box under the pointer. Boxes keep their repository colours.
/// A format's riser is dim until the pointer lights the whole of it.
const STACK_CSS: &str = "\
body{font-family:ui-sans-serif,system-ui,sans-serif}
code{font-family:ui-monospace,monospace}
h1,h2,h3{color:var(--text)}
h2{display:flex;align-items:center;gap:10px}
h2::before{content:\"\";width:10px;height:10px;background:var(--accent);box-shadow:0 0 8px var(--accent)}
.card:target{border-color:var(--person);background:var(--raised);box-shadow:0 0 0 1px var(--person),0 0 22px color-mix(in srgb,var(--person) 30%,transparent)}
svg a:hover .box{filter:drop-shadow(0 0 6px var(--accent))}
svg .riser{stroke:var(--dim);fill:none}
svg .riser .hit{stroke:transparent;stroke-width:9}
svg .riser .writes{fill:var(--dim);stroke:none}
svg .riser .reads{fill:var(--panel)}
svg .riser text{fill:var(--dim);stroke:none}
svg .riser:hover{stroke:var(--accent)}
svg .riser:hover .writes,svg .riser:hover text{fill:var(--accent)}
";

fn counts_line(graph: &Graph, nodes: &[&Node]) -> String {
    let repos = graph.repos().len();
    let on_layers = nodes
        .iter()
        .filter(|n| n.layer.is_some_and(|l| l <= 7))
        .count();
    let need = nodes.len() - on_layers;
    let violations = graph.layer_violations().len();
    let need_text = if need == 1 {
        "needs a plate"
    } else {
        "need a plate"
    };
    let parts = [
        plural(repos, "repo", "repos"),
        plural(nodes.len(), "crate", "crates"),
        format!("{on_layers} on layers"),
        format!("{need} {need_text}"),
        plural(violations, "layer violation", "layer violations"),
    ];
    parts
        .iter()
        .map(|p| {
            let (n, rest) = p.split_once(' ').unwrap_or((p, ""));
            format!("<b>{}</b> {}", esc(n), esc(rest))
        })
        .collect::<Vec<_>>()
        .join(" &middot; ")
}

fn plate_note(graph: &Graph) -> String {
    let stray = graph.stray_plates();
    let conflicts = graph.plate_conflicts();
    let mut parts = Vec::new();
    if !stray.is_empty() {
        let ids: Vec<&str> = stray.iter().map(|id| id.0.as_str()).collect();
        parts.push(format!(
            "{}: {} {} no crate",
            plural(stray.len(), "stray plate", "stray plates"),
            ids.join(", "),
            if stray.len() == 1 { "names" } else { "name" }
        ));
    }
    if !conflicts.is_empty() {
        let items: Vec<String> = conflicts
            .iter()
            .map(|(id, own, plate)| {
                let name = graph.node(id).map_or(id.0.as_str(), |n| n.name.as_str());
                format!("{name} crate L{own}, config L{plate}")
            })
            .collect();
        parts.push(format!(
            "{}: {}",
            plural(conflicts.len(), "plate conflict", "plate conflicts"),
            items.join("; ")
        ));
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!("<p class=\"note\">PLATES  {}</p>\n", esc(&parts.join(". ")))
    }
}

/// The whole page for a graph. The same input gives the same page.
pub fn render_html(
    graph: &Graph,
    layout: &StackLayout,
    vocab: &Vocab,
    font: Option<&FontFace>,
) -> String {
    page(graph, layout, vocab, font, false)
}

/// The page for the catalogue alone. It is built from the catalogue's fields only, so it holds
/// no path, branch or change count. The same catalogue gives the same page, with no date.
pub fn render_public(cat: &Catalogue, vocab: &Vocab) -> String {
    let graph = public_graph(cat);
    page(&graph, &StackLayout::build(&graph), vocab, None, true)
}

/// A graph made from the catalogue and nothing else. Every repository root is empty.
pub fn public_graph(cat: &Catalogue) -> Graph {
    let roots: Vec<(String, PathBuf)> = cat
        .repos
        .iter()
        .map(|r| (r.name.clone(), PathBuf::new()))
        .collect();
    // Project before layout. Hidden details must not survive in titles, links or print.
    let mut facts = agora_graph::catalogue::facts(cat);
    // The catalogue holds only public formats, so their facts may stay.
    facts.retain(|f| {
        matches!(f.key.as_str(), "cargo.kind" | "cargo.layer" | "cargo.uses")
            || f.key.starts_with("format.")
    });
    Graph::from_facts(&facts, &roots)
}

fn public_line(nodes: &[&Node], graph: &Graph) -> String {
    format!(
        "<b>public crates:</b> {} in {}",
        nodes.len(),
        plural(graph.repos().len(), "repository", "repositories")
    )
}

/// The wordmark with its licence notice first: the notice is the file's first line.
/// The wordmark's licence notice, then the drawing.
fn wordmark() -> (&'static str, &'static str) {
    let (notice, svg) = WORDMARK
        .split_once('\n')
        .expect("notice line, then the drawing");
    (notice, svg.trim_end())
}

/// The page up to the open body: the theme in both modes, then `extra` styles.
fn head(font: Option<&FontFace>, extra: &str) -> String {
    let mut css = String::new();
    let head_stack = match font {
        Some(f) => {
            css.push_str(&format!(
                "@font-face{{font-family:\"Agora Heading\";src:url(data:{};base64,{}) format(\"{}\")}}\n",
                f.mime,
                base64::encode(&f.bytes),
                f.format
            ));
            format!("\"Agora Heading\", {BODY_FONT}")
        }
        None => BODY_FONT.to_string(),
    };
    css.push_str(&format!(
        ":root{{--head:{head_stack};--repo4:var(--faint)}}\n"
    ));
    colours(&mut css, "dark", ":root");
    css.push_str("@media (prefers-color-scheme:light),print{\n");
    colours(&mut css, "light", LIGHT_UNLESS_DARK);
    css.push_str("}\n");
    colours(&mut css, "light", BRIGHT);
    css.push_str(CSS);
    wordmark_colours(&mut css);

    let mut out = String::new();
    out.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    out.push_str("<title>Agora</title>\n<style>\n");
    out.push_str(&css);
    out.push_str(extra);
    out.push_str("</style>\n<script>\n");
    out.push_str(THEME_SCRIPT);
    out.push_str("</script>\n</head>\n<body>\n");
    out
}

/// The architecture as slides: a title, the shape, a sheet per repository, then the longest
/// chain of uses, the cube and the stills. The same input gives the same deck.
pub fn render_slides(
    graph: &Graph,
    vocab: &Vocab,
    font: Option<&FontFace>,
    stills: Option<&Stills>,
) -> String {
    slides_page(graph, vocab, font, false, stills)
}

/// The slides for the catalogue alone, from the catalogue's fields and the stills only.
pub fn render_public_slides(cat: &Catalogue, vocab: &Vocab, stills: Option<&Stills>) -> String {
    slides_page(&public_graph(cat), vocab, None, true, stills)
}

/// The overview: how big the repositories in `states` are and how they stand, read at `at`
/// (seconds since 1970).
pub fn render_overview(
    graph: &Graph,
    vocab: &Vocab,
    font: Option<&FontFace>,
    states: &[RepoState],
    at: u64,
) -> String {
    overview_page(graph, vocab, font, states, at, false)
}

/// The overview of the public repositories: the graph comes from the catalogue alone, and what
/// waits on this computer is left out whatever the caller brings.
pub fn render_public_overview(
    cat: &Catalogue,
    vocab: &Vocab,
    states: &[RepoState],
    at: u64,
) -> String {
    let mut states = states.to_vec();
    for s in &mut states {
        s.waits = None;
    }
    overview_page(&public_graph(cat), vocab, None, &states, at, true)
}

fn overview_page(
    graph: &Graph,
    vocab: &Vocab,
    font: Option<&FontFace>,
    states: &[RepoState],
    at: u64,
    public: bool,
) -> String {
    let mut out = head(font, overview::CSS);
    let (notice, svg) = wordmark();
    let scope = if public {
        "<p class=\"scope shared\">PUBLIC · OVERVIEW</p>"
    } else {
        "<p class=\"scope local\">LOCAL · PRIVATE PREVIEW</p>"
    };
    out.push_str(&format!(
        "<header>\n{notice}\n<h1>{svg}</h1>\n{scope}\n</header>\n<main>\n"
    ));
    out.push_str(&overview::body(graph, vocab, states, at));
    out.push_str("</main>\n</body>\n</html>\n");
    out
}

fn slides_page(
    graph: &Graph,
    vocab: &Vocab,
    font: Option<&FontFace>,
    public: bool,
    stills: Option<&Stills>,
) -> String {
    let (hover, deck) = slides::deck(graph, vocab, wordmark(), public, stills);
    let mut out = head(font, &format!("{}{hover}", slides::CSS));
    out.push_str("<main class=\"deck\">\n");
    out.push_str(&deck);
    out.push_str("</main>\n</body>\n</html>\n");
    out
}

/// What a view asks of the cube page. The default asks nothing: the plain page.
#[derive(Clone, Debug, Default)]
pub struct CubeView {
    /// The crates picked; the others stay in place, faint. `None` picks every crate.
    pub pick: Option<BTreeSet<NodeId>>,
    /// The lowest and highest floor the page opens on.
    pub floors: Option<(u8, u8)>,
    /// How the page shows the cube, as `key=value`: colour, group, size, names, view.
    pub page: Vec<(String, String)>,
    /// The view as the reader wrote it, for the note under the cube.
    pub words: String,
}

/// The tab page that opens each view drawn beside it, the pages `agora draw` writes and the
/// moving drawings `june.html` and `mcp.html`, in a frame under one bar: the wordmark, a tab per view and the colour mode.
pub fn render_tabs() -> String {
    tabs::page()
}

/// The cube: every crate on a layer as a block on its floor, one strip per repository, in one
/// still view, then what each crate is for. The same input gives the same page.
pub fn render_cube(
    graph: &Graph,
    vocab: &Vocab,
    font: Option<&FontFace>,
    view: &CubeView,
) -> String {
    cube_page(graph, vocab, font, false, view)
}

/// The cube for the catalogue alone, from the catalogue's fields only.
pub fn render_public_cube(cat: &Catalogue, vocab: &Vocab, view: &CubeView) -> String {
    cube_page(&public_graph(cat), vocab, None, true, view)
}

fn cube_page(
    graph: &Graph,
    vocab: &Vocab,
    font: Option<&FontFace>,
    public: bool,
    view: &CubeView,
) -> String {
    let nodes: Vec<&Node> = graph.nodes().iter().filter(|n| n.id.is_crate()).collect();
    let (css, section) = cube::page(graph, vocab, public, view);
    let mut out = head(font, &css);
    out.push_str(&header(graph, &nodes, public));
    out.push_str("<main>\n");
    out.push_str(&section);
    out.push_str("</main>\n</body>\n</html>\n");
    out
}

/// The page's header: the wordmark, the audience and the counts.
fn header(graph: &Graph, nodes: &[&Node], public: bool) -> String {
    let mut out = String::from("<header>\n");
    let (notice, svg) = wordmark();
    out.push_str(&format!("{notice}\n<h1>{svg}</h1>\n"));
    out.push_str(if public {
        "<p class=\"scope shared\">PUBLIC · ARCHITECTURE</p>\n"
    } else {
        "<p class=\"scope local\">LOCAL · PRIVATE PREVIEW</p>\n"
    });
    if public {
        out.push_str(&format!(
            "<p class=\"counts\">{}</p>\n",
            public_line(nodes, graph)
        ));
    } else {
        out.push_str(&format!(
            "<p class=\"counts\">{}</p>\n",
            counts_line(graph, nodes)
        ));
        out.push_str(&plate_note(graph));
    }
    out.push_str("</header>\n");
    out
}

fn page(
    graph: &Graph,
    layout: &StackLayout,
    vocab: &Vocab,
    font: Option<&FontFace>,
    public: bool,
) -> String {
    let nodes: Vec<&Node> = graph.nodes().iter().filter(|n| n.id.is_crate()).collect();
    let slugs = text::slugs(&nodes);

    let narrow = one::css(layout.columns.len());
    let mut out = head(font, &format!("{STACK_CSS}{narrow}"));
    out.push_str(&header(graph, &nodes, public));
    out.push_str("<main>\n<section id=\"map\">\n<h2>STACK MAP</h2>\n");
    out.push_str("<div class=\"scroll\">\n");
    let stack = stack::svg(graph, layout, vocab, &slugs);
    let risers = if stack.contains("<g class=\"riser\">") {
        " A line down a gutter is a format: a dot marks a crate that writes it, a ring one \
that reads it."
    } else {
        ""
    };
    out.push_str(&stack);
    out.push_str("</div>\n");
    out.push_str(&one::html(graph, layout, vocab, &slugs));
    out.push_str(&format!(
        "<p class=\"legend\">Parts placed by layer.<span class=\"wide\"> One column per repository. \
An arrow marks a dependency on a higher layer.{risers}</span> Click a crate for its card.</p>\n</section>\n",
    ));
    out.push_str("<section id=\"cards\">\n<h2>PART CARDS</h2>\n");
    out.push_str(&cards::cards(graph, vocab, &nodes, &slugs, public));
    out.push_str("</section>\n</main>\n</body>\n</html>\n");
    out
}

#[cfg(test)]
mod cube_tests;
#[cfg(test)]
mod tests;
