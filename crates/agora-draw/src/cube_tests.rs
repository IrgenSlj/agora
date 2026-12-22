//! The cube page's tests.

use super::tests::{assert_self_contained, fixture, golden, public_catalogue};
use super::*;
use agora_model::{Fact, Value, json};
use std::path::PathBuf;

/// Two repositories with items in files: a name in both, a long Unicode name, a use up the
/// layers, a use across repositories and a crate off the floors.
pub(super) fn cube_graph() -> Graph {
    let f = |s: &str, k: &str, v: Value| Fact::new(s, k, v, "t", "t");
    let items = |list: &[(&str, &str, i32)]| {
        let all = list.iter().map(|&(kind, path, line)| {
            let mut o = agora_model::agora_json::Object::new();
            o.insert("kind", kind);
            o.insert("name", "x");
            o.insert("path", path);
            o.insert("line", line);
            Value::Object(o)
        });
        Value::Array(all.collect())
    };
    let long = "crate:beta/ünïcode-名前-a-rather-long-crate-name";
    let facts = vec![
        f("crate:alpha/core", "cargo.layer", json!(1)),
        f("crate:alpha/core", "cargo.kind", json!("component")),
        f(
            "crate:alpha/core",
            "cargo.description",
            json!("Shared types"),
        ),
        f(
            "crate:alpha/core",
            "rust.items",
            items(&[
                ("struct", "src/lib.rs", 10),
                ("struct", "src/lib.rs", 20),
                ("trait", "src/lib.rs", 60),
                ("fn", "src/graph.rs", 40),
                ("fn", "src/model.rs", 30),
            ]),
        ),
        f("crate:alpha/core", "rust.lines", json!(200)),
        f("crate:alpha/app", "cargo.layer", json!(6)),
        f("crate:alpha/app", "cargo.targets", json!(["bin"])),
        f("crate:alpha/app", "cargo.uses", json!("crate:alpha/core")),
        f(
            "crate:alpha/app",
            "rust.items",
            items(&[("fn", "src/main.rs", 5)]),
        ),
        f("crate:alpha/app", "rust.lines", json!(40)),
        f("crate:alpha/util", "cargo.layer", json!(2)),
        f("crate:alpha/util", "cargo.uses", json!("crate:alpha/core")),
        f(
            "crate:alpha/util",
            "rust.items",
            items(&[("fn", "src/lib.rs", 8)]),
        ),
        f("crate:beta/util", "cargo.layer", json!(2)),
        f("crate:beta/util", "cargo.uses", json!("crate:alpha/core")),
        f(
            "crate:beta/util",
            "rust.items",
            items(&[("const", "src/lib.rs", 3)]),
        ),
        f("crate:beta/engine", "cargo.layer", json!(3)),
        f("crate:beta/engine", "cargo.uses", json!("crate:alpha/app")),
        f(long, "cargo.layer", json!(0)),
        f("crate:beta/loose", "cargo.targets", json!(["lib"])),
    ];
    let repos = [
        ("alpha".to_string(), PathBuf::from("/r/alpha")),
        ("beta".to_string(), PathBuf::from("/r/beta")),
    ];
    Graph::from_facts(&facts, &repos)
}

pub(super) fn cube(graph: &Graph) -> String {
    render_cube(graph, &Vocab::builtin(), None, &CubeView::default())
}

pub(super) fn public_cube() -> String {
    render_public_cube(&public_catalogue(), &Vocab::builtin(), &CubeView::default())
}

/// A cube page with its script shown by name: `cube.js` is its own source, so a change to it
/// does not churn the goldens.
fn script_by_name(html: &str) -> String {
    let (script, _) = split_script(html);
    assert_eq!(script, format!("\n{}", crate::cube_viewer::SCRIPT));
    html.replace(script, "(cube.js)")
}

