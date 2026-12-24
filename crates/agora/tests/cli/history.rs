//! History: public logs, impact over the log, briefs and their saved position, adoption.

use super::*;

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

#[test]
fn impact_command_pins_the_report_and_keeps_the_draft_spelling() {
    let (config, dir) = impact_fixture("golden");
    let app = dir.join("app");
    let four = workspace(&app, "four", "four", "run");
    let manifest = four.join("Cargo.toml");
    let package = std::fs::read_to_string(&manifest).expect("package");
    std::fs::write(
        manifest,
        format!("{package}\n[dev-dependencies]\nextra = {{ path = '../../kit/extra' }}\n"),
    )
    .expect("test user");
    std::fs::write(
        app.join("Cargo.toml"),
        "[workspace]\nmembers = ['one', 'two', 'three', 'four']\nresolver = '3'\n",
    )
    .expect("members");
    for (name, args) in [
        ("impact.txt", &["impact", "kit/core"][..]),
        ("impact.json", &["impact", "kit/core", "--json"]),
    ] {
        let out = run(&config, None, args);
        assert!(out.status.success(), "{out:?}");
        let draft = run(&config, None, &[&["draft"][..], args].concat());
        assert_eq!(out.stdout, draft.stdout);
        golden(name, &text(&out.stdout));
    }
}

