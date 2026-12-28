use super::cube_tests::{cube, cube_graph, public_cube};
use super::*;
use agora_model::{Fact, NodeId, Value, json};
use std::path::PathBuf;

pub(super) fn fixture(description: &str) -> Graph {
    let f = |s: &str, k: &str, v: Value| Fact::new(s, k, v, "t", "t");
    let mut facts = vec![
        f("crate:alpha/core", "cargo.layer", json!(1)),
        f("crate:alpha/core", "cargo.kind", json!("component")),
        f("crate:alpha/core", "cargo.description", json!(description)),
        f("crate:alpha/core", "cargo.manifest_dir", json!("core")),
        f("crate:alpha/core", "cargo.version", json!("0.2.0")),
        f("crate:alpha/core", "cargo.license", json!("MIT")),
        f(
            "crate:alpha/core",
            "cargo.modules",
            json!(["graph", "model"]),
        ),
        f("crate:alpha/core", "cargo.third_party", json!(2)),
        f("crate:alpha/core", "plate.layer", json!(5)),
        f("crate:alpha/app", "cargo.layer", json!(6)),
        f("crate:alpha/app", "cargo.targets", json!(["bin"])),
        f("crate:alpha/app", "cargo.uses", json!("crate:alpha/core")),
        f("crate:alpha/app", "cargo.third_party", json!(["lexopt"])),
        f("crate:alpha/engine", "plate.layer", json!(3)),
        f("crate:alpha/engine", "plate.kind", json!("machine")),
        f("crate:alpha/engine", "cargo.targets", json!(["lib"])),
        f("crate:alpha/engine", "cargo.uses", json!("crate:alpha/app")),
        f("crate:alpha/ghost", "plate.layer", json!(2)),
        f("crate:beta/beta-one", "cargo.targets", json!(["lib"])),
        f(
            "crate:beta/beta-one",
            "cargo.uses",
            json!("crate:alpha/core"),
        ),
        f("crate:beta/beta-two", "cargo.targets", json!(["lib"])),
        f(
            "crate:beta/beta-two",
            "cargo.uses",
            json!("crate:beta/beta-one"),
        ),
        f(
            "crate:beta/a-really-quite-long-crate-name-that-must-be-shortened",
            "cargo.layer",
            json!(0),
        ),
        f(
            "crate:beta/a-really-quite-long-crate-name-that-must-be-shortened",
            "cargo.uses",
            json!("crate:alpha/core"),
        ),
    ];
    // One format crosses the repositories; one comes from outside.
    for (id, name, v, writer, reader) in [
        (
            "format:wire@1",
            "Wire",
            1,
            "crate:alpha/core",
            "crate:beta/beta-one",
        ),
        ("format:conf@2", "Settings", 2, "outside", "crate:alpha/app"),
    ] {
        facts.push(f(id, "format.name", json!(name)));
        facts.push(f(id, "format.v", json!(v)));
        facts.push(f(id, "format.writer", json!(writer)));
        facts.push(f(id, "format.reader", json!(reader)));
    }
    let repos = [
        ("alpha".to_string(), PathBuf::from("/r/alpha")),
        ("beta".to_string(), PathBuf::from("/r/beta")),
        ("gone".to_string(), PathBuf::from("/r/gone")),
    ];
    Graph::from_facts(&facts, &repos)
}

fn page(graph: &Graph, font: Option<&FontFace>) -> String {
    render_html(graph, &StackLayout::build(graph), &Vocab::builtin(), font)
}

pub(super) fn golden(name: &str, actual: &str) {
    agora_golden::check(env!("CARGO_MANIFEST_DIR"), name, actual);
}

#[test]
fn page_golden() {
    golden("draw.html", &page(&fixture("The core"), None));
}

#[test]
fn the_same_graph_gives_the_same_page() {
    let g = fixture("The core");
    assert_eq!(page(&g, None), page(&g, None));
}