#[test]
fn the_view_words_set_the_classes_and_the_address_the_script_reads() {
    assert_eq!(cube_viewer::classes(&[]), cube_viewer::START);
    let page = [("view", "top"), ("colour", "reach")].map(|(k, v)| (k.to_string(), v.to_string()));
    let classes = cube_viewer::classes(&page);
    assert_eq!(classes, "m-reach z-items g-repo v-top lb-lid");
    let spec = cube_viewer::spec(Some((2, 2)), &page);
    assert_eq!(spec, "floors=2&colour=reach&view=top");
    assert_eq!(cube_viewer::spec(None, &[]), "");
}

#[test]
fn cube_golden() {
    golden("cube.html", &script_by_name(&cube(&cube_graph())));
}

#[test]
fn public_cube_golden() {
    golden("cube_public.html", &script_by_name(&public_cube()));
}

#[test]
fn the_cube_makes_no_external_request() {
    let font = FontFace::new("woff2", vec![1, 2, 3, 4, 5]).expect("font");
    let g = cube_graph();
    for html in [
        cube(&g),
        cube(&fixture("x")),
        render_cube(&g, &Vocab::builtin(), Some(&font), &CubeView::default()),
        public_cube(),
    ] {
        assert_cube_self_contained(&html);
    }
}

/// A cube page's own script, and the page without it.
fn split_script(html: &str) -> (&str, String) {
    assert_eq!(
        html.matches("<script").count(),
        2,
        "the theme's script and the cube's"
    );
    let theme = html
        .find(&format!("<script>\n{THEME_SCRIPT}</script>"))
        .expect("the theme's script");
    let start = html
        .match_indices("<script>")
        .map(|(i, _)| i)
        .find(|&i| i != theme)
        .expect("the cube's script, with no attributes");
    let end = start + html[start..].find("</script>").expect("closed");
    let rest = format!("{}{}", &html[..start], &html[end + "</script>".len()..]);
    (&html[start + "<script>".len()..end], rest)
}

/// The cube is the one page with a script: inline, and with no way to reach past the page,
/// write markup or keep state.
fn assert_cube_self_contained(html: &str) {
    let (script, rest) = split_script(html);
    assert_self_contained(&rest);
    assert!(!script.contains("</"), "the script closes early");
    for banned in [
        "http",
        "fetch(",
        "XMLHttpRequest",
        "WebSocket",
        "EventSource",
        "sendBeacon",
        "postMessage",
        "import(",
        "eval(",
        "Function(",
        "innerHTML",
        "outerHTML",
        "insertAdjacentHTML",
        "document.write",
        "localStorage",
        "sessionStorage",
        "indexedDB",
        "cookie",
        "window.open",
        "location.assign",
        "location.replace",
        "location.href",
    ] {
        assert!(!script.contains(banned), "the script uses {banned}");
    }
}

#[test]
fn the_cube_controls_stay_hidden_without_the_script() {
    let html = cube(&cube_graph());
    for held in [
        "<div class=\"bar\" hidden>",
        "<div class=\"xs\" hidden>",
        "<div class=\"zs\" hidden>",
        "<div id=\"tip\" hidden>",
    ] {
        assert!(html.contains(held), "{held}");
    }
}

#[test]
fn a_finger_scrolls_past_the_cube_until_a_tap_takes_it() {
    let html = cube(&cube_graph());
    let still = "touch-action:none";
    let rule = html
        .lines()
        .find(|l| l.contains(still))
        .expect("a held cube");
    assert!(rule.starts_with("#cube.held #view{"), "{rule}");
    assert_eq!(html.matches(still).count(), 1);
    assert!(html.contains("<div class=\"hold\" hidden><button type=\"button\" id=\"hold\">"));
    // One kind of event for mouse, finger and pen, so a tap is never read twice.
    let script = crate::cube_viewer::SCRIPT;
    for old in ["'mousedown'", "'mousemove'", "'mouseup'", "'touchstart'"] {
        assert!(!script.contains(old), "{old}");
    }
    assert!(
        script.contains("'pointercancel'"),
        "the page may take a finger back"
    );
}

