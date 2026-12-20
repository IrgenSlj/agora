//! Runs the real binary against the fixture workspace.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

/// A folder of its own for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("agora-cli-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

/// Writes a configuration for the fixture workspace into `dir`; `extra` adds members.
fn config_with(dir: &Path, extra: &str) -> PathBuf {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../agora-source/tests/fixtures/ws");
    let fixture = std::fs::canonicalize(fixture).expect("fixture exists");
    let file = dir.join("config.json");
    let text = format!(
        r#"{{"v":1,"repos":[{{"name":"fx","path":{:?}}}]{extra}}}"#,
        fixture.to_string_lossy()
    );
    std::fs::write(&file, text).expect("write config");
    file
}

/// The plain configuration, written once for every test.
fn config() -> &'static Path {
    static FILE: OnceLock<PathBuf> = OnceLock::new();
    FILE.get_or_init(|| config_with(&scratch("test"), ""))
}

/// Runs agora with a configuration and, if given, a state folder.
fn run(config: &Path, state: Option<&Path>, args: &[&str]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_agora"));
    cmd.args(args).env("AGORA_CONFIG", config);
    if let Some(state) = state {
        cmd.env("AGORA_STATE", state);
    }
    cmd.output().expect("agora runs")
}

fn agora(args: &[&str]) -> Output {
    run(config(), None, args)
}

