//! Runs the real binary against the fixture workspace.

use std::path::Path;
use std::process::Command;

fn config() -> std::path::PathBuf {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../agora-source/tests/fixtures/ws");
    let fixture = std::fs::canonicalize(fixture).expect("fixture exists");
    let dir = std::env::temp_dir().join(format!("agora-cli-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let file = dir.join("config.json");
    let text = format!(
        r#"{{"v":1,"repos":[{{"name":"fx","path":{:?}}}]}}"#,
        fixture.to_string_lossy()
    );
    std::fs::write(&file, text).expect("write config");
    file
}

fn agora(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_agora"))
        .args(args)
        .env("AGORA_CONFIG", config())
        .output()
        .expect("agora runs")
}

#[test]
fn status_json_has_one_repo_and_two_crates() {
    let out = agora(&["status", "--json"]);
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("valid JSON");
    assert_eq!(v["v"], 1);
    assert_eq!(v["repos"].as_array().expect("repos").len(), 1);
    assert_eq!(v["repos"][0]["crates"], 2);
    assert_eq!(v["repos"][0]["labelled"], 1);
    assert_eq!(v["repos"][0]["described"], 1);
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
fn unknown_command_exits_two() {
    let out = agora(&["no-such-command-xyz"]);
    assert_eq!(out.status.code(), Some(2));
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
fn show_json_is_an_array_of_cards() {
    let out = agora(&["show", "--json", "alpha", "beta"]);
    assert_eq!(out.status.code(), Some(0));
    let text = String::from_utf8(out.stdout).expect("utf-8");
    assert!(text.starts_with("[\n  {\n    \"name\": \"alpha\","));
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