#[test]
fn the_cube_starts_with_the_buttons_of_its_classes_pressed() {
    let html = cube(&cube_graph());
    let at = "<section id=\"cube\" class=\"";
    let open = &html[html.find(at).expect("section") + at.len()..];
    let classes = &open[..open.find('"').expect("closed")];
    for class in classes.split(' ') {
        let (k, v) = class.split_once('-').expect("key-value");
        let pressed = format!("data-k=\"{k}\" data-v=\"{v}\" aria-pressed=\"true\"");
        assert!(html.contains(&pressed), "{pressed}");
    }
    assert_eq!(html.matches("aria-pressed=\"true\"").count(), 5);
}

#[test]
fn the_public_cube_offers_only_the_modes_it_holds() {
    let (public, local) = (public_cube(), cube(&cube_graph()));
    for v in ["repo", "reach", "role"] {
        let button = format!("data-k=\"m\" data-v=\"{v}\"");
        assert!(public.contains(&button) && local.contains(&button), "{v}");
    }
    for local_only in [
        "data-k=\"m\" data-v=\"balance\"",
        "data-k=\"m\" data-v=\"mix\"",
        "data-k=\"z\" data-v=\"lines\"",
    ] {
        assert!(local.contains(local_only), "{local_only}");
        assert!(!public.contains(local_only), "public shows {local_only}");
    }
    assert!(!public.contains("data-k=\"z\""));
}

#[test]
fn the_same_graph_gives_the_same_cube() {
    let g = cube_graph();
    assert_eq!(cube(&g), cube(&g));
}

#[test]
fn the_cube_draws_every_crate_on_a_floor_and_lists_the_rest() {
    let html = cube(&cube_graph());
    let still = picture(&html, "s-items-repo-iso");
    assert_eq!(still.matches("<g class=\"c i").count(), 6);
    assert!(
        html.contains("1 crate has no layer from L0 to L7 and stands outside the cube: loose.")
    );
    assert!(html.contains("<title>engine uses app, a higher layer</title>"));
    assert_eq!(still.matches("class=\"up ").count(), 1);
    assert!(html.contains("contract\n5 items, 200 lines, 3 files</title>"));
    assert!(
        html.contains("entry\n1 item, 1 file</title>"),
        "no line count"
    );
    assert!(html.contains("alone</title>"), "nothing read, no counts");
    assert!(html.contains("<td class=\"muted\">Shared types</td>"));
}

#[test]
fn the_public_cube_holds_no_counts_or_details() {
    let html = public_cube();
    for hidden in ["The core", "0.2.0", "MIT", " items", " lines", " files"] {
        assert!(!html.contains(hidden), "public cube shows {hidden}");
    }
    assert!(html.contains("PUBLIC"));
}

#[test]
fn a_graph_with_no_floors_gives_a_cube_page_that_says_so() {
    let html = cube(&Graph::from_facts(&[], &[]));
    assert!(html.contains("No crate has a layer from L0 to L7 yet."));
    assert_self_contained(&html);
}

#[test]
fn every_crate_carries_its_colour_in_each_mode() {
    let html = cube(&cube_graph());
    assert!(html.contains("<section id=\"cube\" class=\"m-repo "));
    for mode in ["repo", "role", "reach", "balance", "mix"] {
        assert!(
            html.contains(&format!("class=\"legend lg lg-{mode}\"")),
            "{mode}"
        );
    }
    // Six crates stand on floors, each with its own class in every colour mode.
    assert_eq!(html.matches("{--c-repo:").count(), 6);
    assert_eq!(html.matches(";--c-balance:").count(), 6);
    // The most depended-on crate is darkest; one that nothing uses sits at the low end.
    assert!(html.contains("var(--reach-high) 100%"));
    assert!(html.contains("var(--reach-high) 0%"));
    // The core's files take their main kind; the theme gives each mode's colours.
    assert!(html.contains("<g class=\"k0\" data-f="));
    assert!(html.contains("--role-entry:"));
    assert!(html.contains("--mix-traits:"));
    // Blocks and uses take their colour from the mode, never inline.
    assert!(!html.contains("<g class=\"c\" style"));
    assert!(html.contains("class=\"u i"));
}