#[test]
fn draft_practice_reads_the_fixture_files() {
    let out = agora(&["draft", "practice"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let want = "\
PRACTICE  1 repository, 8 rules
fx
  fix      dev-debug    full debug info: add debug = \"line-tables-only\" under [profile.dev]
  ok       toolchain    rust-toolchain.toml
  ok       test-files   0 in all; none above 3 in one crate
  unknown  quiet-check  no AGENTS.md
  unknown  rules-size   no AGENTS.md
  ok       file-size    5 read; none over 1000 lines or 40 KiB
  ok       ci-cancel    no workflow runs on a push
  ok       ci-pins      no actions used
fix 1 · unknown 2 · ok 5
";
    assert!(text(&out.stdout).starts_with(want), "{}", text(&out.stdout));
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

fn state_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("agora-cli-state-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn agora_in(state: &Path, args: &[&str]) -> Output {
    run(config(), Some(state), args)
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
    assert!(!html.contains("<script"));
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

/// The fixture configuration with the repository marked public, in a folder of its own.
fn public_config(name: &str) -> (PathBuf, PathBuf) {
    let dir = scratch(name);
    let plain = config_with(&dir, "");
    let text = std::fs::read_to_string(&plain)
        .expect("read config")
        .replace(r#""name":"fx","#, r#""name":"fx","public":true,"#);
    assert!(text.contains(r#""public":true"#));
    std::fs::write(&plain, text).expect("write config");
    (dir, plain)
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

/// Puts `dir` for each quoted `"MARK"` or `"MARK/a/b"`, joining the rest part by part: a
/// Windows path from `canonicalize` does not take `/` as a separator.
fn place(text: &str, mark: &str, dir: &Path) -> String {
    let open = format!("\"{mark}");
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(&open) {
        out.push_str(&rest[..at]);
        let tail = &rest[at + open.len()..];
        let end = tail.find('"').expect("closing quote");
        let path = tail[..end]
            .split('/')
            .filter(|p| !p.is_empty())
            .fold(dir.to_path_buf(), |p, part| p.join(part));
        out.push_str(&format!("{:?}", path.to_string_lossy()));
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    out
}

/// Copies the sample session folder into `dir`, placing its sessions in the fixture repository.
fn session_fixture(dir: &Path) -> PathBuf {
    let repo = std::fs::canonicalize(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../agora-source/tests/fixtures/ws"),
    )
    .expect("fixture exists");
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sessions");
    let out = dir.join("records");
    for rel in [
        "proj-a/s1.jsonl",
        "proj-a/s1/subagents/agent-h1.jsonl",
        "proj-a/s2.jsonl",
        "proj-b/s3.jsonl",
    ] {
        let text = std::fs::read_to_string(src.join(rel)).expect("fixture file");
        let text = place(&text, "@REPO@", &repo);
        let text = place(&text, "@SUB@", &repo.join("src"));
        let to = out.join(rel);
        std::fs::create_dir_all(to.parent().expect("parent")).expect("dir");
        std::fs::write(to, text).expect("write");
    }
    out
}

/// A scratch folder with session records, a configuration naming them and an empty state.
fn sessions_setup(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let dir = scratch(name);
    let records = session_fixture(&dir).canonicalize().unwrap();
    let config = config_with(
        &dir,
        &format!(r#","sessions":[{:?}]"#, records.to_string_lossy()),
    );
    let state = dir.join("state");
    let _ = std::fs::remove_dir_all(&state);
    (records, config, state)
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

const MARKERS: [&str; 5] = [
    "PROMPT-MARKER",
    "REPLY-MARKER",
    "COMMAND-MARKER",
    "FILE-MARKER",
    "TITLE-MARKER",
];

#[test]
fn sessions_without_a_terminal_or_allow_read_nothing() {
    let (records, config, state) = sessions_setup("sessions-refuse");
    let out = run(&config, Some(&state), &["sessions"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains(&*records.to_string_lossy()), "{err}");
    assert!(err.contains("nothing read"), "{err}");
    assert!(err.contains("4 record files"), "{err}");
    assert!(!state.join("sessions-grants.json").exists());
}

#[test]
fn sessions_table_and_json_hold_names_and_counts_only() {
    let (records, config, state) = sessions_setup("sessions-golden");
    let allow = records.to_string_lossy().into_owned();
    let table = run(
        &config,
        Some(&state),
        &["sessions", "--waits", "--allow", &allow],
    );
    let json = run(
        &config,
        Some(&state),
        &["sessions", "--json", "--waits", "--allow", &allow],
    );
    assert!(table.status.success() && json.status.success());
    let table_text = String::from_utf8_lossy(&table.stdout).into_owned();
    let json_text = String::from_utf8_lossy(&json.stdout).into_owned();
    golden("sessions.txt", &table_text);
    golden("sessions.json", &json_text);
    for out in [&table, &json] {
        for text in [&out.stdout, &out.stderr] {
            let text = String::from_utf8_lossy(text);
            for m in MARKERS {
                assert!(!text.contains(m), "{m} leaked: {text}");
            }
        }
    }
    assert!(
        !state.join("sessions-grants.json").exists(),
        "--allow stores nothing"
    );
}

#[test]
fn a_stored_grant_reads_and_forget_takes_it_back() {
    let (records, config, state) = sessions_setup("sessions-forget");
    grant(&state, &records);
    let grants = state.join("sessions-grants.json");
    assert!(run(&config, Some(&state), &["sessions"]).status.success());
    let out = run(&config, Some(&state), &["sessions", "forget"]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("agora: forgot "));
    let left = std::fs::read_to_string(&grants).expect("grants");
    assert!(!left.contains("records"), "{left}");
    assert_eq!(
        run(&config, Some(&state), &["sessions"]).status.code(),
        Some(1)
    );
}

#[test]
fn sessions_allow_must_name_a_configured_folder() {
    let (_, config, state) = sessions_setup("sessions-allow");
    let out = run(
        &config,
        Some(&state),
        &["sessions", "--allow", "/not/configured"],
    );
    assert_eq!(out.status.code(), Some(2));
}

/// Writes a stored grant for `records` into `state`.
fn grant(state: &Path, records: &Path) {
    std::fs::create_dir_all(state).expect("state");
    std::fs::write(
        state.join("sessions-grants.json"),
        format!(
            r#"{{"v":1,"grants":[{{"folder":{:?},"granted":"2026-12-16T00:00:00Z"}}]}}"#,
            records.to_string_lossy()
        ),
    )
    .expect("grants");
}

#[test]
fn spend_shows_reads_per_crate_from_a_granted_folder() {
    let (records, config, state) = sessions_setup("spend-show");
    grant(&state, &records);
    let out = run(&config, Some(&state), &["show", "alpha", "beta", "--spend"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("SPEND    3 reads, 0 edits in 1 session"),
        "{text}"
    );
    assert!(text.contains("SPEND    no reads or edits"), "{text}");
    for m in MARKERS {
        assert!(!text.contains(m), "{m} leaked: {text}");
    }
    let page = scratch("spend-show").join("page.html");
    let out = run(
        &config,
        Some(&state),
        &["draw", "--spend", "-o", &page.to_string_lossy()],
    );
    assert!(out.status.success());
    let html = std::fs::read_to_string(&page).expect("page");
    assert!(html.contains("3 reads, 0 edits in 1 session"));
    let plain = run(&config, Some(&state), &["show", "alpha"]);
    assert!(!String::from_utf8_lossy(&plain.stdout).contains("SPEND"));
}

#[test]
fn spend_needs_a_grant_and_stays_private() {
    let (_, config, state) = sessions_setup("spend-refuse");
    let out = run(&config, Some(&state), &["show", "alpha", "--spend"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("agora sessions"));
    let out = run(&config, Some(&state), &["draw", "--public", "--spend"]);
    assert_eq!(out.status.code(), Some(2));
    for cmd in ["diff", "map", "catalogue"] {
        let out = run(&config, Some(&state), &[cmd, "--spend"]);
        assert_eq!(out.status.code(), Some(2), "{cmd} takes no --spend");
    }
}

#[test]
fn diff_public_logs_the_catalogue_only_in_a_log_of_its_own() {
    let dir = scratch("diff-public");
    let state = dir.join("state");
    let _ = std::fs::remove_dir_all(&state);
    let plain = run(config(), Some(&state), &["diff", "--public"]);
    assert_eq!(plain.status.code(), Some(1), "no public repository");
    let config = config_with(&dir, "");
    let text = std::fs::read_to_string(&config).expect("config");
    std::fs::write(
        &config,
        text.replacen("\"path\"", "\"public\":true,\"path\"", 1),
    )
    .expect("public config");
    let first = run(&config, Some(&state), &["diff", "--public", "--json"]);
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let first = String::from_utf8_lossy(&first.stdout);
    assert!(first.contains("\"seq\": 1"), "{first}");
    assert!(first.contains("catalogue.item"), "{first}");
    let again = run(&config, Some(&state), &["diff", "--public", "--json"]);
    assert!(String::from_utf8_lossy(&again.stdout).contains("\"seq\": null"));
    let log = std::fs::read_to_string(state.join("public-log.jsonl")).expect("public log");
    assert_eq!(log.lines().count(), 1);
    for hidden in ["fixtures", "git.", "manifest_dir", "\"line\""] {
        assert!(!log.contains(hidden), "{hidden} leaked");
    }
    assert!(
        !state.join("log.jsonl").exists(),
        "the private log is untouched"
    );
    let verify = run(&config, Some(&state), &["log", "--public", "--verify"]);
    assert_eq!(
        String::from_utf8_lossy(&verify.stdout),
        "chain ok: 1 entry\n"
    );
    let wrong = run(&config, Some(&state), &["map", "--public"]);
    assert_eq!(wrong.status.code(), Some(2));
}

/// Makes JSON output machine-free: values that change with the clock, the head or the folder
/// become `"<varies>"`, so a golden file pins the shape and the stable values.
fn steady(bytes: &[u8]) -> String {
    use agora_model::agora_json::{self, Object, Value};
    const VARIES: [&str; 10] = [
        "branch",
        "head",
        "changes",
        "dirty",
        "revision",
        "unpushed",
        "last_commit",
        "at",
        "time",
        "hash",
    ];
    fn walk(v: &Value, varies_here: bool) -> Value {
        match v {
            Value::Object(o) => {
                let git_fact = o
                    .get("key")
                    .and_then(Value::as_str)
                    .is_some_and(|k| k.starts_with("git."));
                let mut out = Object::new();
                for (k, v) in o.iter() {
                    let varies = VARIES.contains(&k.as_str())
                        || (git_fact && k == "value")
                        || (k == "prev" && v.as_str().is_some_and(|p| !p.is_empty()));
                    out.insert(k.clone(), walk(v, varies));
                }
                Value::Object(out)
            }
            Value::Array(a) => Value::Array(a.iter().map(|v| walk(v, varies_here)).collect()),
            _ if varies_here && !v.is_null() => Value::from("<varies>"),
            _ => v.clone(),
        }
    }
    let v = agora_json::parse_bytes(bytes).expect("valid JSON");
    let mut text = agora_json::to_string_pretty(&walk(&v, false));
    text.push('\n');
    text
}

#[test]
fn every_json_shape_has_a_golden_file() {
    let dir = scratch("json-shapes");
    let state = dir.join("state");
    let _ = std::fs::remove_dir_all(&state);
    let config = config_with(&dir, "");
    let shapes: [(&str, &[&str]); 8] = [
        ("status.json", &["status", "--json"]),
        ("map.json", &["map", "--json"]),
        ("show.json", &["show", "--json", "alpha"]),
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
    let config = config_with(&public, "");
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
        text.contains("draw (planned): agora draw --cube --view \"floors=0-1\""),
        "{text}"
    );
}

/// Three repositories: `kit` (core, and extra on core), `kit-old` (core) with the same Git
/// origin, and `app`: one uses core by path, renamed and optional, and again to build;
/// two uses extra; three asks for core by Git at an old commit, which both checkouts could
/// answer.
fn impact_fixture(name: &str) -> (PathBuf, PathBuf) {
    let dir = scratch(&format!("impact-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    let package = |repo: &str, krate: &str, deps: &str| {
        let root = dir.join(repo).join(krate);
        std::fs::create_dir_all(root.join("src")).expect("crate folder");
        let manifest = format!(
            "[package]\nname = \"{krate}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n{deps}"
        );
        std::fs::write(root.join("Cargo.toml"), manifest).expect("manifest");
        std::fs::write(root.join("src/lib.rs"), "pub fn f() {}\n").expect("source");
    };
    let members = |repo: &str, list: &str| {
        let text = format!("[workspace]\nmembers = [{list}]\nresolver = \"3\"\n");
        std::fs::write(dir.join(repo).join("Cargo.toml"), text).expect("workspace");
    };
    package("kit", "core", "");
    package(
        "kit",
        "extra",
        "[dependencies]\ncore = { path = \"../core\" }\n",
    );
    members("kit", r#""core", "extra""#);
    package("kit-old", "core", "");
    members("kit-old", r#""core""#);
    package(
        "app",
        "one",
        "[dependencies]\nkcore = { package = \"core\", path = \"../../kit/core\", optional = true }\n\
         [build-dependencies]\ncore = { path = \"../../kit/core\" }\n",
    );
    package(
        "app",
        "two",
        "[dependencies]\nextra = { path = \"../../kit/extra\" }\n",
    );
    package(
        "app",
        "three",
        "[dependencies]\ncore = { git = \"https://example.invalid/team/kit\", rev = \"0ld\" }\n",
    );
    members("app", r#""one", "two", "three""#);
    for repo in ["kit", "kit-old"] {
        for args in [
            &["init", "-q"][..],
            &[
                "remote",
                "add",
                "origin",
                "https://example.invalid/team/kit.git",
            ],
        ] {
            let done = Command::new("git")
                .args(args)
                .current_dir(dir.join(repo))
                .status();
            assert!(done.expect("git runs").success(), "git {args:?}");
        }
    }
    let [kit, old, app] = ["kit", "kit-old", "app"].map(|r| dir.join(r));
    let config = config_of(
        &dir,
        &[
            ("kit", kit.as_path(), false),
            ("kit-old", old.as_path(), false),
            ("app", app.as_path(), false),
        ],
    );
    (config, dir)
}

#[test]
fn impact_explains_each_user_and_keeps_the_ambiguous_one() {
    let (config, dir) = impact_fixture("users");
    let out = run(
        &config,
        Some(&dir.join("state")),
        &["draft", "impact", "kit/core"],
    );
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let want = "\
IMPACT  kit/core
users    3: 2 direct, 1 through others
  app/one    path · optional · as kcore; path · build
  kit/extra  path
  app/two    via kit/extra
maybe    1
  app/three  git example.invalid/team/kit rev=0ld · its origin has 2 checkouts: kit, kit-old
read     3 of 3 repositories
run      app: cargo test -p one -p three -p two
         kit: cargo test -p core -p extra
";
    assert_eq!(text(&out.stdout), want);

    let out = run(&config, None, &["draft", "impact", "--json", "kit/core"]);
    let v = agora_model::agora_json::parse_bytes(&out.stdout).expect("valid JSON");
    assert_eq!(v.get("answer").and_then(|a| a.as_str()), Some("users"));
    let users = v.get("users").and_then(|u| u.as_array()).expect("users");
    let evidence = users[0]
        .get("evidence")
        .and_then(|e| e.as_array())
        .expect("evidence");
    assert_eq!(
        evidence[0].get("from").and_then(|f| f.as_str()),
        Some("path")
    );
    assert!(
        !text(&out.stdout).contains(&*dir.to_string_lossy()),
        "no folders in JSON"
    );

    let out = run(&config, None, &["draft", "impact", "core"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out.stderr).contains("core names 2 crates (kit/core, kit-old/core)"));
}

#[test]
fn impact_finds_a_removed_crate_in_the_log_and_says_unknown_when_a_repository_is_unread() {
    let (config, dir) = impact_fixture("gone");
    let state = dir.join("state");
    assert!(run(&config, Some(&state), &["diff"]).status.success());
    std::fs::write(
        dir.join("kit/Cargo.toml"),
        "[workspace]\nmembers = [\"core\"]\nresolver = \"3\"\n",
    )
    .expect("workspace");
    std::fs::write(dir.join("app/Cargo.toml"), "[workspace").expect("broken manifest");
    let out = run(&config, Some(&state), &["draft", "impact", "kit/extra"]);
    let got = text(&out.stdout);
    assert!(
        got.starts_with("IMPACT  kit/extra  gone from the map; users as of entry 1\n"),
        "{got}"
    );
    assert!(got.contains("\n  app/two  path\n"), "{got}");
    assert!(
        got.contains("read     2 of 3 repositories; unread: app\n"),
        "{got}"
    );

    let out = run(&config, Some(&state), &["draft", "impact", "kit-old/core"]);
    assert!(text(&out.stdout).contains("users    unknown: app could not be read\n"));
    let out = run(
        &config,
        Some(&state),
        &["draft", "impact", "--json", "kit-old/core"],
    );
    let v = agora_model::agora_json::parse_bytes(&out.stdout).expect("valid JSON");
    assert_eq!(v.get("answer").and_then(|a| a.as_str()), Some("unknown"));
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
        (&["draft", "nothing"], "draft holds three drafts"),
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

/// A one-crate workspace with one public function, at `dir/folder`.
fn workspace(dir: &Path, folder: &str, krate: &str, item: &str) -> PathBuf {
    let root = dir.join(folder);
    std::fs::create_dir_all(root.join("src")).expect("workspace folder");
    std::fs::write(
        root.join("Cargo.toml"),
        format!("[package]\nname = \"{krate}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"),
    )
    .expect("manifest");
    std::fs::write(
        root.join("Cargo.lock"),
        format!("version = 4\n\n[[package]]\nname = \"{krate}\"\nversion = \"0.1.0\"\n"),
    )
    .expect("lock file");
    std::fs::write(
        root.join("src/lib.rs"),
        format!("//! A crate.\npub fn {item}() {{}}\n"),
    )
    .expect("source");
    root
}

/// Writes a configuration that maps each `(name, path, public)`.
fn config_of(dir: &Path, repos: &[(&str, &Path, bool)]) -> PathBuf {
    let entries: Vec<String> = repos
        .iter()
        .map(|(name, path, public)| {
            let path = path.to_string_lossy();
            format!(r#"{{"name":"{name}","path":{path:?},"public":{public}}}"#)
        })
        .collect();
    let file = dir.join("config.json");
    let text = format!(r#"{{"v":1,"repos":[{}]}}"#, entries.join(","));
    std::fs::write(&file, text).expect("write config");
    file
}

/// The commands whose output may be published.
const PUBLIC: [&[&str]; 3] = [
    &["catalogue"],
    &["draw", "--public"],
    &["diff", "--public", "--json"],
];

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn a_repeated_repository_name_is_refused_before_anything_is_written() {
    let dir = scratch("same-name");
    let open = workspace(&dir, "open", "shown", "shown_item");
    let closed = workspace(&dir, "closed", "hidden", "hidden_item");
    let state = dir.join("state");
    for repos in [
        [("x", open.as_path(), true), ("x", closed.as_path(), false)],
        [("x", closed.as_path(), false), ("x", open.as_path(), true)],
    ] {
        let config = config_of(&dir, &repos);
        for args in PUBLIC {
            let out = run(&config, Some(&state), args);
            assert_eq!(out.status.code(), Some(1), "{args:?}");
            assert!(out.stdout.is_empty(), "{args:?}");
            let err = text(&out.stderr);
            assert!(err.contains("repos[1].name: repos[0] is already named x"));
        }
    }
    assert!(!state.exists());
}

#[test]
fn a_private_repository_with_a_longer_name_stays_out_of_public_output() {
    let dir = scratch("longer-name");
    let open = workspace(&dir, "open", "shared", "shown_item");
    let closed = workspace(&dir, "closed", "shared", "hidden_item");
    let config = config_of(&dir, &[("ex/in", &closed, false), ("ex", &open, true)]);
    for args in PUBLIC {
        let out = run(&config, Some(&dir.join("state")), args);
        assert!(out.status.success(), "{args:?}: {}", text(&out.stderr));
        let shown = text(&out.stdout);
        assert!(
            shown.contains("shown_item") || args[0] == "draw",
            "{args:?}"
        );
        assert!(shown.contains("shared"), "{args:?}");
        for hidden in ["hidden_item", "ex/in", "in/shared"] {
            assert!(!shown.contains(hidden), "{args:?} leaked {hidden}");
        }
    }
    let map = text(&run(&config, None, &["map", "--json"]).stdout);
    for id in ["crate:ex/shared", "crate:ex/in/shared"] {
        assert!(map.contains(&format!("\"id\": \"{id}\"")), "{id}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Runs a command over a scan that is not complete and returns what it said.
fn refused(config: &Path, state: &Path, args: &[&str]) -> String {
    let out = run(config, Some(state), args);
    let err = text(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{args:?}: {err}");
    assert!(out.stdout.is_empty(), "{args:?}: {}", text(&out.stdout));
    assert!(err.contains("the scan is not complete"), "{args:?}: {err}");
    err
}

#[test]
fn a_scan_that_is_not_complete_never_reaches_a_log() {
    let modes: [(&str, &[&str]); 2] = [
        ("log.jsonl", &["diff", "--json"]),
        ("public-log.jsonl", &["diff", "--public", "--json"]),
    ];
    for (file, args) in modes {
        let dir = scratch(&format!("incomplete-{file}"));
        let (one, two) = (
            workspace(&dir, "one", "first", "first_item"),
            workspace(&dir, "two", "second", "second_item"),
        );
        let state = dir.join("state");
        let log = || std::fs::read(state.join(file)).expect("log");
        let config = config_of(&dir, &[("r1", &one, true), ("r2", &two, true)]);
        assert!(run(&config, Some(&state), args).status.success());
        let seeded = log();

        let manifest = one.join("Cargo.toml");
        let good = std::fs::read_to_string(&manifest).expect("manifest");
        std::fs::write(&manifest, "[package\n").expect("break it");
        let err = refused(&config, &state, args);
        assert!(err.contains("cargo could not read r1"), "{err}");
        assert_eq!(log(), seeded);
        std::fs::write(&manifest, &good).expect("restore");

        std::fs::rename(&one, dir.join("away")).expect("move away");
        let err = refused(&config, &state, args);
        assert!(err.contains("cannot read r1"), "{err}");
        assert_eq!(log(), seeded);
        std::fs::rename(dir.join("away"), &one).expect("move back");

        let same = run(&config, Some(&state), args);
        assert!(text(&same.stdout).contains("\"seq\": null"));
        assert_eq!(log(), seeded);

        std::fs::write(one.join("src/lib.rs"), "pub fn renamed_item() {}\n").expect("edit");
        assert!(run(&config, Some(&state), args).status.success());
        let edited = text(&log());
        assert_eq!(edited.lines().count(), 2);
        assert!(edited.contains("renamed_item"));

        let fewer = config_of(&dir, &[("r1", &one, true)]);
        assert!(run(&fewer, Some(&state), args).status.success());
        let last = text(&log()).lines().last().expect("a line").to_string();
        assert!(last.contains("second_item") && last.contains("\"added\":[]"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn public_output_needs_the_public_repositories_and_no_others() {
    let dir = scratch("incomplete-public");
    let open = workspace(&dir, "open", "shown", "shown_item");
    let closed = workspace(&dir, "closed", "hidden", "hidden_item");
    let state = dir.join("state");
    let page = dir.join("page");
    std::fs::write(&page, "before").expect("write");
    let page_arg = page.to_str().expect("utf-8");
    std::fs::write(closed.join("Cargo.toml"), "[package\n").expect("break it");
    let gone = dir.join("gone");
    let config = config_of(
        &dir,
        &[
            ("o", &open, true),
            ("c", &closed, false),
            ("g", &gone, false),
        ],
    );
    for args in PUBLIC {
        let out = run(&config, Some(&state), args);
        assert!(out.status.success(), "{args:?}: {}", text(&out.stderr));
        assert!(out.stderr.is_empty(), "{args:?}: {}", text(&out.stderr));
    }

    std::fs::write(open.join("Cargo.toml"), "[package\n").expect("break it");
    for args in PUBLIC {
        let err = refused(&config, &state, args);
        assert!(err.contains("cargo could not read o"), "{err}");
        assert!(!err.contains("could not read c"), "{err}");
    }
    for args in [
        &["catalogue", "-o", page_arg][..],
        &["draw", "--public", "-o", page_arg],
    ] {
        refused(&config, &state, args);
        assert_eq!(std::fs::read(&page).expect("page"), b"before");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_gives_no_verdict_on_part_of_the_facts_and_a_view_warns() {
    let dir = scratch("incomplete-check");
    let gone = dir.join("gone");
    let config = config_of(&dir, &[("g", &gone, false)]);
    let err = refused(&config, &dir, &["check"]);
    assert!(err.contains("cannot read g"), "{err}");

    let broken = workspace(&dir, "broken", "bad", "item");
    std::fs::write(broken.join("Cargo.toml"), "[package\n").expect("break it");
    let config = config_of(&dir, &[("b", &broken, false)]);
    refused(&config, &dir, &["check", "--json"]);
    for cmd in ["status", "map"] {
        let output = run(&config, None, &[cmd, "--json"]);
        let report = text(&output.stdout);
        assert!(report.contains("\"complete\": false") && report.contains("\"source\": \"cargo\""));
        assert!(!report.contains(&*dir.to_string_lossy()));
    }
    let out = run(&config, None, &["status"]);
    assert!(out.status.success());
    let err = text(&out.stderr);
    assert!(err.contains("warning: cargo could not read b"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_git_dependency_between_mapped_repositories_is_on_the_map() {
    let dir = scratch("git-dependency");
    let parts = workspace(&dir, "parts", "gear", "gear_item");
    let app = workspace(&dir, "app", "engine", "engine_item");
    let manifest = app.join("Cargo.toml");
    let mut toml = std::fs::read_to_string(&manifest).expect("manifest");
    toml.push_str(
        "\n[dependencies]\nwheel = { package = \"gear\", git = \"https://example.invalid/o/parts\", tag = \"v1\" }\n",
    );
    std::fs::write(&manifest, toml).expect("write");
    for args in [
        &["init", "-q"][..],
        &["remote", "add", "origin", "git@example.invalid:o/parts.git"],
    ] {
        let git = std::process::Command::new("git")
            .args(args)
            .current_dir(&parts)
            .status();
        assert!(git.expect("git runs").success());
    }
    let state = dir.join("state");
    let config = config_of(&dir, &[("app", &app, true), ("parts", &parts, true)]);
    let map = text(&run(&config, None, &["show", "engine", "--json"]).stdout);
    assert!(map.contains("\"outside\": 0"), "{map}");
    assert!(map.contains("\"parts/gear\""), "{map}");
    let logged = run(&config, Some(&state), &["diff", "--public", "--json"]);
    let logged = text(&logged.stdout);
    assert!(logged.contains("crate:parts/gear"), "{logged}");
    assert!(!logged.contains("example.invalid"), "{logged}");

    let config = config_of(&dir, &[("app", &app, true), ("parts", &parts, false)]);
    for args in PUBLIC {
        let out = text(&run(&config, Some(&dir.join("other")), args).stdout);
        assert!(out.contains("engine"), "{args:?}");
        assert!(!out.contains("gear"), "{args:?}: {out}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn public_scans_reject_member_roots_and_external_targets() {
    let dir = scratch("scope");
    let api = workspace(&dir, "ws/api", "api", "visible");
    workspace(&dir, "ws/internal", "internal", "sibling_marker");
    std::fs::write(
        dir.join("ws/Cargo.toml"),
        "[workspace]\nmembers=['api','internal']\nresolver='3'\n",
    )
    .unwrap();
    let state = dir.join("state");
    let standalone = workspace(&dir, "lib", "single", "local");
    std::fs::write(
        standalone.join("Cargo.toml"),
        "[package]\nname='single'\nversion='0.1.0'\n[lib]\npath='../ws/internal/src/lib.rs'\n",
    )
    .unwrap();
    for path in [api, standalone] {
        let config = config_of(&dir, &[("open", &path, true)]);
        for args in PUBLIC {
            refused(&config, &state, args);
        }
        assert!(!state.join("public-log.jsonl").exists());
    }
}

#[test]
fn repo_names_do_not_change_check_verdicts() {
    let dir = scratch("owner");
    let root = workspace(&dir, "pkg", "test_pkg", "test_fn");
    for name in ["kit", "org/kit", "org/team/kit"] {
        let config = config_of(&dir, &[(name, &root, false)]);
        for args in [
            &["check", "--json"][..],
            &["check", name, "--json"],
            &["check", name],
        ] {
            let out = run(&config, None, args);
            assert_eq!(out.status.code(), Some(1));
            let report = text(&out.stdout);
            assert!(
                report.contains(name) && report.contains("AGENTS.md"),
                "{report}"
            );
        }
    }
}

#[test]
fn bad_config_or_labels_leave_history_alone() {
    let dir = scratch("bad-label");
    let root = workspace(&dir, "pkg", "one", "sample");
    let config = config_of(&dir, &[("test", &root, true)]);
    let state = dir.join("state");
    let diff = || run(&config, Some(&state), &["diff", "--json"]);
    assert!(diff().status.success());
    let file = state.join("log.jsonl");
    let before = std::fs::read(&file).unwrap();
    let manifest = root.join("Cargo.toml");
    let valid = std::fs::read_to_string(&manifest).unwrap();
    for bad in ["kind='repo'", "kind='unknown'", "layer=99"] {
        std::fs::write(
            &manifest,
            format!("{valid}\n[package.metadata.agora]\n{bad}\n"),
        )
        .unwrap();
        assert!(!diff().status.success());
    }
    std::fs::write(&manifest, valid).unwrap();
    std::fs::write(&config, r#"{"v":999,"repos":[]}"#).unwrap();
    assert!(!diff().status.success());
    std::fs::remove_file(&config).unwrap();
    assert!(!diff().status.success());
    assert_eq!(before, std::fs::read(file).unwrap());
}

#[test]
fn session_grants_do_not_enable_command_analysis_or_double_count_records() {
    let (records, config, state) = sessions_setup("records-twice");
    grant(&state, &records);
    let read = || text(&run(&config, Some(&state), &["sessions", "--json"]).stdout);
    let once = read();
    assert!(once.contains("\"waits_enabled\": false") && !once.contains("\"waits\": 1"));
    let path = records.to_string_lossy();
    config_with(
        config.parent().unwrap(),
        &format!(r#","sessions":[{path:?},{path:?}]"#),
    );
    assert_eq!(once, read());
}

#[test]
fn public_preview_is_structural_and_local_is_explicit_or_default() {
    let (dir, config) = public_config("preview-scope");
    let font = dir.join("local.woff2");
    std::fs::write(&font, [1, 2, 3]).unwrap();
    let raw = std::fs::read_to_string(&config).unwrap();
    std::fs::write(
        &config,
        raw.replacen(
            '{',
            &format!(r#"{{"font":{:?},"#, font.to_string_lossy()),
            1,
        ),
    )
    .unwrap();
    let draw = |args: &[&str]| run(&config, None, args);
    let local = draw(&["draw", "--local"]);
    assert!(local.status.success());
    assert_eq!(local.stdout, draw(&["draw"]).stdout);
    let public = draw(&["draw", "--public"]);
    assert!(public.status.success());
    for value in [
        "LOCAL · PRIVATE PREVIEW",
        "The lowest fixture crate",
        "@font-face",
    ] {
        assert!(text(&local.stdout).contains(value));
        assert!(!text(&public.stdout).contains(value));
    }
    assert!(text(&public.stdout).contains("PUBLIC · ARCHITECTURE"));
    assert_eq!(
        draw(&["draw", "--local", "--public"]).status.code(),
        Some(2)
    );
}

#[test]
fn briefs_replay_removed_providers_without_scanning_or_consuming_changes() {
    let dir = scratch("handoff");
    let app = workspace(&dir, "app", "app", "run");
    let kit = workspace(&dir, "kit", "kit", "first");
    let extra = workspace(&dir, "extra", "unrelated", "elsewhere");
    let config = config_of(
        &dir,
        &[
            ("org/app", &app, false),
            ("kit", &kit, false),
            ("extra", &extra, false),
        ],
    );
    let state = dir.join("state");
    let run_args = |args: &[&str]| run(&config, Some(&state), args);
    let diff = || assert!(run_args(&["diff", "--json"]).status.success());
    let index = app.join("lab/research/INDEX.md");
    std::fs::create_dir_all(index.parent().unwrap()).unwrap();
    std::fs::write(&index, "private-marker").unwrap();
    let manifest = app.join("Cargo.toml");
    let plain = std::fs::read_to_string(&manifest).unwrap();
    std::fs::write(
        &manifest,
        format!("{plain}\n[dependencies]\nkit={{path='../kit'}}\n"),
    )
    .unwrap();
    diff();
    std::fs::write(&manifest, plain).unwrap();
    std::fs::write(kit.join("src/lib.rs"), "pub fn next() {}").unwrap();
    std::fs::write(extra.join("src/lib.rs"), "pub fn invisible() {}").unwrap();
    diff();
    let args = ["brief", "org/app", "--since", "1", "--through", "2"];
    let result = run_args(&args);
    assert!(result.status.success(), "{}", text(&result.stderr));
    let out = text(&result.stdout);
    assert!(
        out.contains("Uses\n  kit/kit  +1 −1 items · lost fn first\n")
            && out.contains("Others\n  extra  unrelated +1 −1 items\n")
            && out.contains("lab/research/INDEX.md"),
        "{out}"
    );
    assert!(!out.contains("private-marker"));
    // The header carries the entry's time, so the golden starts after it.
    golden("brief.txt", out.split_once('\n').unwrap().1);
    std::fs::write(kit.join("src/lib.rs"), "pub fn newest() {}").unwrap();
    diff();
    std::fs::write(&manifest, "broken").unwrap();
    let bytes = || std::fs::read(state.join("log.jsonl")).unwrap();
    let before = bytes();
    assert_eq!(text(&run_args(&args).stdout), out);
    assert_eq!(text(&run_args(&args).stdout), out);
    assert!(
        !run_args(&["brief", "org/app", "--since", "4"])
            .status
            .success()
    );
    assert_eq!(bytes(), before);
}

#[test]
fn briefs_advance_a_saved_position_only_on_request() {
    let dir = scratch("positions");
    let app = workspace(&dir, "app", "app", "run");
    let config = config_of(&dir, &[("app", &app, false)]);
    let state = dir.join("state");
    let brief = |args: &[&str]| {
        let out = run(
            &config,
            Some(&state),
            &[&["brief", "app"][..], args].concat(),
        );
        assert!(out.status.success(), "{}", text(&out.stderr));
        text(&out.stdout)
    };
    let diff = || {
        assert!(
            run(&config, Some(&state), &["diff", "--json"])
                .status
                .success()
        )
    };
    diff();
    assert!(brief(&["--advance"]).contains("Here  new"));
    assert_eq!(brief(&["--advance"]), "");
    std::fs::write(app.join("src/lib.rs"), "pub fn run() {}\npub fn walk() {}").unwrap();
    diff();
    let first = brief(&[]);
    assert!(
        first.contains("entries 1→2") && first.contains("app  +1 item"),
        "{first}"
    );
    assert_eq!(brief(&[]), first);
    assert_eq!(brief(&["--advance"]), first);
    assert_eq!(brief(&[]), "");
    let both = run(
        &config,
        Some(&state),
        &["brief", "app", "--advance", "--through", "2"],
    );
    assert_eq!(both.status.code(), Some(2));
    let saved = state.join("positions.json");
    let raw = std::fs::read_to_string(&saved).unwrap();
    let foreign = raw.replace("\"hash\":\"", "\"hash\":\"0");
    std::fs::write(&saved, foreign).unwrap();
    let refused = run(&config, Some(&state), &["brief", "app"]);
    assert!(text(&refused.stderr).contains("not in this history"));
    assert!(brief(&["--since", "1", "--advance"]).contains("entries 1→2"));
    assert_eq!(brief(&[]), "");
}

#[cfg(unix)]
#[test]
fn replacing_a_granted_folder_with_a_link_requires_new_consent() {
    let (records, config, state) = sessions_setup("moved-records");
    grant(&state, &records);
    let other = records.with_file_name("new-records");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::rename(&records, records.with_file_name("old-records")).unwrap();
    std::os::unix::fs::symlink(other, &records).unwrap();
    for args in [&["sessions", "--json"][..], &["show", "alpha", "--spend"]] {
        let out = run(&config, Some(&state), args);
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn concurrent_revocations_preserve_both_answers() {
    let (records, config, state) = sessions_setup("grant-lock");
    std::fs::create_dir_all(&state).unwrap();
    let a = records.join("proj-a");
    let b = records.join("proj-b");
    let file = state.join("sessions-grants.json");
    std::fs::write(&file,format!(r#"{{"v":1,"grants":[{{"folder":{:?},"granted":"today"}},{{"folder":{:?},"granted":"today"}}]}}"#,a.to_string_lossy(),b.to_string_lossy())).unwrap();
    let forget = |path: &Path| {
        run(
            &config,
            Some(&state),
            &["sessions", "forget", path.to_str().unwrap()],
        )
        .status
        .success()
    };
    std::thread::scope(|s| {
        let first = s.spawn(|| forget(&a));
        assert!(forget(&b));
        assert!(first.join().unwrap());
    });
    let text = std::fs::read_to_string(file).unwrap();
    assert!(!text.contains("today"));
}

#[test]
fn privacy_scan_redacts_paths_and_blocks_exports_without_touching_history() {
    let dir = scratch("privacy-paths");
    let root = workspace(&dir, "repo", "sample", "visible");
    let state = dir.join("state");
    let config = config_of(&dir, &[("org/sample", &root, true)]);
    let raw = std::fs::read_to_string(&config).unwrap();
    let raw = raw.replace(
        "\"public\":true",
        "\"public\":true,\"private_paths\":[\"src/private-marker\"]",
    );
    std::fs::write(&config, raw).unwrap();
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .current_dir(&root)
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", text(&out.stderr));
    };
    git(&["init", "-q"]);
    std::fs::create_dir(root.join("lab")).unwrap();
    std::fs::create_dir(root.join("src/private-marker")).unwrap();
    std::fs::write(root.join(".gitignore"), "/lab/\n/src/private-marker/\n").unwrap();
    std::fs::write(root.join(".env.example"), "PORT=8123").unwrap();
    std::fs::write(
        root.join("src/private-marker/hidden.rs"),
        "pub fn private_item_marker() {}",
    )
    .unwrap();
    git(&[
        "add",
        "--",
        ".gitignore",
        ".env.example",
        "Cargo.toml",
        "Cargo.lock",
        "src/lib.rs",
    ]);
    let run_args = |args: &[&str]| run(&config, Some(&state), args);
    for args in PUBLIC {
        let output = run_args(args);
        assert!(
            output.status.success(),
            "{args:?}: {}",
            text(&output.stderr)
        );
        let out = text(&output.stdout);
        assert!(out.contains("sample"), "{out}");
        assert!(!out.contains("private-marker") && !out.contains("private_item_marker"));
    }
    let log = state.join("public-log.jsonl");
    let before = std::fs::read(&log).unwrap();
    std::fs::write(root.join("lab/item-marker"), "fixture").unwrap();
    std::fs::write(root.join(".env.value-marker"), "fixture").unwrap();
    std::fs::write(root.join("credential-marker.pem"), "fixture").unwrap();
    git(&[
        "add",
        "-f",
        "--",
        "lab/item-marker",
        ".env.value-marker",
        "credential-marker.pem",
    ]);
    std::fs::write(root.join(".gitignore"), "/lab/\n").unwrap();
    let check = run_args(&["check", "org/sample", "--json"]);
    let report = text(&check.stdout);
    for rule in [
        "private-path",
        "environment-file",
        "credential-file",
        "ignore",
    ] {
        assert!(report.contains(&format!("privacy.{rule}")), "{report}");
    }
    let target = dir.join("export.html");
    std::fs::write(&target, "original").unwrap();
    for args in PUBLIC.into_iter().chain([
        &["draw", "--public", "-o", target.to_str().unwrap()][..],
        &["catalogue", "-o", target.to_str().unwrap()],
    ]) {
        let out = run_args(args);
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        let err = text(&out.stderr);
        assert!(err.contains("publication blocked"), "{err}");
        for hidden in [
            "item-marker",
            "value-marker",
            "credential-marker",
            "private-marker",
            "private_item_marker",
        ] {
            assert!(!err.contains(hidden) && !report.contains(hidden));
        }
    }
    assert_eq!(std::fs::read(&log).unwrap(), before);
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "original");
    assert!(
        run_args(&["diff"]).status.success(),
        "private history remains usable"
    );
    assert!(!text(&std::fs::read(state.join("log.jsonl")).unwrap()).contains("privacy."));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn privacy_text_reports_categories_without_values_and_bounds_reads() {
    let dir = scratch("privacy-text");
    let root = workspace(&dir, "repo", "sample", "visible");
    let config = config_of(&dir, &[("sample", &root, true)]);
    let state = dir.join("state");
    let address = "privacy-test@example.invalid";
    let key_open = ["-----", "BEGIN ", "TEST ", "PRIVATE KEY", "-----"].concat();
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .current_dir(&root)
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success());
    };
    git(&["init", "-q"]);
    git(&["config", "user.email", address]);
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap();
    let seeded = format!("{home}/private-fixture\n{address}\n{key_open}\n");
    std::fs::write(root.join("tracked.txt"), seeded.as_bytes()).unwrap();
    let mut binary = vec![0; 513 * 1024];
    binary.extend_from_slice(seeded.as_bytes());
    std::fs::write(root.join("binary.dat"), binary).unwrap();
    #[cfg(unix)]
    {
        let outside = dir.join("outside.txt");
        std::fs::write(&outside, &seeded).unwrap();
        std::os::unix::fs::symlink(outside, root.join("link.txt")).unwrap();
    }
    git(&["add", "--all"]);
    let run_args = |args: &[&str]| run(&config, Some(&state), args);
    let output = run_args(&["check", "--json"]);
    let report = text(&output.stdout);
    for rule in ["home-path", "contact-email", "private-key-marker"] {
        assert!(report.contains(&format!("privacy.{rule}")), "{report}");
    }
    assert_eq!(report.matches("1 tracked text files match").count(), 3);
    for args in PUBLIC {
        let output = run_args(args);
        assert!(output.stdout.is_empty());
        let err = text(&output.stderr);
        assert!(err.contains("publication blocked"));
        for value in [address, key_open.as_str(), "private-fixture"] {
            assert!(!report.contains(value) && !err.contains(value));
        }
    }
    std::fs::write(root.join("tracked.txt"), "z".repeat(513 * 1024)).unwrap();
    let report = text(&run_args(&["check", "--json"]).stdout);
    assert!(report.contains("1 files exceeded"));
    assert!(
        !report.contains("privacy.home-path")
            && !report.contains("privacy.contact-email")
            && !report.contains("privacy.private-key-marker")
    );
    assert!(text(&run_args(&["catalogue"]).stderr).contains("privacy.content-limit"));
    std::fs::write(root.join("tracked.txt"), "safe").unwrap();
    assert!(run_args(&["catalogue"]).status.success());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn linked_worktrees_keep_separate_revisions_and_make_git_matches_ambiguous() {
    let dir = scratch("linked-worktrees");
    let primary = workspace(&dir, "primary", "gear", "visible");
    let review = dir.join("review");
    let git = |root: &Path, args: &[&str]| {
        let out = Command::new("git")
            .current_dir(root)
            .args([
                "-c",
                "user.name=Test",
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", text(&out.stderr));
        text(&out.stdout)
    };
    git(&primary, &["init", "-q"]);
    git(
        &primary,
        &[
            "remote",
            "add",
            "origin",
            "https://example.invalid/team/gear.git",
        ],
    );
    git(&primary, &["add", "--all"]);
    git(&primary, &["commit", "-qm", "start"]);
    git(
        &primary,
        &["worktree", "add", "-qb", "review", review.to_str().unwrap()],
    );
    git(&review, &["commit", "--allow-empty", "-qm", "second"]);
    std::fs::write(review.join("scratch.txt"), "review").unwrap();
    let app = workspace(&dir, "app", "consumer", "use_it");
    let manifest = app.join("Cargo.toml");
    let root_toml = std::fs::read_to_string(&manifest).unwrap();
    let with_dep = |dep: &str| {
        std::fs::write(
            &manifest,
            format!("{root_toml}\n[dependencies]\ngear={dep}\n"),
        )
        .unwrap()
    };
    with_dep("{git='https://example.invalid/team/gear.git',branch='main'}");
    let cfg = config_of(
        &dir,
        &[
            ("gear/main", &primary, true),
            ("gear/review", &review, true),
            ("app", &app, true),
        ],
    );
    let raw = std::fs::read_to_string(&cfg).unwrap();
    let configured = raw.replace(
        r#""name":"gear/"#,
        r#""repository":"local-group-marker","name":"gear/"#,
    );
    std::fs::write(&cfg, configured).unwrap();
    let json = |args: &[&str]| {
        let output = run(&cfg, None, args);
        assert!(output.status.success(), "{}", text(&output.stderr));
        agora_model::agora_json::parse_bytes(&output.stdout).unwrap()
    };
    let status = json(&["status", "--json"]);
    let rows = status.get("repos").and_then(|v| v.as_array()).unwrap();
    for (index, path) in [&primary, &review].into_iter().enumerate() {
        let rev = git(path, &["rev-parse", "HEAD"]);
        assert_eq!(
            rows[index].get("revision").and_then(|v| v.as_str()),
            Some(rev.trim())
        );
        assert_eq!(
            rows[index].get("repository").and_then(|v| v.as_str()),
            Some("local-group-marker")
        );
        assert_eq!(
            rows[index].get("dirty").and_then(|v| v.as_bool()),
            Some(index == 1)
        );
    }
    let map = json(&["map", "--json"]);
    let gaps = map
        .get("unresolved_git")
        .and_then(|v| v.as_array())
        .unwrap();
    assert_eq!(gaps.len(), 1);
    assert!(text(&run(&cfg, None, &["map", "--plain"]).stdout).contains("1 ambiguous"));
    assert_eq!(
        gaps[0].get("reason").and_then(|v| v.as_str()),
        Some("ambiguous")
    );
    assert_eq!(
        gaps[0].get("candidates"),
        Some(&agora_model::json!(["repo:gear/main", "repo:gear/review"]))
    );
    let edges = map.get("edges").and_then(|v| v.as_array()).unwrap();
    let edge_to = |from: &str, to: &str, edges: &[agora_model::Value]| {
        edges.iter().any(|e| {
            e.get("from").and_then(|v| v.as_str()) == Some(from)
                && e.get("to").and_then(|v| v.as_str()) == Some(to)
        })
    };
    assert!(!edge_to(
        "crate:app/consumer",
        "crate:gear/main/gear",
        edges
    ));
    assert!(!edge_to(
        "crate:app/consumer",
        "crate:gear/review/gear",
        edges
    ));

    with_dep("{path='../review'}");
    let map = json(&["map", "--json"]);
    let edges = map.get("edges").and_then(|v| v.as_array()).unwrap();
    assert!(edge_to(
        "crate:app/consumer",
        "crate:gear/review/gear",
        edges
    ));
    assert!(!edge_to(
        "crate:app/consumer",
        "crate:gear/main/gear",
        edges
    ));
    let state = dir.join("state");
    for args in PUBLIC {
        let out = run(&cfg, Some(&state), args);
        assert!(out.status.success(), "{args:?}: {}", text(&out.stderr));
        let out = text(&out.stdout);
        assert!(!out.contains("local-group-marker") && !out.contains("git.revision"));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn home_policy_is_explicit_and_keeps_privacy_and_input_failures() {
    let dir = scratch("home-policy");
    let root = workspace(&dir, "project", "sample", "visible");
    let config = config_of(&dir, &[("home/project", &root, false)]);
    let check = |args: &[&str]| run(&config, None, args);
    let home = ["check", "home/project", "--policy", "home", "--json"];
    let result = check(&home);
    assert!(result.status.success());
    let report = text(&result.stdout);
    assert!(report.contains("\"policy\": \"home\"") && report.contains("\"fail\": 0"));
    assert!(report.contains("\"check\": \"floor\""));
    let result = check(&["check", "--json"]);
    assert_eq!(result.status.code(), Some(1));
    assert!(text(&result.stdout).contains("\"policy\": \"house\""));
    assert_eq!(check(&["check", "--policy", "typo"]).status.code(), Some(2));

    let good = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    std::fs::write(root.join("Cargo.toml"), "broken").unwrap();
    let result = check(&home);
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    assert!(text(&result.stderr).contains("scan is not complete"));
    std::fs::write(root.join("Cargo.toml"), good).unwrap();
    for args in [&["init", "-q"][..], &["add", "-f", "--", ".env"]] {
        std::fs::write(root.join(".env"), "SAMPLE=test").unwrap();
        assert!(
            Command::new("git")
                .current_dir(&root)
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    }
    let result = check(&home);
    assert_eq!(result.status.code(), Some(1));
    let report = text(&result.stdout);
    assert!(report.contains("privacy.environment-file") && report.contains("\"fail\": 1"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn collection_histories_keep_private_and_public_baselines_separate() {
    let dir = scratch("history-collections");
    let alpha = workspace(&dir, "alpha", "alpha", "first");
    let beta = workspace(&dir, "beta", "beta", "second");
    let state = dir.join("state");
    let configure = |id: &str, repos: &[(&str, &Path, bool)]| {
        let file = config_of(&dir, repos);
        let raw = std::fs::read_to_string(&file).unwrap();
        std::fs::write(
            &file,
            raw.replacen('{', &format!("{{\"collection\":\"{id}\","), 1),
        )
        .unwrap();
        file
    };
    let a = [("a", alpha.as_path(), true)];
    let b = [("b", beta.as_path(), true)];
    for (id, entries, expect) in [("alpha", &a, 1), ("beta", &b, 1), ("alpha", &a, 0)] {
        let config = configure(id, entries);
        for args in [&["diff", "--json"][..], &["diff", "--json", "--public"]] {
            let out = run(&config, Some(&state), args);
            assert!(out.status.success(), "{}", text(&out.stderr));
            let out = agora_model::agora_json::parse_bytes(&out.stdout).unwrap();
            assert_eq!(out.get("seq").and_then(|v| v.as_u64()).unwrap_or(0), expect);
        }
        let brief = run(&config, Some(&state), &["brief", entries[0].0]);
        assert!(brief.status.success(), "{}", text(&brief.stderr));
    }
    let empty = configure("alpha", &[]);
    let removed = run(&empty, Some(&state), &["diff", "--json"]);
    assert!(text(&removed.stdout).contains("crate:a/alpha"));
    let other = configure("beta", &b);
    let unchanged = run(&other, Some(&state), &["diff", "--json"]);
    assert!(text(&unchanged.stdout).contains("\"seq\": null"));
    assert!(!state.join("log.jsonl").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn legacy_adoption_verifies_bytes_and_never_replaces_existing_history() {
    let dir = scratch("history-adoption");
    let project = workspace(&dir, "project", "hello", "visible");
    let cfg = config_of(&dir, &[("project", &project, false)]);
    let state = dir.join("state");
    let command = |args: &[&str]| run(&cfg, Some(&state), args);
    assert!(command(&["diff", "--json"]).status.success());
    let legacy = state.join("log.jsonl");
    let before = std::fs::read(&legacy).unwrap();
    let raw = std::fs::read_to_string(&cfg).unwrap();
    std::fs::write(&cfg, raw.replacen('{', r#"{"collection":"new","#, 1)).unwrap();
    let target = state.join("collections/named-new/log.jsonl");
    assert!(!command(&["brief", "project"]).status.success());
    std::fs::write(&legacy, b"partial").unwrap();
    assert!(!command(&["log", "--adopt-legacy"]).status.success());
    assert!(!target.exists());
    std::fs::write(&legacy, &before).unwrap();
    assert!(command(&["log", "--adopt-legacy"]).status.success());
    assert_eq!(before, std::fs::read(&target).unwrap());
    assert!(command(&["log", "--verify"]).status.success());
    assert!(command(&["brief", "project"]).status.success());
    assert!(!command(&["log", "--adopt-legacy"]).status.success());
    assert_eq!(before, std::fs::read(&legacy).unwrap());
    assert_eq!(before, std::fs::read(&target).unwrap());
    std::fs::remove_dir_all(dir).unwrap();
}