#[test]
fn impact_requires_one_crate_before_scanning() {
    for args in [&["impact"][..], &["impact", "alpha", "beta"]] {
        let out = agora(args);
        assert_eq!(out.status.code(), Some(2));
        assert!(text(&out.stderr).contains("impact takes one crate"));
    }
    let out = agora(&["impact", "alpha", "--public"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).contains("--public belongs to"));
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
fn impact_picks_one_shortest_test_route_and_keeps_history() {
    let (config, dir) = impact_fixture("test-history");
    let file = dir.join("app/three/Cargo.toml");
    let manifest = std::fs::read_to_string(&file).expect("manifest");
    let package = manifest
        .split_once("[dependencies]")
        .expect("dependencies")
        .0;
    std::fs::write(&file, format!("{package}[dev-dependencies]\nextra = {{ path = '../../kit/extra' }}\ncore = {{ path = '../../kit/core' }}\n"))
        .expect("test routes");
    let state = dir.join("state");
    assert!(run(&config, Some(&state), &["diff"]).status.success());
    let before = run(&config, Some(&state), &["draft", "impact", "kit/core"]);
    let got = text(&before.stdout);
    assert!(
        got.contains("app/three  path · dev · 1 other route\n"),
        "{got}"
    );
    assert_eq!(got.matches("app/three").count(), 1);
    std::fs::write(&file, package).expect("drop test dependencies");
    std::fs::write(
        dir.join("kit/Cargo.toml"),
        "[workspace]\nmembers = ['core']\nresolver = '3'\n",
    )
    .expect("remove extra");
    let after = run(&config, Some(&state), &["draft", "impact", "kit/extra"]);
    let got = text(&after.stdout);
    assert!(got.contains("as of entry 1"), "{got}");
    assert!(got.contains("app/three  path · dev"), "{got}");
}

#[test]
fn impact_keeps_a_pinned_test_dependency_uncertain_until_its_origin_is_unique() {
    let (config, dir) = impact_fixture("test-git");
    let file = dir.join("app/three/Cargo.toml");
    let manifest = std::fs::read_to_string(&file).expect("manifest");
    std::fs::write(
        file,
        manifest.replace("[dependencies]", "[dev-dependencies]"),
    )
    .expect("test dependency");
    let report = || {
        let out = run(&config, None, &["draft", "impact", "kit/core"]);
        assert!(out.status.success(), "{out:?}");
        text(&out.stdout)
    };
    let uncertain = report();
    assert!(
        uncertain.contains("rev=0ld · dev · its origin has 2 checkouts"),
        "{uncertain}"
    );
    std::fs::remove_dir_all(dir.join("kit-old/.git")).expect("remove fixture remote");
    let certain = report();
    assert!(certain.contains("rev=0ld · dev"), "{certain}");
    assert!(certain.contains("tests    1"), "{certain}");
    assert!(!certain.contains("maybe"));
}

#[test]
fn impact_stops_at_test_users_and_keeps_them_off_the_map() {
    let dir = scratch("impact-tests");
    let _ = std::fs::remove_dir_all(&dir);
    let kit = workspace(&dir, "kit", "kit", "base");
    let mid = workspace(&dir, "mid", "mid", "middle");
    let app = workspace(&dir, "app", "app", "run");
    let top = workspace(&dir, "top", "top", "start");
    let config = config_of(
        &dir,
        &[
            ("kit", &kit, true),
            ("mid", &mid, true),
            ("app", &app, true),
            ("top", &top, true),
        ],
    );
    let add = |root: &Path, deps: &str| {
        let file = root.join("Cargo.toml");
        let manifest = std::fs::read_to_string(&file).expect("manifest");
        std::fs::write(file, format!("{manifest}\n{deps}\n")).expect("dependencies");
    };
    add(&mid, "[dependencies]\nkit = { path = '../kit' }");
    add(&top, "[dependencies]\napp = { path = '../app' }");
    let read = |args: &[&str]| {
        let out = run(&config, None, args);
        assert!(out.status.success(), "{out:?}");
        text(&out.stdout)
    };
    let map = read(&["map", "--json"]);
    let catalogue = read(&["catalogue"]);
    add(
        &app,
        "[dev-dependencies]\nhelper = { package = 'mid', path = '../mid' }",
    );
    let direct = read(&["draft", "impact", "mid/mid", "--json"]);
    let v = agora_model::agora_json::parse_bytes(direct.as_bytes()).expect("JSON");
    assert_eq!(v.get("answer").and_then(|a| a.as_str()), Some("users"));
    let tests = v
        .get("test_users")
        .and_then(|u| u.as_array())
        .expect("test users");
    assert_eq!(tests.len(), 1);
    assert_eq!(
        tests[0].get("crate").and_then(|c| c.as_str()),
        Some("app/app")
    );
    assert!(direct.contains(r#""kind": "dev""#));
    let indirect = read(&["draft", "impact", "kit/kit"]);
    assert!(
        indirect.contains("path · dev · as helper via mid/mid"),
        "{indirect}"
    );
    assert!(indirect.contains("app: cargo test -p app"));
    assert!(!indirect.contains("top"));
    assert_eq!(read(&["map", "--json"]), map);
    assert_eq!(read(&["catalogue"]), catalogue);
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

#[test]
fn practice_answers_enter_the_log_and_the_brief_names_a_rule_that_moved() {
    let dir = scratch("practice-log");
    let app = workspace(&dir, "app", "app", "run");
    let config = config_of(&dir, &[("app", &app, false)]);
    let state = dir.join("state");
    let run_args = |args: &[&str]| run(&config, Some(&state), args);
    let out = run_args(&["diff", "--json"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let first = text(&out.stdout);
    assert!(first.contains("\"practice.dev-debug\""), "{first}");
    let manifest = app.join("Cargo.toml");
    let plain = std::fs::read_to_string(&manifest).unwrap();
    let lean = format!("{plain}\n[profile.dev]\ndebug = \"line-tables-only\"\n");
    std::fs::write(&manifest, lean).unwrap();
    let out = text(&run_args(&["diff"]).stdout);
    assert!(out.contains("practice.dev-debug \"ok\""), "{out}");
    let brief = run_args(&["brief", "app", "--since", "1", "--through", "2"]);
    let out = text(&brief.stdout);
    assert!(out.contains("Here  practice dev-debug fix→ok\n"), "{out}");
}

/// The contract of E41: the log keeps what is public and where, never at which line. Code that
/// only moves inside its file is no change, while `find` still gives the line.
#[test]
fn code_that_only_moves_adds_nothing_to_the_log() {
    let dir = scratch("moved");
    let repo = workspace(&dir, "one", "app", "first");
    let config = config_of(&dir, &[("one", &repo, false)]);
    let state = dir.join("state");
    let source = repo.join("src/lib.rs");
    let go = |args: &[&str]| {
        let out = run(&config, Some(&state), args);
        assert!(out.status.success(), "{args:?} {out:?}");
        text(&out.stdout)
    };
    let entries = || {
        let log = std::fs::read_to_string(state.join("log.jsonl")).expect("a log");
        (log.lines().count(), log)
    };
    std::fs::write(&source, "pub fn first() {}\npub struct Second;\n").expect("source");
    go(&["diff"]);
    let (count, log) = entries();
    assert!(log.contains(r#""name":"Second""#), "{log}");
    assert!(!log.contains(r#""line":"#), "{log}");

    std::fs::write(&source, "pub struct Second;\npub fn first() {}\n").expect("source");
    go(&["diff"]);
    assert_eq!(entries().0, count, "the same items in another order");
    assert!(go(&["find", "first"]).contains("src/lib.rs:2"));

    std::fs::write(&source, "\n\npub struct Second;\npub fn first() {}\n").expect("source");
    go(&["diff"]);
    let last = entries().1;
    let last = last.lines().last().expect("an entry");
    assert!(last.contains("rust.lines"), "two lines more: {last}");
    assert!(!last.contains("rust.items"), "{last}");
    std::fs::remove_dir_all(&dir).expect("cleanup");
}