#[test]
fn the_page_takes_its_mode_from_a_frame_or_the_address_and_else_follows_the_device() {
    for html in [
        page(&fixture("x"), None),
        cube(&cube_graph()),
        public_cube(),
    ] {
        assert!(html.contains(":root[data-theme=bright]{color-scheme:light;"));
        assert!(
            html.contains(
                "@media (prefers-color-scheme:light),print{\n:root:not([data-theme=dark]){"
            )
        );
        assert_eq!(html.matches(THEME_SCRIPT).count(), 1);
    }
    // The script hears its own frame only, and takes two words.
    assert!(THEME_SCRIPT.contains("e.source === parent"));
    assert!(THEME_SCRIPT.contains("m === 'dark' || m === 'bright'"));
}

/// The page with its theme script taken out: that script is the one every page has.
fn without_theme(html: &str) -> String {
    let script = format!("<script>\n{THEME_SCRIPT}</script>\n");
    assert_eq!(html.matches(&script).count(), 1, "one theme script");
    html.replacen(&script, "", 1)
}

/// The page stands alone: no other script, no request, every link stays inside it.
pub(super) fn assert_self_contained(html: &str) {
    let html = &without_theme(html);
    assert!(html.starts_with("<!DOCTYPE html>"));
    for banned in [
        "<script", "http://", "https://", "src=", "@import", "<link", "<iframe", "<img",
    ] {
        assert!(!html.contains(banned), "page contains {banned}");
    }
    for (i, _) in html.match_indices("url(") {
        let rest = &html[i..];
        assert!(
            rest.starts_with("url(data:") || rest.starts_with("url(#"),
            "a url that leaves the page"
        );
    }
    for (i, _) in html.match_indices("href=\"") {
        assert!(
            html[i..].starts_with("href=\"#"),
            "a link that leaves the page"
        );
    }
}

#[test]
fn the_page_makes_no_external_request() {
    let font = FontFace::new("woff2", vec![1, 2, 3, 4, 5]).expect("font");
    for html in [page(&fixture("x"), None), page(&fixture("x"), Some(&font))] {
        assert_self_contained(&html);
    }
}

#[test]
fn text_from_repositories_is_escaped() {
    let nasty = "<script>&\"'";
    let html = page(&fixture(nasty), None);
    assert!(!without_theme(&html).contains("<script"));
    assert!(html.contains("&lt;script&gt;&amp;&quot;&#39;"));
}

#[test]
fn names_that_need_escaping_stay_inside_their_attributes() {
    let f = |k: &str, v: Value| Fact::new("crate:r/a\"><b>", k, v, "t", "t");
    let facts = vec![f("cargo.layer", json!(1))];
    let g = Graph::from_facts(&facts, &[("r".to_string(), PathBuf::from("/r"))]);
    let html = page(&g, None);
    assert!(!html.contains("<b>\""));
    assert!(html.contains("id=\"card-r-a-b\""));
}

#[test]
fn every_link_has_a_card_and_every_card_links_back() {
    let html = page(&fixture("x"), None);
    let mut ids: Vec<&str> = html
        .match_indices("id=\"card-")
        .map(|(i, _)| {
            let rest = &html[i + 4..];
            &rest[..rest.find('"').expect("quote")]
        })
        .collect();
    assert_eq!(ids.len(), 6);
    for (i, _) in html.match_indices("href=\"#card-") {
        let rest = &html[i + 7..];
        let target = &rest[..rest.find('"').expect("quote")];
        assert!(ids.contains(&target), "{target} has no card");
    }
    assert_eq!(html.matches("href=\"#map\"").count(), 6);
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 6);
}

#[test]
fn a_font_is_embedded_for_headings_only() {
    let font = FontFace::new("woff2", vec![0xde, 0xad, 0xbe, 0xef]).expect("font");
    let html = page(&fixture("x"), Some(&font));
    assert!(html.contains("@font-face"));
    assert!(html.contains("url(data:font/woff2;base64,3q2+7w==)"));
    assert!(html.contains("--head:\"Agora Heading\", ui-monospace, monospace"));
    assert!(html.contains("font:14px/1.5 ui-monospace, monospace"));
    let plain = page(&fixture("x"), None);
    assert!(!plain.contains("@font-face"));
    assert!(plain.contains("--head:ui-monospace, monospace"));
}

