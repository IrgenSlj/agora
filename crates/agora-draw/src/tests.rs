use super::*;
use agora_model::{Fact, Value, json};
use std::path::{Path, PathBuf};

fn fixture(description: &str) -> Graph {
    let f = |s: &str, k: &str, v: Value| Fact::new(s, k, v, "t", "t");
    let facts = vec![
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

fn golden(name: &str, actual: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    if std::env::var("AGORA_BLESS").is_ok_and(|v| v == "1") {
        std::fs::write(&path, actual).expect("write golden");
        return;
    }
    let want = std::fs::read_to_string(&path).expect("golden file exists; run with AGORA_BLESS=1");
    assert_eq!(
        actual, want,
        "{name} differs; run with AGORA_BLESS=1 to update"
    );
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
fn the_page_makes_no_external_request() {
    let font = FontFace::new("woff2", vec![1, 2, 3, 4, 5]).expect("font");
    for html in [page(&fixture("x"), None), page(&fixture("x"), Some(&font))] {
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
}

#[test]
fn text_from_repositories_is_escaped() {
    let nasty = "<script>&\"'";
    let html = page(&fixture(nasty), None);
    assert!(!html.contains("<script"));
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
    assert!(html.contains("<h1>AGORA</h1>"));
    assert!(html.contains("<b>3</b> repos"));
    assert!(html.contains("<b>6</b> crates"));
    assert!(html.contains("<b>2</b> need a plate"));
    assert!(html.contains("layer violations"));
    assert!(html.contains("1 stray plate: crate:alpha/ghost names no crate"));
    assert!(html.contains("plate conflict: crate says L1, config says L5; the crate wins"));
    assert!(html.contains("<span class=\"badge amber\">NEEDS A PLATE</span>"));
    assert!(html.contains("class=\"bad\""));
}
