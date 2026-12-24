//! Runs the real binary against the fixture workspace.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

mod commands;
mod formats;
mod git;
mod history;
#[cfg(unix)]
mod runs;
mod safety;
mod sessions;
mod stale;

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

fn state_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("agora-cli-state-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn agora_in(state: &Path, args: &[&str]) -> Output {
    run(config(), Some(state), args)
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
    agora_golden::check(env!("CARGO_MANIFEST_DIR"), name, actual);
}

const MARKERS: [&str; 5] = [
    "PROMPT-MARKER",
    "REPLY-MARKER",
    "COMMAND-MARKER",
    "FILE-MARKER",
    "TITLE-MARKER",
];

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

/// Makes JSON output machine-free: values that change with the clock, the head or the folder
/// become `"<varies>"`, so a golden file pins the shape and the stable values. A null stays,
/// except `unpushed`: a checkout with no upstream, such as a worktree, has no such count.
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
                let key = o.get("key").and_then(Value::as_str).unwrap_or_default();
                let git_fact = key.starts_with("git.");
                let mut out = Object::new();
                for (k, v) in o.iter() {
                    let varies = VARIES.contains(&k.as_str())
                        || (git_fact && k == "value")
                        || (k == "prev" && v.as_str().is_some_and(|p| !p.is_empty()));
                    let unpushed = k == "unpushed" || (key == "git.unpushed" && k == "value");
                    let shown = if unpushed && v.is_null() {
                        Value::from("<varies>")
                    } else {
                        walk(v, varies)
                    };
                    out.insert(k.clone(), shown);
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
fn steady_masks_unpushed_with_and_without_an_upstream() {
    let row = |n: &str| {
        format!(
            r#"{{"unpushed":{n},"last_commit":null,"facts":[{{"key":"git.unpushed","value":{n}}}]}}"#
        )
    };
    let masked = steady(row("null").as_bytes());
    assert_eq!(masked, steady(row("2").as_bytes()));
    // Any other null is part of the shape, so it still shows.
    assert!(masked.contains(r#""last_commit": null"#), "{masked}");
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

/// Runs a command over a scan that is not complete and returns what it said.
fn refused(config: &Path, state: &Path, args: &[&str]) -> String {
    let out = run(config, Some(state), args);
    let err = text(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{args:?}: {err}");
    assert!(out.stdout.is_empty(), "{args:?}: {}", text(&out.stdout));
    assert!(err.contains("the scan is not complete"), "{args:?}: {err}");
    err
}