#[test]
fn only_known_font_types_are_embedded() {
    assert!(FontFace::new("WOFF", vec![]).is_ok());
    assert_eq!(
        FontFace::new("exe", vec![]),
        Err(DrawError::UnsupportedFont("exe".into()))
    );
}

#[test]
fn the_page_says_what_it_shows() {
    let html = page(&fixture("x"), None);
    assert!(html.contains("<title id=\"wm-title\">Agora, software factory</title>"));
    assert!(html.contains("<b>3</b> repos"));
    assert!(html.contains("<b>6</b> crates"));
    assert!(html.contains("<b>2</b> need a plate"));
    assert!(html.contains("layer violations"));
    assert!(html.contains("1 stray plate: crate:alpha/ghost names no crate"));
    assert!(html.contains("plate conflict: crate says L1, config says L5; the crate wins"));
    assert!(html.contains("<span class=\"badge amber\">NEEDS A PLATE</span>"));
    assert!(html.contains("class=\"bad\""));
}

fn krate(name: &str, layer: Option<u8>, uses: &[&str]) -> agora_graph::catalogue::CatalogueCrate {
    agora_graph::catalogue::CatalogueCrate {
        name: name.to_string(),
        kind: "component".to_string(),
        layer,
        description: None,
        licence: None,
        version: None,
        edition: None,
        targets: vec!["lib".to_string()],
        modules: Vec::new(),
        uses: uses.iter().map(|u| NodeId(u.to_string())).collect(),
        items: Vec::new(),
    }
}

pub(super) fn public_catalogue() -> agora_graph::catalogue::Catalogue {
    let mut core = krate("core", Some(1), &[]);
    core.description = Some("The core".to_string());
    core.licence = Some("MIT".to_string());
    core.version = Some("0.2.0".to_string());
    core.modules = vec!["graph".to_string(), "model".to_string()];
    agora_graph::catalogue::Catalogue {
        v: 1,
        repos: vec![
            agora_graph::catalogue::CatalogueRepo {
                name: "alpha".to_string(),
                crates: vec![krate("app", Some(6), &["crate:alpha/core"]), core],
            },
            agora_graph::catalogue::CatalogueRepo {
                name: "beta".to_string(),
                crates: vec![krate("beta-one", None, &["crate:alpha/core"])],
            },
        ],
        formats: vec![agora_graph::catalogue::CatalogueFormat {
            id: "wire".to_string(),
            name: "Wire".to_string(),
            v: 1,
            writers: vec![NodeId("crate:alpha/core".to_string())],
            readers: vec![NodeId("crate:beta/beta-one".to_string())],
        }],
    }
}

fn public_page() -> String {
    render_public(&public_catalogue(), &Vocab::builtin())
}

#[test]
fn public_page_golden() {
    golden("draw_public.html", &public_page());
}

#[test]
fn the_public_page_is_the_same_every_time() {
    assert_eq!(public_page(), public_page());
}

#[test]
fn the_public_page_says_how_many_crates() {
    let html = public_page();
    assert!(html.contains("<b>public crates:</b> 3 in 2 repositories"));
    assert!(!html.contains("layer violation"));
    assert!(!html.contains("not read"));
    assert!(!html.contains("not set"));
    assert!(!html.contains("no description yet"));
    assert!(!html.contains("OUTSIDE"));
    assert!(!html.contains("\"plates\""));
}

#[test]
fn a_cross_repository_use_keeps_its_link() {
    let html = public_page();
    assert!(html.contains("href=\"#card-alpha-core\""));
}

