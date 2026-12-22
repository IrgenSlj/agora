//! The cube's viewer: its controls, their styles and the one small script that runs them
//! (`cube.js`). Rust placed and named everything; the script only shows, hides and zooms it. The
//! still page needs none of this: the controls stay hidden until the script shows them.

use agora_layout::{FLOORS, NAME_PX, STRIP_PX, View};
use std::fmt::Write;

/// The script, inline: no request leaves the page.
pub(crate) const SCRIPT: &str = include_str!("cube.js");

/// The section's starting classes, one per control: colour, size, grouping, view and names.
pub(crate) const START: &str = "m-repo z-items g-repo v-iso lb-lid";

/// The page keys: the section's class prefix, the spec's word and its default, in [`START`]'s
/// order.
const KEYS: [(&str, &str, &str); 5] = [
    ("m", "colour", "repo"),
    ("z", "size", "items"),
    ("g", "group", "repo"),
    ("v", "view", "iso"),
    ("lb", "names", "lid"),
];

/// The section's classes for a view's page words; a word not given keeps its default.
pub(crate) fn classes(page: &[(String, String)]) -> String {
    let class = |&(k, word, dflt): &(&str, &str, &str)| {
        let v = page
            .iter()
            .find(|(w, _)| w == word)
            .map_or(dflt, |(_, v)| v.as_str());
        format!("{k}-{v}")
    };
    KEYS.iter().map(class).collect::<Vec<_>>().join(" ")
}

/// A view as the script reads an address: the floors, then the page words in the order the
/// script writes them back. Empty for the plain page.
pub(crate) fn spec(floors: Option<(u8, u8)>, page: &[(String, String)]) -> String {
    let mut q: Vec<String> = Vec::new();
    match floors {
        Some((a, b)) if a == b => q.push(format!("floors={a}")),
        Some((a, b)) => q.push(format!("floors={a}-{b}")),
        None => {}
    }
    for word in ["colour", "group", "size", "names", "view"] {
        if let Some((_, v)) = page.iter().find(|(w, _)| w == word) {
            q.push(format!("{word}={v}"));
        }
    }
    q.join("&")
}

/// The controls above the cube. Each mode button carries the section class it sets (`k-v`); the
/// public page offers only what it holds: no size and no counts-based colours.
pub(crate) fn bar(public: bool) -> String {
    let titles: Vec<(&str, String)> = View::ALL.iter().map(|v| (v.id(), title(v.id()))).collect();
    let views: Vec<(&str, &str)> = titles.iter().map(|(k, t)| (*k, t.as_str())).collect();
    let mut colours = vec![("repo", "Repository"), ("reach", "Reach"), ("role", "Role")];
    if !public {
        colours.extend([("balance", "Balance"), ("mix", "Item mix")]);
    }
    let mut out = String::from("<div class=\"bar\" hidden>\n");
    group(&mut out, "View", "v", &views);
    group(&mut out, "Colour", "m", &colours);
    if !public {
        group(
            &mut out,
            "Size",
            "z",
            &[("items", "Items"), ("lines", "Lines")],
        );
    }
    group(
        &mut out,
        "Strips",
        "g",
        &[("repo", "Repositories"), ("role", "Roles")],
    );
    group(
        &mut out,
        "Names",
        "lb",
        &[
            ("lid", "On blocks"),
            ("callouts", "Callouts"),
            ("off", "Off"),
        ],
    );
    out.push_str(
        "<label><input type=\"checkbox\" id=\"ghost\"> Show the cut faint</label>\n\
<button type=\"button\" id=\"fit\">Fit</button><button type=\"button\" id=\"reset\">Reset</button>\n</div>\n",
    );
    out
}