#[test]
fn the_public_cube_colours_only_by_what_it_holds() {
    let html = public_cube();
    for mode in ["repo", "role", "reach"] {
        assert!(html.contains(&format!("lg-{mode}\"")), "{mode}");
    }
    for hidden in [
        "lg-balance\"",
        "lg-mix\"",
        "--c-balance:",
        "class=\"k0",
        "class=\"k1",
    ] {
        assert!(!html.contains(hidden), "public cube shows {hidden}");
    }
}

/// One picture of a cube page, by its id.
fn picture<'a>(html: &'a str, id: &str) -> &'a str {
    let start = html
        .find(&format!("<svg id=\"{id}\""))
        .unwrap_or_else(|| panic!("no picture {id}"));
    let end = start + html[start..].find("</svg>").expect("closed");
    &html[start..end]
}

#[test]
fn the_cube_holds_a_picture_for_each_size_grouping_and_view() {
    for (html, sizes) in [(cube(&cube_graph()), 2), (public_cube(), 1)] {
        assert_eq!(html.matches("<svg id=\"s-").count(), sizes * 2 * 4);
        for size in &["items", "lines"][..sizes] {
            for group in ["repo", "role"] {
                for view in ["iso", "front", "side", "top"] {
                    let id = format!("s-{size}-{group}-{view}");
                    picture(&html, &id);
                    let shows = format!("#cube.z-{size}.g-{group}.v-{view} #{id}{{display:block}}");
                    assert!(html.contains(&shows), "{id} has no rule");
                }
            }
        }
        // Without a script the section's classes pick the iso view of items by repository.
        assert!(
            html.contains("<section id=\"cube\" class=\"m-repo z-items g-repo v-iso lb-lid\">")
        );
        let mut ids: Vec<&str> = html
            .split(" id=\"")
            .skip(1)
            .map(|r| &r[..r.find('"').expect("closed")])
            .collect();
        let all = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), all, "an id repeats");
    }
    assert!(!public_cube().contains("s-lines-"));
}

#[test]
fn every_picture_carries_the_marks_a_viewer_needs() {
    let html = cube(&cube_graph());
    for id in ["s-items-repo-iso", "s-lines-role-front", "s-items-role-top"] {
        let svg = picture(&html, id);
        // Every block knows its floor, its strip and the zoom its name fits from, and carries
        // its name whether or not the still picture shows it.
        let blocks: Vec<&str> = svg.split("<g class=\"c i").skip(1).collect();
        assert_eq!(blocks.len(), 6, "{id}");
        for b in &blocks {
            for mark in ["data-i=", "data-z=", "data-l=", "data-d="] {
                assert!(
                    b.split('>').next().expect("tag").contains(mark),
                    "{id} {mark}"
                );
            }
            assert!(b.contains("class=\"ln\""), "{id}");
        }
        // Each use knows both ends; each name stands once beside the cube.
        assert_eq!(
            svg.matches(" data-a=").count(),
            svg.matches(" data-l2=").count()
        );
        assert_eq!(svg.matches("class=\"lead\"").count(), 6, "{id}");
        // The section box's corners: each wall at each floor line, near and far.
        let strips: usize = svg.split("data-n=\"").nth(1).expect("strips")[..1]
            .parse()
            .expect("n");
        let grid = svg.split("data-grid=\"").nth(1).expect("grid");
        let points = grid[..grid.find('"').expect("closed")].split(' ').count();
        assert_eq!(points, (strips + 1) * 9 * 2, "{id}");
    }
    // A strip's name knows the zoom from which it clears the others, and the first always shows.
    let still = picture(&html, "s-items-repo-iso");
    assert!(still.contains("class=\"dist named\" data-z=\"0.00\""));
    let names = still.matches("class=\"dist").count();
    assert!(names > 1 && still.matches(" data-z=").count() == names + 6);
    assert!(html.contains("svg.cube .dist:not(.named){display:none}"));
    // The still picture names a block only where its name fits; the callouts give the count.
    let still = picture(&html, "s-items-repo-iso");
    assert!(still.contains("class=\"c i0 named\""));
    assert!(
        still.contains("class=\"c i1\""),
        "core's name does not fit at the still zoom"
    );
    assert!(still.contains(">core <tspan class=\"n\">5</tspan></text>"));
}