#[test]
fn the_public_page_leaks_nothing_private() {
    use agora_graph::catalogue::catalogue;
    let f = |s: &str, k: &str, v: Value| Fact::new(s, k, v, "t", "t");
    let facts = vec![
        f("crate:pub/a", "cargo.description", json!("hidden-blurb")),
        f("crate:pub/a", "cargo.modules", json!(["hidden-module"])),
        f("crate:pub/a", "cargo.manifest_dir", json!("secret-dir/a")),
        f("crate:pub/a", "cargo.third_party", json!(["hidden-dep"])),
        f("crate:pub/a", "cargo.uses", json!("crate:priv/p")),
        f("crate:priv/p", "cargo.layer", json!(2)),
        f("repo:pub", "git.branch", json!("hidden-branch")),
        f("repo:pub", "git.head", json!("deadbeef1234")),
        f("repo:pub", "git.changes", json!(7)),
        f("crate:pub/a", "spend.reads", json!(41)),
        f("crate:pub/a", "spend.edits", json!(12)),
        f("crate:pub/a", "spend.sessions", json!(3)),
    ];
    let repos = [
        ("pub".to_string(), PathBuf::from("/home/someone/pub")),
        ("priv".to_string(), PathBuf::from("/home/someone/priv")),
    ];
    let graph = Graph::from_facts(&facts, &repos);
    let cat = catalogue(&graph, &["pub".to_string()]);
    let html = render_public(&cat, &Vocab::builtin());
    for secret in [
        "/home",
        "someone",
        "secret-dir",
        "hidden-dep",
        "hidden-blurb",
        "hidden-module",
        "CHECKS",
        "hidden-branch",
        "deadbeef",
        "priv",
        "branch",
        "SPEND",
        "41 reads",
    ] {
        assert!(!html.contains(secret), "{secret} leaked");
    }
    assert!(html.contains("<b>public crates:</b> 1 in 1 repository"));
}

#[test]
fn the_public_graph_has_no_paths() {
    let g = public_graph(&public_catalogue());
    for n in g.nodes() {
        assert!(!n.attrs.contains_key("cargo.manifest_dir"));
    }
    assert_eq!(g.crates_in("alpha").len(), 2);
}

#[test]
fn session_spend_shows_on_the_private_page_only() {
    let f = |s: &str, k: &str, v: Value| Fact::new(s, k, v, "t", "t");
    let facts = vec![
        f("crate:alpha/core", "cargo.layer", json!(1)),
        f("crate:alpha/core", "spend.reads", json!(41)),
        f("crate:alpha/core", "spend.edits", json!(12)),
        f("crate:alpha/core", "spend.sessions", json!(3)),
        f("crate:alpha/bare", "cargo.layer", json!(1)),
        f("crate:alpha/bare", "spend.reads", json!(0)),
        f("crate:alpha/bare", "spend.edits", json!(0)),
        f("crate:alpha/bare", "spend.sessions", json!(0)),
    ];
    let graph = Graph::from_facts(&facts, &[("alpha".to_string(), PathBuf::from("/r/alpha"))]);
    let html = page(&graph, None);
    assert!(
        html.contains("41 reads, 12 edits in 3 sessions"),
        "private page"
    );
    assert!(html.contains("no reads or edits"));
    assert!(
        !page(&fixture("x"), None).contains("SPEND"),
        "only --spend adds it"
    );
}

#[test]
fn the_header_carries_the_wordmark_in_its_own_colours() {
    let html = page(&fixture("x"), None);
    let header = &html[html.find("<header>").expect("header")..html.find("</header>").unwrap()];
    assert!(header.contains("<h1><svg class=\"wordmark\""));
    assert!(header.contains("<title id=\"wm-title\">Agora, software factory</title>"));
    assert!(html.contains(".wordmark .s0{fill:#098db2}"));
    assert!(html.contains(".wordmark .n4{stroke:#6bd7ff}"));
    assert!(html.contains("SIL Open Font License 1.1"));
}

