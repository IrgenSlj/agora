//! The everyday commands: practice, status, map, show, diff, log, draw, check, catalogue,
//! dupes, find and the drafts.

use super::*;

#[test]
fn draft_practice_reads_the_fixture_files() {
    let out = agora(&["draft", "practice"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let want = "\
PRACTICE  1 repository, 13 rules
fx
  fix      dev-debug       full debug info: add debug = \"line-tables-only\" under [profile.dev]
  ok       toolchain       rust-toolchain.toml
  ok       test-files      0 in all; none above 3 in one crate
  fix      empty-tests     alpha lib, beta lib, beta bin beta: no test inside, so say test = false
  ok       feature-split   2 crates; no test turns on another crate's feature
  unknown  quiet-check     no AGENTS.md
  unknown  full-run        no AGENTS.md
  unknown  rules-size      no AGENTS.md
  ok       file-size       5 read; none over 1000 lines or 40 KiB
  ok       ci-cancel       no workflow runs on a push
  ok       ci-advice       no workflow runs on a push
  unknown  ci-deploy-path  no deploy waits on a workflow
  ok       ci-pins         no actions used
fix 2 · unknown 4 · ok 7
";
    assert!(text(&out.stdout).starts_with(want), "{}", text(&out.stdout));
}

#[test]
fn draft_sweep_writes_one_prompt_per_repository_to_fix() {
    let out = agora(&["draft", "sweep", "dev-debug"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let got = text(&out.stdout);
    assert!(
        got.starts_with("SWEEP  dev-debug  1 to fix of 1 repository\n"),
        "{got}"
    );
    assert!(got.contains("\nfx  fix\n"), "{got}");
    assert!(got.contains("scripts/measure.sh "), "{got}");
    assert!(
        got.contains("Done when `agora draft practice fx` says dev-debug ok"),
        "{got}"
    );
    let got = text(&agora(&["draft", "sweep", "ci-pins"]).stdout);
    assert!(got.contains("  ok       fx  no actions used\n"), "{got}");
    assert!(got.ends_with("nothing to fix\n"), "{got}");
}

#[test]
fn status_json_has_one_repo_and_two_crates() {
    let out = agora(&["status", "--json"]);
    assert!(out.status.success());
    let v = agora_model::agora_json::parse_bytes(&out.stdout).expect("valid JSON");
    assert_eq!(v.get("v").and_then(|v| v.as_u64()), Some(1));
    let repos = v.get("repos").and_then(|v| v.as_array()).expect("repos");
    assert_eq!(repos.len(), 1);
    let count = |key: &str| repos[0].get(key).and_then(|v| v.as_u64());
    assert_eq!(count("crates"), Some(2));
    assert_eq!(count("labelled"), Some(1));
    assert_eq!(count("described"), Some(1));
}

#[test]
fn map_plain_shows_the_crates() {
    let out = agora(&["map", "--plain"]);
    let text = String::from_utf8(out.stdout).expect("utf-8");
    assert!(text.contains("alpha"));
    assert!(text.contains("beta"));
    assert!(!text.contains('\x1b'));
}

#[test]
fn map_matrix_draws_uses_in_layer_order() {
    let out = agora(&["map", "--matrix", "--plain", "--ascii"]);
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8(out.stdout).expect("utf-8");
    assert!(text.starts_with("MATRIX"), "{text}");
    assert!(text.contains("CRATES"));
    for cmd in [&["status", "--matrix"][..], &["map", "--matrix", "--json"]] {
        assert_eq!(agora(cmd).status.code(), Some(2), "{cmd:?}");
    }
}

#[test]
fn unknown_command_exits_two() {
    let out = agora(&["no-such-command-xyz"]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn a_plate_in_the_configuration_places_a_crate() {
    let file = config_with(
        &scratch("plate"),
        r#","plates":{"fx":{"beta":3,"ghost":2}}"#,
    );
    let out = run(&file, None, &["map", "--json"]);
    assert!(out.status.success());
    let v = agora_model::agora_json::parse_bytes(&out.stdout).expect("valid JSON");
    let nodes = v.get("nodes").and_then(|v| v.as_array()).expect("nodes");
    let beta = nodes
        .iter()
        .find(|n| n.get("id").and_then(|v| v.as_str()) == Some("crate:fx/beta"))
        .expect("beta");
    assert_eq!(beta.get("layer").and_then(|v| v.as_u64()), Some(3));
    let stray = v
        .get("stray_plates")
        .and_then(|v| v.as_array())
        .expect("stray");
    assert_eq!(stray.len(), 1);
    assert_eq!(stray[0].as_str(), Some("crate:fx/ghost"));
    assert_eq!(nodes.len(), 3);
}

#[test]
fn show_prints_a_card_for_a_known_crate() {
    let out = agora(&["show", "--plain", "alpha"]);
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8(out.stdout).expect("utf-8");
    assert!(text.contains("PART CARDS"));
    assert!(text.contains("alpha"));
    assert!(text.contains("KINDS OF PART"));
    assert!(!text.contains('\x1b'));
}

#[test]
fn show_json_holds_one_card_per_part() {
    let out = agora(&["show", "--json", "alpha", "beta"]);
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8(out.stdout).expect("utf-8");
    assert!(text.starts_with("{\n  \"v\": 1,\n  \"parts\": [\n    {\n      \"name\": \"alpha\","));
    assert!(text.contains("\"name\": \"beta\""));
}

#[test]
fn show_unknown_name_exits_one_and_suggests() {
    let out = agora(&["show", "alph"]);
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8(out.stderr).expect("utf-8");
    assert!(err.contains("agora: no crate named alph"));
    assert!(err.contains("alpha"));
}

#[test]
fn show_without_a_name_exits_two() {
    let out = agora(&["show"]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn diff_writes_one_entry_then_sees_no_change() {
    let state = state_dir("diff");
    let first = agora_in(&state, &["diff", "--plain"]);
    assert_eq!(first.status.code(), Some(0));
    let text = String::from_utf8(first.stdout).expect("utf-8");
    assert!(text.starts_with("DIFF  first entry\n"), "{text}");
    assert!(text.contains(" facts from 1 repo\n"), "{text}");
    assert!(!text.contains('\x1b'), "{text}");
    let log = state.join("log.jsonl");
    let lines = std::fs::read_to_string(&log).expect("log").lines().count();
    assert_eq!(lines, 1);

    let second = agora_in(&state, &["diff", "--plain"]);
    assert_eq!(second.status.code(), Some(0));
    let text = String::from_utf8(second.stdout).expect("utf-8");
    assert!(text.starts_with("DIFF\nno change\n"), "{text}");
    assert_eq!(
        std::fs::read_to_string(&log).expect("log").lines().count(),
        1
    );
    assert!(!state.join("log.jsonl.lock").exists());
    let _ = std::fs::remove_dir_all(&state);
}

#[test]
fn log_verify_passes_then_fails_after_a_corruption() {
    let state = state_dir("verify");
    let none = agora_in(&state, &["log", "--plain"]);
    assert_eq!(none.status.code(), Some(0));
    let text = String::from_utf8(none.stdout).expect("utf-8");
    assert!(text.contains("no log yet: run agora diff\n"), "{text}");
    let empty = agora_in(&state, &["log", "--json"]);
    assert_eq!(
        String::from_utf8_lossy(&empty.stdout),
        "{\n  \"v\": 1,\n  \"entries\": []\n}\n"
    );
    assert_eq!(agora_in(&state, &["diff"]).status.code(), Some(0));
    let ok = agora_in(&state, &["log", "--verify"]);
    assert_eq!(ok.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(ok.stdout).expect("utf-8"),
        "chain ok: 1 entry\n"
    );

    let log = state.join("log.jsonl");
    let text = std::fs::read_to_string(&log).expect("log");
    let at = text.find("cargo.").expect("a cargo fact") + 1;
    let mut bytes = text.into_bytes();
    bytes[at] = b'X';
    std::fs::write(&log, bytes).expect("corrupt");
    let bad = agora_in(&state, &["log", "--verify"]);
    assert_eq!(bad.status.code(), Some(1));
    assert!(
        String::from_utf8(bad.stderr)
            .expect("utf-8")
            .contains("line 1")
    );
    let _ = std::fs::remove_dir_all(&state);
}

#[test]
fn show_json_says_where_the_layer_came_from() {
    let out = agora(&["show", "--json", "alpha", "beta"]);
    let v = agora_model::agora_json::parse_bytes(&out.stdout).expect("valid JSON");
    let cards = v.get("parts").and_then(|p| p.as_array()).expect("parts");
    assert_eq!(
        cards[0].get("layer_from").and_then(|v| v.as_str()),
        Some("crate")
    );
    assert!(cards[1].get("layer_from").is_some_and(|v| v.is_null()));
}

#[test]
fn draw_writes_one_html_file() {
    let dir = scratch("draw-file");
    let file = dir.join("page.html");
    let out = agora(&["draw", "-o", file.to_str().expect("utf-8")]);
    assert_eq!(out.status.code(), Some(0));
    let err = String::from_utf8(out.stderr).expect("utf-8");
    assert!(err.contains("2 crates  headings in monospace"), "{err}");
    let html = std::fs::read_to_string(&file).expect("file written");
    std::fs::remove_dir_all(&dir).expect("cleanup");
    assert!(html.starts_with("<!DOCTYPE html>"));
    // One script, the theme's: it sets the colour mode and nothing else.
    assert_eq!(html.matches("<script").count(), 1);
    assert!(html.contains("agoraTheme"));
}

#[test]
fn draw_tabs_writes_the_bar_that_opens_the_pages_beside_it() {
    let dir = scratch("draw-tabs");
    let file = dir.join("index.html");
    let out = agora(&["draw", "--tabs", "-o", file.to_str().expect("utf-8")]);
    assert_eq!(out.status.code(), Some(0));
    let err = String::from_utf8(out.stderr).expect("utf-8");
    assert!(
        err.contains("tabs for stack.html, cube.html and slides.html"),
        "{err}"
    );
    let html = std::fs::read_to_string(&file).expect("file written");
    std::fs::remove_dir_all(&dir).expect("cleanup");
    for file in ["stack.html", "cube.html", "slides.html"] {
        assert!(html.contains(&format!("data-file=\"{file}\"")), "{file}");
    }
    // The bar holds nothing from the scan: it only opens the pages drawn beside it.
    assert_eq!(html, agora_draw::render_tabs());
    let both = agora(&["draw", "--tabs", "--cube"]);
    assert_eq!(both.status.code(), Some(2));
    let err = String::from_utf8(both.stderr).expect("utf-8");
    assert!(err.contains("--tabs draws the bar alone"), "{err}");
}

#[test]
fn draw_to_a_pipe_writes_html_to_stdout() {
    let out = agora(&["draw"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.starts_with(b"<!DOCTYPE html>"));
}

#[test]
fn draw_embeds_a_configured_font_and_warns_about_a_missing_one() {
    let dir = scratch("draw-font");
    let font = dir.join("Made-up.woff2");
    std::fs::write(&font, [1u8, 2, 3, 4]).expect("write font");
    let draw = |font: &Path| {
        let extra = format!(r#","font":{:?}"#, font.to_string_lossy());
        run(&config_with(&dir, &extra), None, &["draw"])
    };
    let with = draw(&font);
    let html = String::from_utf8(with.stdout).expect("utf-8");
    assert!(html.contains("url(data:font/woff2;base64,AQIDBA==)"));
    let without = draw(&dir.join("missing.woff2"));
    std::fs::remove_dir_all(&dir).expect("cleanup");
    assert_eq!(without.status.code(), Some(0));
    let err = String::from_utf8(without.stderr).expect("utf-8");
    assert!(err.contains("warning: cannot use font"), "{err}");
    let html = String::from_utf8(without.stdout).expect("utf-8");
    assert!(!html.contains("@font-face"));
}

#[test]
fn check_json_counts_match_the_findings_and_the_exit_code() {
    let out = agora(&["check", "--json"]);
    let v = agora_model::agora_json::parse_bytes(&out.stdout).expect("valid JSON");
    assert_eq!(v.get("v").and_then(|v| v.as_u64()), Some(1));
    let findings = v
        .get("findings")
        .and_then(|v| v.as_array())
        .expect("findings");
    let level = |l: &str| {
        findings
            .iter()
            .filter(|f| f.get("level").and_then(|v| v.as_str()) == Some(l))
            .count() as u64
    };
    let fail = v.get("fail").and_then(|v| v.as_u64()).expect("fail");
    let warn = v.get("warn").and_then(|v| v.as_u64()).expect("warn");
    assert_eq!(fail, level("fail"));
    assert_eq!(warn, level("warn"));
    assert!(fail > 0, "the fixture lacks floor files, so it fails");
    assert_eq!(out.status.code(), Some(if fail > 0 { 1 } else { 0 }));
}

#[test]
fn check_text_names_the_repository() {
    let out = agora(&["check", "--plain", "fx"]);
    let text = String::from_utf8(out.stdout).expect("utf-8");
    assert!(
        text.starts_with("POLICY house\nCHECK  1 repo\n\nfx\n"),
        "{text}"
    );
    assert!(text.contains("CHECK 7 fail  3 warn"), "{text}");
    assert!(!text.contains('\x1b'));
}

#[test]
fn check_with_an_unknown_repository_exits_two() {
    let out = agora(&["check", "no-such-repo"]);
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8(out.stderr).expect("utf-8");
    assert!(err.contains("Known repositories: fx"), "{err}");
}

#[test]
fn catalogue_lists_the_public_crates() {
    let (_, file) = public_config("cat-public");
    let out = run(&file, None, &["catalogue"]);
    assert!(out.status.success());
    assert!(out.stdout.ends_with(b"\n"));
    let v = agora_model::agora_json::parse_bytes(&out.stdout).expect("valid JSON");
    assert_eq!(v.get("v").and_then(|v| v.as_u64()), Some(1));
    let repos = v.get("repos").and_then(|v| v.as_array()).expect("repos");
    assert_eq!(repos.len(), 1);
    assert_eq!(repos[0].get("name").and_then(|v| v.as_str()), Some("fx"));
    let crates = repos[0]
        .get("crates")
        .and_then(|v| v.as_array())
        .expect("crates");
    let names: Vec<&str> = crates
        .iter()
        .filter_map(|c| c.get("name").and_then(|n| n.as_str()))
        .collect();
    assert_eq!(names, ["alpha", "beta"]);
    let text = String::from_utf8(out.stdout).expect("utf-8");
    assert!(!text.contains("manifest_dir"));
    assert!(!text.contains("/ws"));
}

#[test]
fn catalogue_with_no_public_repository_exits_one() {
    let out = agora(&["catalogue"]);
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8(out.stderr).expect("utf-8");
    assert!(
        err.contains(
            r#"no public repositories: mark one with "public": true in the configuration"#
        ),
        "{err}"
    );
    assert!(out.stdout.is_empty());
}

#[test]
fn catalogue_writes_a_file_with_o() {
    let (dir, file) = public_config("cat-file");
    let target = dir.join("catalogue.json");
    let out = run(
        &file,
        None,
        &["catalogue", "-o", target.to_str().expect("utf-8")],
    );
    assert!(out.status.success());
    assert!(out.stdout.is_empty());
    let bytes = std::fs::read(&target).expect("file written");
    let v = agora_model::agora_json::parse_bytes(&bytes).expect("valid JSON");
    assert_eq!(v.get("v").and_then(|v| v.as_u64()), Some(1));
    let again = run(&file, None, &["catalogue", "--json"]);
    assert_eq!(again.stdout, bytes);
}

#[test]
fn a_closed_pipe_ends_the_command_quietly() {
    use std::process::Stdio;
    // The reader goes away at once, so the write usually fails with a broken pipe.
    // If the output was already written, nothing fails; both ways the command must
    // not panic and must exit 0.
    let mut child = Command::new(env!("CARGO_BIN_EXE_agora"))
        .args(["draw"])
        .env("AGORA_CONFIG", config())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("agora runs");
    drop(child.stdout.take());
    let out = child.wait_with_output().expect("agora ends");
    let err = String::from_utf8(out.stderr).expect("utf-8");
    assert!(!err.contains("panicked"), "{err}");
    assert_eq!(out.status.code(), Some(0), "{err}");
}

#[test]
fn log_lists_entries_as_a_table_and_check_follows_ascii() {
    let state = state_dir("table");
    assert_eq!(agora_in(&state, &["diff"]).status.code(), Some(0));
    let log = agora_in(&state, &["log", "--ascii"]);
    let text = String::from_utf8(log.stdout).expect("utf-8");
    assert!(text.starts_with("LOG\nSEQ  TIME"), "{text}");
    assert!(text.is_ascii() && !text.contains('\x1b'), "{text}");
    let check = agora(&["check", "--ascii", "--width", "60"]);
    let text = String::from_utf8(check.stdout).expect("utf-8");
    assert!(text.is_ascii() && !text.contains('\x1b'), "{text}");
    assert!(text.lines().all(|l| l.chars().count() <= 60), "{text}");
    let _ = std::fs::remove_dir_all(&state);
}

#[test]
fn output_to_a_pipe_has_no_colour() {
    for cmd in [&["map"][..], &["status"], &["check"], &["show", "alpha"]] {
        let out = agora(cmd);
        assert!(!out.stdout.is_empty(), "{cmd:?}");
        assert!(
            !out.stdout.contains(&0x1b),
            "{cmd:?} wrote colour to a pipe"
        );
    }
}

#[test]
fn dupes_json_on_the_fixture_has_version_one() {
    let out = agora(&["dupes", "--json"]);
    assert!(out.status.success());
    let v = agora_model::agora_json::parse_bytes(&out.stdout).expect("valid JSON");
    assert_eq!(v.get("v").and_then(|v| v.as_u64()), Some(1));
    assert!(v.get("twins").and_then(|v| v.as_array()).is_some());
}

#[test]
fn dupes_finds_a_pasted_function_across_two_crates() {
    let dir = scratch("dupes");
    let ws = dir.join("ws");
    let body = |names: [&str; 6]| {
        let [f, a, b, c, d, e] = names;
        format!(
            "pub fn {f}({a}: &[u32], {b}: u32) -> Result<u32, String> {{\n    let mut {c}: u32 = 0;\n    for {d} in {a} {{\n        if *{d} == 0 {{\n            return Err(format!(\"zero at {{}}\", {c}));\n        }}\n        let {e} = {d}.checked_mul({b}).ok_or(\"overflow\".to_string())?;\n        {c} = {c}.checked_add({e}).ok_or(\"overflow\".to_string())?;\n        if {c} > 1000 {{\n            {c} = {c} / 2;\n        }}\n    }}\n    Ok({c})\n}}\n"
        )
    };
    let members = [
        (
            "one",
            body(["total", "items", "rate", "sum", "item", "part"]),
        ),
        (
            "two",
            body(["add_up", "rows", "factor", "acc", "row", "piece"]),
        ),
    ];
    std::fs::create_dir_all(&ws).expect("workspace folder");
    std::fs::write(
        ws.join("Cargo.toml"),
        "[workspace]\nmembers = [\"one\", \"two\"]\nresolver = \"3\"\n",
    )
    .expect("workspace manifest");
    for (name, text) in &members {
        let src = ws.join(name).join("src");
        std::fs::create_dir_all(&src).expect("src folder");
        std::fs::write(
            ws.join(name).join("Cargo.toml"),
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\nlicense = \"MIT\"\n"),
        )
        .expect("crate manifest");
        std::fs::write(src.join("lib.rs"), text).expect("source");
    }
    let file = dir.join("config.json");
    std::fs::write(
        &file,
        format!(
            r#"{{"v":1,"repos":[{{"name":"tw","path":{:?}}}]}}"#,
            ws.to_string_lossy()
        ),
    )
    .expect("config");
    let out = run(&file, None, &["dupes", "--json"]);
    assert!(out.status.success());
    let v = agora_model::agora_json::parse_bytes(&out.stdout).expect("valid JSON");
    let twins = v.get("twins").and_then(|v| v.as_array()).expect("twins");
    assert_eq!(twins.len(), 1);
    golden("dupes.json", &steady(&out.stdout));
    let path = |side: &str| {
        twins[0]
            .get(side)
            .and_then(|p| p.get("path"))
            .and_then(|p| p.as_str())
            .map(String::from)
    };
    assert_eq!(path("a").as_deref(), Some("src/lib.rs"));
    assert_eq!(path("b").as_deref(), Some("src/lib.rs"));
    let text = run(&file, None, &["dupes", "--ascii", "tw"]);
    let text = String::from_utf8(text.stdout).expect("utf-8");
    assert!(text.contains("tw/one"), "{text}");
    assert!(text.contains("src/lib.rs:"), "{text}");
    assert!(text.contains("<->"));
    assert!(text.contains("DUPES 1 pair "), "{text}");
}

#[test]
fn dupes_with_an_unknown_repo_exits_two() {
    let out = agora(&["dupes", "nowhere"]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn draw_public_holds_nothing_from_the_machine() {
    let (_, file) = public_config("draw-public");
    let out = run(&file, None, &["draw", "--public"]);
    assert!(out.status.success());
    let html = String::from_utf8(out.stdout).expect("utf-8");
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains("public crates:"));
    let fixture = std::fs::canonicalize(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../agora-source/tests/fixtures/ws"),
    )
    .expect("fixture exists");
    let full = fixture.to_string_lossy().to_string();
    assert!(!html.contains(&full));
    let last = fixture.file_name().expect("name").to_string_lossy();
    let parent = full.strip_suffix(last.as_ref()).expect("suffix");
    assert!(!html.contains(parent.trim_end_matches('/')));
    assert!(!html.contains("manifest_dir"));
    assert!(!html.contains("/ws"));
    let again = run(&file, None, &["draw", "--public"]);
    assert_eq!(again.stdout, html.as_bytes());
}

#[test]
fn draw_public_writes_a_file_with_o() {
    let (dir, file) = public_config("draw-public-file");
    let target = dir.join("public.html");
    let out = run(
        &file,
        None,
        &["draw", "--public", "-o", target.to_str().expect("utf-8")],
    );
    assert!(out.status.success());
    assert!(out.stdout.is_empty());
    let shown = run(&file, None, &["draw", "--public"]);
    assert_eq!(std::fs::read(&target).expect("file written"), shown.stdout);
}

#[test]
fn draw_public_with_no_public_repository_exits_one() {
    let out = agora(&["draw", "--public"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    let err = String::from_utf8(out.stderr).expect("utf-8");
    assert!(err.contains("no public repositories"), "{err}");
}

#[test]
fn a_flag_out_of_place_names_the_commands_that_take_it() {
    let out = agora(&["status", "--public"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    let err = String::from_utf8(out.stderr).expect("utf-8");
    assert!(
        err.starts_with("agora: --public belongs to the draw, diff and log commands\n"),
        "{err}"
    );
}

#[test]
fn find_lists_a_hit() {
    let out = agora(&["find", "HELLO"]);
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).expect("utf-8");
    assert!(
        text.contains("\nfx\n  fn  hello  alpha  src/lib.rs:4\n"),
        "{text}"
    );
    assert!(text.contains("FOUND 1 item "), "{text}");
}

#[test]
fn find_with_no_hit_exits_one() {
    let out = agora(&["find", "nothing_like_this"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stdout).contains("FOUND 0 items"));
}

#[test]
fn find_without_words_exits_two() {
    assert_eq!(agora(&["find"]).status.code(), Some(2));
}

#[test]
fn find_json_has_version_one() {
    let out = agora(&["find", "--json", "hello"]);
    assert!(out.status.success());
    let v = agora_model::agora_json::parse_bytes(&out.stdout).expect("valid JSON");
    assert_eq!(v.get("v").and_then(|v| v.as_u64()), Some(1));
    let items = v.get("items").and_then(|v| v.as_array()).expect("items");
    assert_eq!(items.len(), 1);
    assert_eq!(
        items[0].get("crate").and_then(|v| v.as_str()),
        Some("alpha")
    );
    assert_eq!(items[0].get("line").and_then(|v| v.as_u64()), Some(4));
}

#[test]
fn catalogue_carries_the_items() {
    let (_, file) = public_config("cat-items");
    let out = run(&file, None, &["catalogue"]);
    let text = String::from_utf8(out.stdout).expect("utf-8");
    assert!(
        text.contains(r#""items":[{"kind":"fn","name":"hello","path":"src/lib.rs"}]"#),
        "{text}"
    );
}

#[test]
fn every_json_shape_has_a_golden_file() {
    let dir = scratch("json-shapes");
    let state = dir.join("state");
    let _ = std::fs::remove_dir_all(&state);
    // One format with both ends and one with no reader, so map, show and check pin both.
    let formats = r#","formats":[{"id":"greeting","name":"Greeting text","v":1,"writers":["fx/alpha"],"readers":["fx/beta"]},{"id":"draft","name":"Draft note","v":1,"writers":["fx/alpha"]}]"#;
    let config = config_with(&dir, formats);
    let shapes: [(&str, &[&str]); 8] = [
        ("status.json", &["status", "--json"]),
        ("map.json", &["map", "--json"]),
        ("show.json", &["show", "--json", "alpha", "greeting"]),
        ("check.json", &["check", "--json"]),
        ("find.json", &["find", "--json", "hello"]),
        ("diff.json", &["diff", "--json"]),
        ("log.json", &["log", "--json"]),
        ("log_verify.json", &["log", "--json", "--verify"]),
    ];
    for (name, args) in shapes {
        let out = run(&config, Some(&state), args);
        assert!(
            out.status.code().is_some_and(|c| c <= 1),
            "{name}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let v = agora_model::agora_json::parse_bytes(&out.stdout).expect("valid JSON");
        assert_eq!(
            v.get("v").and_then(|v| v.as_u64()),
            Some(1),
            "{name} lacks v"
        );
        let text = steady(&out.stdout);
        golden(name, &text);
    }
    let public = dir.join("public");
    std::fs::create_dir_all(&public).expect("dir");
    let config = config_with(&public, formats);
    let text = std::fs::read_to_string(&config).expect("config");
    std::fs::write(
        &config,
        text.replacen("\"path\"", "\"public\":true,\"path\"", 1),
    )
    .expect("public config");
    let out = run(&config, Some(&state), &["catalogue"]);
    assert!(out.status.success());
    golden("catalogue.json", &steady(&out.stdout));
    for args in [&["--json"][..], &["draw", "--json"]] {
        assert_eq!(run(&config, Some(&state), args).status.code(), Some(2));
    }
}

#[test]
fn draft_view_lists_the_crates_and_names_the_drawing() {
    let out = agora(&["draft", "view", "floors=0-1"]);
    assert_eq!(out.status.code(), Some(0), "{:?}", out);
    let text = String::from_utf8(out.stdout).expect("utf-8");
    assert!(text.starts_with("view: floors=0-1"), "{text}");
    assert!(text.contains("L0 alpha"), "{text}");
    assert!(!text.contains("beta"), "beta has no floor: {text}");
    assert!(text.contains("\ncut: nothing\n"), "{text}");
    assert!(
        text.contains("draw: agora draw --cube --view \"floors=0-1\""),
        "{text}"
    );
}

#[test]
fn a_draft_refuses_an_unknown_key_a_small_budget_and_a_wrong_shape() {
    let out = agora(&["draft", "view", "colr=repo"]);
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8(out.stderr).expect("utf-8");
    assert!(err.contains("unknown key colr"), "{err}");
    let out = agora(&["draft", "view", "--tokens", "3"]);
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8(out.stderr).expect("utf-8");
    assert!(err.contains("needs at least"), "{err}");
    for (args, says) in [
        (
            &["draft", "view", "--json"][..],
            "draft view has no JSON shape",
        ),
        (&["draft", "impact"], "draft impact takes one crate"),
        (&["draft", "nothing"], "draft holds four drafts"),
        (&["draft", "sweep"], "draft sweep takes one rule"),
        (&["draft", "sweep", "nope"], "no rule named nope"),
        (
            &["draft", "sweep", "ci-pins", "nope"],
            "no repository named nope",
        ),
        (
            &["draft", "practice", "--json"],
            "draft practice takes repository",
        ),
        (&["draft", "practice", "nope"], "no repository named nope"),
    ] {
        let out = agora(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(
            text(&out.stderr).starts_with(&format!("agora: {says}")),
            "{args:?}"
        );
    }
}

#[test]
fn practice_health_and_sweep_pin_their_reports() {
    let help = text(&agora(&["help"]).stdout);
    assert!(help.contains("practice [--json] [REPO...]"));
    assert!(help.contains("sweep RULE [REPO...]"));
    for (name, args) in [
        ("practice.txt", &["practice", "fx"][..]),
        ("health.txt", &["health", "fx"][..]),
        ("health.json", &["health", "--json"][..]),
        ("practice.json", &["practice", "--json"][..]),
        ("sweep.txt", &["sweep", "ci-pins", "fx"][..]),
    ] {
        let out = agora(args);
        assert!(out.status.success(), "{out:?}");
        golden(name, &text(&out.stdout));
    }
    let fix = agora(&["sweep", "dev-debug"]);
    assert!(fix.status.success());
    assert!(text(&fix.stdout).contains("Done when `agora practice fx` says dev-debug ok"));
    for args in [
        &["practice", "--public"][..],
        &["health", "absent"],
        &["practice", "absent"],
        &["sweep"],
        &["sweep", "unknown"],
        &["sweep", "file-size", "absent"],
        &["sweep", "file-size", "--json"],
    ] {
        let out = agora(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty());
    }
}

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .status()
        .expect("git runs")
        .success();
    assert!(ok, "git {args:?} failed");
}

/// The contract of E34: a change that edits one test and one golden, beside code, a new
/// test and a new golden, prints those two and nothing else.
#[test]
fn touched_prints_the_one_test_and_the_one_golden_a_change_edits() {
    let dir = scratch("touched");
    let repo = dir.join("repo");
    let _ = std::fs::remove_dir_all(&repo);
    std::fs::create_dir_all(repo.join("src")).expect("repo folder");
    std::fs::create_dir_all(repo.join("tests/golden")).expect("golden folder");
    let src = "pub fn run() -> u8 { 1 }\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn runs() {\n        assert_eq!(super::run(), 1);\n    }\n}\n";
    std::fs::write(repo.join("src/lib.rs"), src).expect("source");
    std::fs::write(repo.join("tests/golden/run.txt"), "1\n").expect("golden");
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-q", "-m", "base"]);
    let changed = src
        .replace("u8 { 1 }", "u8 { 2 }")
        .replace("run(), 1)", "run(), 2)")
        .replace("    }\n}\n", "    }\n    #[test]\n    fn new_one() {}\n}\n");
    std::fs::write(repo.join("src/lib.rs"), changed).expect("change");
    std::fs::write(repo.join("tests/golden/run.txt"), "2\n").expect("golden");
    std::fs::write(repo.join("tests/golden/new.txt"), "new\n").expect("new golden");
    let config = config_of(&dir, &[("rp", &repo, false)]);

    let out = run(&config, None, &["touched"]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        text(&out.stdout),
        "touched since HEAD in rp: 1 test, 1 golden\n\
         \x20 edited   test    src/lib.rs            tests::runs\n\
         \x20 edited   golden  tests/golden/run.txt\n"
    );
    git(&repo, &["commit", "-q", "-am", "change"]);
    let since = run(&config, None, &["touched", "rp", "--base", "HEAD~1"]);
    assert_eq!(
        text(&since.stdout),
        text(&out.stdout).replace("HEAD", "HEAD~1")
    );
    let now = run(&config, None, &["touched"]);
    assert_eq!(text(&now.stdout), "touched since HEAD in rp: nothing\n");

    let unknown = run(&config, None, &["touched", "absent"]);
    assert_eq!(unknown.status.code(), Some(2), "{unknown:?}");
    let bad = run(&config, None, &["touched", "--base", "no-such-commit"]);
    assert_eq!(bad.status.code(), Some(1), "{bad:?}");
    assert!(text(&bad.stderr).contains("no-such-commit is not a commit"));
    std::fs::remove_dir_all(&dir).expect("cleanup");
}

/// The contracts of E35 and E36. A stand-in `gh` serves one green push made today, and a
/// granted session folder holds two checks: today's, and yesterday's, a day without CI. Each
/// day shows its row; the days with neither show nothing.
#[cfg(unix)]
#[test]
fn speed_shows_todays_checks_and_ci_and_no_row_for_a_day_with_neither() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("speed");
    let repo = dir.join("repo");
    std::fs::create_dir_all(repo.join(".github/workflows")).expect("workflow folder");
    let repo = repo.canonicalize().expect("repo");
    std::fs::write(
        repo.join(".github/workflows/ci.yml"),
        "name: check\non:\n  push:\njobs:\n      - run: cargo test --locked\n",
    )
    .expect("workflow");
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).expect("bin folder");
    let asked = dir.join("asked.txt");
    let script = format!(
        "#!/bin/sh\necho \"$@\" > {asked:?}\nd=$(date -u +%Y-%m-%d)\n\
         printf '[{{\"workflowName\":\"check\",\"event\":\"push\",\"status\":\"completed\",\
         \"conclusion\":\"success\",\"createdAt\":\"%sT00:00:00Z\",\
         \"startedAt\":\"%sT00:00:05Z\",\"updatedAt\":\"%sT00:01:40Z\"}}]' \"$d\" \"$d\" \"$d\"\n"
    );
    std::fs::write(bin.join("gh"), script).expect("stand-in gh");
    std::fs::set_permissions(bin.join("gh"), std::fs::Permissions::from_mode(0o755))
        .expect("executable");

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("after 1970")
        .as_secs();
    let day = |secs: u64| agora_model::rfc3339(secs)[..10].to_string();
    let (today, yesterday) = (day(now), day(now - 86_400));
    let record = |kind: &str, at: String, block: String| {
        format!(
            r#"{{"type":"{kind}","sessionId":"s","cwd":{:?},"timestamp":"{at}","message":{{"content":[{block}]}}}}"#,
            repo.to_string_lossy()
        )
    };
    let call = |id: &str, at: String| {
        let block = format!(
            r#"{{"type":"tool_use","id":"{id}","name":"Bash","input":{{"command":"cargo clippy && cargo test"}}}}"#
        );
        record("assistant", at, block)
    };
    let result = |id: &str, at: String| {
        let block = format!(r#"{{"type":"tool_result","tool_use_id":"{id}","content":"ok"}}"#);
        record("user", at, block)
    };
    let records = dir.join("records");
    std::fs::create_dir_all(records.join("p")).expect("records folder");
    let records = records.canonicalize().expect("records");
    let lines = [
        call("a", format!("{today}T00:00:10Z")),
        result("a", format!("{today}T00:03:17Z")),
        call("b", format!("{yesterday}T12:00:00Z")),
        result("b", format!("{yesterday}T12:00:41Z")),
    ];
    std::fs::write(records.join("p/s.jsonl"), lines.join("\n")).expect("records");
    let config = dir.join("config.json");
    std::fs::write(
        &config,
        format!(
            r#"{{"v":1,"repos":[{{"name":"rp","path":{:?}}}],"sessions":[{:?}]}}"#,
            repo.to_string_lossy(),
            records.to_string_lossy()
        ),
    )
    .expect("config");
    let (granted, empty) = (dir.join("granted"), dir.join("empty"));
    grant(&granted, &records);
    let speed = |path: &str, state: &Path, args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_agora"))
            .arg("speed")
            .args(args)
            .env("AGORA_CONFIG", &config)
            .env("AGORA_STATE", state)
            .env("PATH", path)
            .output()
            .expect("agora runs")
    };

    let out = speed(&format!("{}:/bin:/usr/bin", bin.display()), &granted, &[]);
    assert!(out.status.success(), "{out:?}");
    let lines: Vec<String> = text(&out.stdout).lines().map(String::from).collect();
    assert_eq!(
        lines[..5],
        [
            "SPEED  1 repository, the last 7 days in UTC".to_string(),
            "rp · test workflow check".into(),
            "  DAY           CHECK  GREEN  RED  CI MIN  TO GREEN".into(),
            format!("  {today}   3m 07s      1    0       2  1m 40s"),
            format!("  {yesterday}   0m 41s      0    0       0  -"),
        ]
    );
    assert_eq!(lines.len(), 7, "two days, then the legend: {lines:?}");
    let asked = std::fs::read_to_string(&asked).expect("gh was asked");
    assert!(
        asked.starts_with("run list --limit 1000 --created >="),
        "{asked}"
    );

    // An empty folder as PATH hides gh wherever the machine keeps it.
    let nothing = dir.join("nothing");
    std::fs::create_dir_all(&nothing).expect("empty folder");
    let nothing = nothing.to_string_lossy().into_owned();
    let none = speed(&nothing, &empty, &["rp"]);
    assert_eq!(none.status.code(), Some(1), "{none:?}");
    let none = text(&none.stdout);
    assert!(none.contains("check: no granted session folder"), "{none}");
    assert!(
        none.contains("rp · cannot read CI: could not run gh"),
        "{none}"
    );
    let unknown = speed(&nothing, &empty, &["absent"]);
    assert_eq!(unknown.status.code(), Some(2), "{unknown:?}");
    std::fs::remove_dir_all(&dir).expect("cleanup");
}