fn title(id: &str) -> String {
    let mut c = id.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

fn group(out: &mut String, name: &str, k: &str, values: &[(&str, &str)]) {
    let _ = write!(
        out,
        "<span class=\"grp\" role=\"group\" aria-label=\"{name}\"><b>{name}</b>"
    );
    for &(v, label) in values {
        let on = START.split(' ').any(|c| c == format!("{k}-{v}"));
        let _ = write!(
            out,
            "<button type=\"button\" data-k=\"{k}\" data-v=\"{v}\" aria-pressed=\"{on}\">{label}</button>"
        );
    }
    out.push_str("</span>\n");
}

/// The cuts' sliders, around the picture: strips across the top, floors up the left side.
/// `strips` is the strip count of the starting picture; the script resets it for others.
pub(crate) fn frame_open(strips: usize) -> String {
    let (top, last) = (FLOORS - 1, strips.saturating_sub(1));
    format!(
        "<div class=\"frame\">\n\
<div class=\"xs\" hidden><span id=\"xl\">Repositories</span>\
<input type=\"range\" id=\"xlo\" min=\"0\" max=\"{last}\" value=\"0\" aria-label=\"First strip\">\
<input type=\"range\" id=\"xhi\" min=\"0\" max=\"{last}\" value=\"{last}\" aria-label=\"Last strip\">\
<output id=\"xt\"></output></div>\n\
<div class=\"zs\" hidden><output id=\"zt\"></output>\
<input type=\"range\" id=\"zhi\" min=\"0\" max=\"{top}\" value=\"{top}\" aria-label=\"Highest floor\">\
<input type=\"range\" id=\"zlo\" min=\"0\" max=\"{top}\" value=\"0\" aria-label=\"Lowest floor\"></div>\n\
<div class=\"scroll\" id=\"view\" tabindex=\"0\"><div id=\"stage\">\n"
    )
}

/// Closes the picture, then the bar that takes and lets go of the cube on a touch screen, the
/// card a block shows on hover or tap, and the script.
pub(crate) fn frame_close() -> String {
    format!(
        "</div></div>\n\
<div class=\"hold\" hidden><button type=\"button\" id=\"hold\">Tap to move</button>\
<span role=\"group\" aria-label=\"Zoom\"><button type=\"button\" id=\"in\" aria-label=\"Zoom in\">+</button>\
<button type=\"button\" id=\"out\" aria-label=\"Zoom out\">−</button></span></div>\n</div>\n<div id=\"tip\" hidden></div>\n<script>\n{SCRIPT}</script>\n"
    )
}

/// The viewer's styles. Live, text keeps one screen size whatever the zoom: the script sets
/// `--e`, the screen pixels per page unit, on the picture shown.
pub(crate) fn css() -> String {
    let at = |screen: f64| format!("calc({screen}px / var(--e))");
    format!(
        "\
[hidden]{{display:none!important}}
#cube .bar{{display:flex;flex-wrap:wrap;gap:6px 14px;align-items:center;margin:0 0 8px}}
#cube .grp{{display:inline-flex;flex-wrap:wrap;gap:2px;align-items:center}}
#cube .grp b{{font-weight:normal;color:var(--dim);margin-right:4px}}
#cube .bar button{{font:inherit;color:var(--text);background:var(--panel);border:1px solid var(--line);border-radius:4px;padding:2px 8px;cursor:pointer}}
#cube .bar button[aria-pressed=true]{{border-color:var(--accent);color:var(--accent)}}
#cube.live .frame{{display:grid;grid-template-columns:auto minmax(0,1fr);grid-template-rows:auto 1fr;gap:4px 8px}}
#cube .xs{{grid-column:2;display:flex;flex-wrap:wrap;gap:4px 8px;align-items:center}}
#cube .xs input{{flex:0 1 130px;min-width:0}}
#cube .zs{{grid-row:2;display:flex;flex-direction:column;align-items:center;gap:6px}}
#cube .zs input{{writing-mode:vertical-lr;direction:rtl;height:28vh}}
#cube :is(#xt,#zt){{color:var(--dim)}}
#cube.live #view{{grid-column:2;height:min(78vh,120vw);overflow:hidden;cursor:grab}}
#cube.held #view{{touch-action:none;-webkit-user-select:none;user-select:none;outline:2px solid var(--accent)}}
#cube .hold{{display:none;grid-column:2;justify-content:space-between}}
#cube.held .hold{{display:flex}}
@media(pointer:coarse){{#cube .hold{{display:flex}}}}
#cube .hold button{{font:inherit;color:var(--text);background:var(--panel);border:1px solid var(--line);border-radius:4px;min-width:44px;min-height:44px;margin-left:4px}}
#cube .hold #hold{{border-color:var(--accent);border-radius:22px;padding:0 18px;margin:0}}
#cube:not(.held) .hold span{{display:none}}
#cube.live #stage{{box-sizing:border-box;width:100%;height:100%;padding:0 20px;transform-origin:0 0}}
#cube.live svg.cube{{height:100%;max-height:none;overflow:visible}}
#cube.live svg.cube .cut{{display:none}}
#cube.live.ghost svg.cube .c.cut{{display:inline;opacity:.07;pointer-events:none}}
#cube svg.cube .gh{{opacity:.15;pointer-events:none}}
#cube svg.cube path.gh{{display:none}}
#cube.live svg.cube.clipped .edge{{display:none}}
#cube.live svg.cube :is(.ln,.calls text){{font-size:{name}}}
#cube.live svg.cube .ln{{stroke-width:{halo}}}
#cube.live svg.cube .layer{{font-size:{layer}}}
#cube.live svg.cube .dist{{font-size:{dist};stroke-width:{distw}}}
svg.cube .secl{{stroke:var(--accent);stroke-width:1.2;stroke-dasharray:6 4;vector-effect:non-scaling-stroke}}
svg.cube .secl.hid{{stroke-opacity:.35}}
svg.cube.hov :is(.u,.up){{stroke-opacity:.1}}
svg.cube.hov :is(.u,.up).hi{{stroke-opacity:1;stroke-width:2}}
svg.cube .hc .f{{stroke:var(--text);stroke-opacity:1;stroke-width:1.5}}
#tip{{position:fixed;z-index:9;max-width:340px;padding:6px 9px;background:var(--raised);border:1px solid var(--line);border-radius:4px;white-space:pre-line;pointer-events:none;font-size:13px}}
#tip.pin{{border-color:var(--accent)}}
",
        name = at(NAME_PX),
        halo = at(2.4),
        layer = at(13.0),
        dist = at(STRIP_PX),
        distw = at(4.0),
    )
}