#[test]
fn the_neon_glows_in_both_modes_and_flickers_unless_motion_is_reduced() {
    let html = page(&fixture("x"), None);
    assert!(!html.contains("@media (prefers-color-scheme:light),print{.wordmark"));
    assert!(html.contains("@keyframes wm-flicker"));
    // Each letter keeps its own beat, so they never all go dark at once.
    let beats: Vec<&str> = (0..5)
        .map(|i| {
            let rule = format!(".wordmark .n{i}{{animation-duration:");
            let at = html.find(&rule).expect("a beat per letter") + rule.len();
            html[at..].split(';').next().unwrap()
        })
        .collect();
    let mut unique = beats.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), 5, "{beats:?}");
    assert!(html.contains("@media (prefers-reduced-motion:reduce){.wordmark .n{animation:none}}"));
}

fn slides(graph: &Graph) -> String {
    render_slides(graph, &Vocab::builtin(), None, None)
}

/// Eight layers in each of `repos` repositories; one layer of the first holds `crowd` crates.
fn crowded(repos: usize, crowd: usize) -> Graph {
    let mut facts = Vec::new();
    let mut roots = Vec::new();
    for r in 0..repos {
        roots.push((format!("repo{r}"), PathBuf::from(format!("/r/repo{r}"))));
        for layer in 0..8 {
            let here = if r == 0 && layer == 2 { crowd } else { 2 };
            for k in 0..here {
                let id = format!("crate:repo{r}/repo{r}-part-{layer}-number-{k}");
                facts.push(Fact::new(&id, "cargo.layer", json!(layer), "t", "t"));
            }
        }
    }
    Graph::from_facts(&facts, &roots)
}

#[test]
fn the_shape_keeps_every_chip_in_its_layer_however_crowded() {
    for (repos, crowd) in [(4, 2), (4, 7), (4, 24), (2, 90)] {
        let html = slides(&crowded(repos, crowd));
        let sheet = &html[html.find(">The shape<").expect("the shape")..];
        let sheet = &sheet[..sheet.find("</svg>").expect("closed")];
        let number = |tag: &str, name: &str| -> f64 {
            let at = tag.find(&format!(" {name}=\"")).expect(name) + name.len() + 3;
            let text = tag[at..].split('"').next().expect("closed");
            text.parse().expect("a number")
        };
        let rules: Vec<f64> = sheet
            .split("<line ")
            .skip(1)
            .filter(|l| l.contains("class=\"band\""))
            .map(|l| number(&format!(" {l}"), "y1"))
            .collect();
        assert_eq!(rules.len(), 8);
        // Each chip's box, and the layer its name says it is in.
        let chips: Vec<([f64; 4], usize)> = sheet
            .split("<g class=\"chip\"")
            .skip(1)
            .map(|g| {
                let (x, y) = (number(g, "x"), number(g, "y"));
                let layer = g.split("-part-").nth(1).expect("a name")[..1].parse();
                let sides = [x, y, x + number(g, "width"), y + number(g, "height")];
                (sides, layer.expect("a layer"))
            })
            .collect();
        assert_eq!(chips.len(), repos * 16 - 2 + crowd);
        for (i, (a, layer)) in chips.iter().enumerate() {
            let band = 7 - layer;
            let below = rules.get(band + 1).copied().unwrap_or(900.0 - 56.0);
            assert!(
                a[1] > rules[band] && a[3] < below,
                "{crowd}: a chip of L{layer} leaves its band"
            );
            for (b, _) in &chips[i + 1..] {
                let apart = a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1];
                assert!(apart, "{crowd}: two chips overlap in L{layer}");
            }
        }
    }
}

#[test]
fn slides_golden() {
    golden("slides.html", &slides(&fixture("The core")));
}

#[test]
fn public_slides_golden() {
    golden(
        "slides_public.html",
        &render_public_slides(&public_catalogue(), &Vocab::builtin(), None),
    );
}

#[test]
fn the_slides_make_no_external_request() {
    let font = FontFace::new("woff2", vec![1, 2, 3, 4, 5]).expect("font");
    let g = fixture("x");
    for html in [
        slides(&g),
        render_slides(&g, &Vocab::builtin(), Some(&font), None),
        render_public_slides(&public_catalogue(), &Vocab::builtin(), None),
    ] {
        assert_self_contained(&html);
    }
}

#[test]
fn the_same_graph_gives_the_same_slides() {
    let g = fixture("The core");
    assert_eq!(slides(&g), slides(&g));
}

#[test]
fn every_slide_link_lands_on_a_slide() {
    let html = slides(&fixture("x"));
    let ids: Vec<&str> = html
        .match_indices("<section class=\"slide\" id=\"")
        .map(|(i, m)| {
            let rest = &html[i + m.len()..];
            &rest[..rest.find('"').expect("closed id")]
        })
        .collect();
    assert!(
        ids.len() >= 3,
        "title, shape and at least one more: {ids:?}"
    );
    for (i, _) in html.match_indices("href=\"#s") {
        let rest = &html[i + 7..];
        let target = &rest[..rest.find('"').expect("closed href")];
        assert!(ids.contains(&target), "link to missing slide {target}");
    }
}

#[test]
fn the_stack_page_takes_the_sketch_look_and_the_other_pages_keep_theirs() {
    let html = page(&fixture("d"), None);
    let look = [
        // Sans-serif text; code and drawings stay monospace.
        "body{font-family:ui-sans-serif,system-ui,sans-serif}",
        "code{font-family:ui-monospace,monospace}",
        "svg text{font:12px ui-monospace, monospace;",
        // Headings in the text colour, each section's with a small glowing square.
        "h1,h2,h3{color:var(--text)}",
        "h2::before{content:\"\";width:10px;height:10px;background:var(--accent);box-shadow:0 0 8px var(--accent)}",
        // A pink glow on the opened card, a glow on the box under the pointer.
        ".card:target{border-color:var(--person);background:var(--raised);box-shadow:0 0 0 1px var(--person),0 0 22px color-mix(in srgb,var(--person) 30%,transparent)}",
        "svg a:hover .box{filter:drop-shadow(0 0 6px var(--accent))}",
    ];
    for rule in look {
        assert!(html.contains(rule), "the stack page lacks {rule}");
    }
    // Boxes keep their repository colours.
    assert!(html.contains("svg .box{stroke:var(--series)}"));
    let graph = fixture("d");
    let vocab = Vocab::builtin();
    let others = [
        render_slides(&graph, &vocab, None, None),
        render_cube(&graph, &vocab, None, &CubeView::default()),
    ];
    for other in others {
        assert!(!other.contains("h2::before") && !other.contains("ui-sans-serif"));
    }
}

#[test]
fn a_narrow_screen_shows_one_repository_at_a_time_with_every_crate() {
    let graph = fixture("d");
    let html = page(&graph, None);
    let one = &html[html.find("<div class=\"one\"").expect("the narrow list")..];
    let one = &one[..one.find("</div>\n<p").expect("closed")];
    let repos = StackLayout::build(&graph).columns.len();
    assert!(repos > 1);
    assert_eq!(one.matches("<input type=\"radio\"").count(), repos);
    assert_eq!(one.matches(" checked>").count(), 1, "one starts chosen");
    assert_eq!(one.matches("<ol ").count(), repos);
    // The same crates as the picture, each once.
    let links = |part: &str| {
        let ends = part.match_indices("href=\"#card-");
        let mut all: Vec<String> = ends
            .map(|(i, _)| part[i + 12..].split('"').next().unwrap_or("").to_string())
            .collect();
        all.sort();
        all
    };
    let wide = &html[html.find("<svg id=\"stack\"").expect("the picture")..];
    let wide = &wide[..wide.find("</svg>").expect("closed")];
    assert_eq!(links(one), links(wide));
    // Each choice shows its own list, and only below the width where the picture leaves.
    for k in 1..=repos {
        let rule =
            format!(".one input:nth-of-type({k}):checked~ol:nth-of-type({k}){{display:block}}");
        assert!(html.contains(&rule), "{rule}");
    }
    let narrow =
        html.find("@media screen and (max-width:760px){\n#map .scroll,#map .wide{display:none}");
    assert!(narrow.is_some_and(|at| html.find(".one{display:none}").is_some_and(|hid| hid < at)));
}

#[test]
fn a_narrow_screen_opens_on_a_repository_that_holds_crates() {
    let layer = Fact::new("crate:beta/core", "cargo.layer", json!(1), "t", "t");
    let repos = ["alpha", "beta", "gamma"].map(|r| (r.to_string(), PathBuf::from("/r").join(r)));
    let html = page(&Graph::from_facts(&[layer], &repos), None);
    assert!(html.contains("id=\"one-1\" checked>"), "beta is chosen");
    // With no crates anywhere, the first choice stands.
    let html = page(&Graph::from_facts(&[], &repos), None);
    assert!(!html.contains("id=\"one-0\"") || html.contains("id=\"one-0\" checked>"));
}

#[test]
fn the_tab_page_opens_each_view_in_a_frame_and_holds_no_data() {
    let html = render_tabs();
    golden("tabs.html", &html);
    let own = format!("<script>\n{}</script>\n", tabs::SCRIPT);
    let rest = without_theme(&html);
    assert_eq!(
        rest.matches(&own).count(),
        1,
        "its own script, inline and whole"
    );
    let rest = rest.replacen(&own, "", 1);
    for banned in [
        "<script", "http://", "https://", "src=", "@import", "<link", "<iframe", "<img",
    ] {
        assert!(!rest.contains(banned), "the tab page contains {banned}");
    }
    // Each tab names its view's file; without the script the same files are plain links.
    for (id, name, file) in tabs::VIEWS {
        assert!(rest.contains(&format!(
            "<a href=\"#{id}\" data-file=\"{file}\">{name}</a>"
        )));
        assert!(rest.contains(&format!("<a href=\"{file}\">{name}</a>")));
    }
    for (i, _) in rest.match_indices("href=\"") {
        let to = &rest[i + 6..];
        let to = &to[..to.find('"').expect("closed")];
        assert!(
            to.starts_with('#') || tabs::VIEWS.iter().any(|v| v.2 == to),
            "a link to {to}"
        );
    }
    assert!(rest.contains("class=\"wordmark\""));
    assert!(rest.contains("<button id=\"mode\" type=\"button\""));
    // Full screen shows only where the device offers it.
    assert!(rest.contains("<button id=\"full\" type=\"button\" hidden"));
}

#[test]
fn the_tab_script_reaches_only_its_views_and_keeps_only_the_mode() {
    let script = tabs::SCRIPT;
    assert!(!script.contains("</"), "the script closes early");
    for banned in [
        "http",
        "fetch(",
        "XMLHttpRequest",
        "WebSocket",
        "EventSource",
        "sendBeacon",
        "import(",
        "eval(",
        "Function(",
        "innerHTML",
        "outerHTML",
        "insertAdjacentHTML",
        "document.write",
        "sessionStorage",
        "indexedDB",
        "cookie",
        "window.open",
        "location.assign",
        "location.replace",
        "location.href",
    ] {
        assert!(!script.contains(banned), "the tab script uses {banned}");
    }
    // It tells its views one word and keeps one word between visits.
    assert_eq!(script.matches("postMessage(").count(), 1);
    assert!(script.contains("postMessage({ agoraTheme: m }, '*')"));
    assert_eq!(script.matches("localStorage.").count(), 2);
    assert!(script.contains("localStorage.getItem('agora-theme')"));
    assert!(script.contains("localStorage.setItem('agora-theme', m)"));
    // A frame opens only the file its tab names.
    assert_eq!(script.matches(".src").count(), 1);
    assert!(script.contains("f.src = tab.dataset.file;"));
}
