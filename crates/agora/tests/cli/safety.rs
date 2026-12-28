//! Safety: refused configurations, public output that holds nothing private, privacy scans,
//! linked worktrees and the home policy.

use super::*;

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
    let mut binary = vec![0; (4 << 20) + 1];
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
    // A big data file is read to its end; only one past the limit is not.
    let big = format!("{}\n{seeded}", "z".repeat(3 << 20));
    std::fs::write(root.join("tracked.txt"), big).unwrap();
    let report = text(&run_args(&["check", "--json"]).stdout);
    assert!(report.contains("privacy.home-path") && !report.contains("files exceeded"));
    std::fs::write(root.join("tracked.txt"), "z".repeat((4 << 20) + 1)).unwrap();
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

#[cfg(unix)]
#[test]
fn practice_skips_linked_workflow_and_test_ancestors() {
    use std::fs;
    use std::os::unix::fs::symlink;
    let dir = scratch("practice-links");
    let root = workspace(&dir, "repo", "app", "go");
    let external = dir.join("external");
    fs::create_dir_all(external.join("workflows")).unwrap();
    fs::write(external.join("workflows/outside.yml"), "on: push\n").unwrap();
    fs::write(external.join("main.rs"), "fn main() {}").unwrap();
    symlink(&external, root.join(".github")).unwrap();
    fs::create_dir_all(root.join("tests")).unwrap();
    symlink(&external, root.join("tests/linked")).unwrap();
    let config = config_of(&dir, &[("example", &root, false)]);
    let out = run(&config, None, &["draft", "practice"]);
    assert!(out.status.success(), "{out:?}");
    let body = text(&out.stdout);
    assert!(
        !body.contains("outside.yml") && body.contains("no CI workflows"),
        "{body}"
    );
    assert!(body.contains("0 in all"), "{body}");
}

#[test]
fn practice_counts_the_last_line_without_a_newline() {
    let dir = scratch("practice-lines");
    let root = workspace(&dir, "repo", "app", "go");
    std::fs::write(root.join("guide.md"), format!("{}end", "x\n".repeat(1000))).unwrap();
    let config = config_of(&dir, &[("example", &root, false)]);
    let out = run(&config, None, &["draft", "practice"]);
    assert!(text(&out.stdout).contains("guide.md 1001 lines"));
}

#[test]
fn practice_selects_before_reading_and_keeps_paths_out_of_json() {
    let dir = scratch("practice-selected");
    let root = workspace(&dir, "private-root", "sample", "go");
    std::fs::write(root.join("private-finding.md"), "x\n".repeat(1001)).unwrap();
    let missing = dir.join("absent");
    let config = config_of(&dir, &[("good", &root, true), ("unread", &missing, false)]);
    let state = dir.join("state");
    for args in [
        &["practice", "--json", "good"][..],
        &["sweep", "file-size", "good"],
        &["draft", "practice", "good"],
        &["draft", "sweep", "file-size", "good"],
    ] {
        let out = run(&config, Some(&state), args);
        assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
        let report = text(&out.stdout);
        assert!(!report.contains("unread"));
        if args.contains(&"--json") {
            assert!(report.contains("\"count\": 1"));
            assert!(!report.contains("private-") && !report.contains("guide.md"));
        }
    }
    for args in [&["practice", "--json"][..], &["sweep", "file-size"]] {
        let out = run(&config, Some(&state), args);
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
    }
    assert!(!state.exists());
}

#[test]
fn public_slides_hold_catalogue_crates_only() {
    let dir = scratch("public-slides");
    let open = workspace(&dir, "open", "shown-crate", "visible");
    let closed = workspace(&dir, "closed", "hidden-crate", "secret");
    let config = config_of(&dir, &[("open", &open, true), ("closed", &closed, false)]);
    let draw = |args: &[&str]| run(&config, None, args);
    let local = draw(&["draw", "--slides"]);
    let public = draw(&["draw", "--slides", "--public"]);
    assert!(local.status.success() && public.status.success());
    let (local, public) = (text(&local.stdout), text(&public.stdout));
    assert!(local.contains("hidden-crate") && local.contains("shown-crate"));
    assert!(public.contains("shown-crate"), "{public}");
    assert!(!public.contains("hidden-crate") && !public.contains("closed"));
    assert!(public.contains("Drawn by Agora from the code · public"));
    // One script, the theme's; the draw crate's tests read it.
    assert_eq!(public.matches("<script").count(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The public overview adds sizes, a commit and test counts to the names, and nothing of a
/// repository that is not public: neither its name nor its part of a total.
#[test]
fn public_overview_holds_sizes_and_no_private_repository() {
    let dir = scratch("public-overview");
    let open = workspace(&dir, "open", "shown-crate", "visible");
    let closed = workspace(&dir, "closed", "hidden-crate", "secret");
    let config = config_of(&dir, &[("open", &open, true), ("closed", &closed, false)]);
    let draw = |args: &[&str]| run(&config, None, args);
    let local = draw(&["draw", "--overview"]);
    let public = draw(&["draw", "--overview", "--public"]);
    assert!(local.status.success() && public.status.success());
    let (local, public) = (text(&local.stdout), text(&public.stdout));
    assert!(local.contains("<b>2</b><span>repositories"), "{local}");
    assert!(local.contains("LOCAL · PRIVATE") && local.contains("hidden-crate"));
    assert!(public.contains("<b>1</b><span>repository"), "{public}");
    assert!(public.contains("shown-crate: 2 lines"), "{public}");
    let folder = dir.to_string_lossy().into_owned();
    for private in ["hidden-crate", "closed", "A crate.", "waits", &folder] {
        assert!(!public.contains(private), "the overview shows {private}");
    }
    assert_eq!(public.matches("<script").count(), 1);
    let both = draw(&["draw", "--overview", "--cube"]);
    assert_eq!(both.status.code(), Some(2));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn slides_end_with_the_stills_of_a_folder() {
    let dir = scratch("stills");
    let open = workspace(&dir, "open", "shown-crate", "visible");
    let config = config_of(&dir, &[("open", &open, true)]);
    let folder = dir.join("stills");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("style.css"), "path{fill:none}").unwrap();
    let still = folder.join("1.svg");
    let svg = "<svg class=\"still\"><title>A picture</title><desc>Its words</desc></svg>";
    std::fs::write(&still, svg).unwrap();
    let at = folder.to_str().unwrap();
    let draw = |args: &[&str]| run(&config, None, args);
    let deck = draw(&["draw", "--slides", "--public", "--stills", at]);
    assert!(deck.status.success(), "{}", text(&deck.stderr));
    let deck = text(&deck.stdout);
    assert!(deck.contains("<h2>A picture</h2><p class=\"says\">Its words</p>"));
    let alone = draw(&["draw", "--stills", at]);
    assert!(text(&alone.stderr).contains("--stills needs --slides"));
    std::fs::write(&still, svg.replace("</svg>", "<script>1</script></svg>")).unwrap();
    let active = draw(&["draw", "--slides", "--stills", at]);
    assert_eq!(active.status.code(), Some(1));
    assert!(text(&active.stderr).contains("it holds <script"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn public_cube_holds_catalogue_crates_only() {
    let dir = scratch("public-cube");
    let open = workspace(&dir, "open", "shown-crate", "visible");
    let closed = workspace(&dir, "closed", "hidden-crate", "secret");
    for root in [&open, &closed] {
        let manifest = root.join("Cargo.toml");
        let text = std::fs::read_to_string(&manifest).unwrap();
        let plate = "\n[package.metadata.agora]\nlayer = 1\nkind = \"component\"\n";
        std::fs::write(&manifest, text + plate).unwrap();
    }
    let config = config_of(&dir, &[("open", &open, true), ("closed", &closed, false)]);
    let draw = |args: &[&str]| run(&config, None, args);
    let local = draw(&["draw", "--cube"]);
    let public = draw(&["draw", "--cube", "--public"]);
    assert!(local.status.success() && public.status.success());
    let (local, public) = (text(&local.stdout), text(&public.stdout));
    assert!(local.contains("hidden-crate") && local.contains("shown-crate"));
    assert!(local.contains("1 item, 2 lines, 1 file"), "{local}");
    assert!(public.contains("<title>■ shown-crate\nL1 "), "{public}");
    assert!(!public.contains("hidden-crate") && !public.contains("closed"));
    for private in ["1 item", " lines", "A crate."] {
        assert!(!public.contains(private), "public cube shows {private}");
    }
    // The theme's script and the cube's, inline; the draw crate's tests read both.
    assert_eq!(public.matches("<script").count(), 2);
    assert!(public.contains("<script>\n") && !public.contains("http"));
    let both = draw(&["draw", "--cube", "--slides"]);
    assert!(!both.status.success());
    assert!(text(&both.stderr).contains("choose either --slides or --cube"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn cube_view_ghosts_the_rest_and_picks_from_what_the_page_shows() {
    let dir = scratch("cube-view");
    let open = workspace(&dir, "open", "shown-crate", "visible");
    let closed = workspace(&dir, "closed", "hidden-crate", "secret");
    for root in [&open, &closed] {
        let manifest = root.join("Cargo.toml");
        let text = std::fs::read_to_string(&manifest).unwrap();
        let plate = "\n[package.metadata.agora]\nlayer = 1\nkind = \"component\"\n";
        std::fs::write(&manifest, text + plate).unwrap();
    }
    let config = config_of(&dir, &[("open", &open, true), ("closed", &closed, false)]);
    let draw = |args: &[&str]| run(&config, None, args);
    let picked = draw(&["draw", "--cube", "--view", "focus=shown-crate colour=reach"]);
    assert!(picked.status.success(), "{}", text(&picked.stderr));
    let page = text(&picked.stdout);
    // The script reads the page words as it reads an address; the still page shows them too.
    assert!(page.contains("data-spec=\"colour=reach\""), "{page}");
    assert!(page.contains("class=\"m-reach "), "{page}");
    assert!(
        page.contains("focus=shown-crate colour=reach: 1 of 2 crates picked"),
        "{page}"
    );
    // Every picture keeps the unpicked crate in place, ghosted; the picked one stays plain.
    let blocks: Vec<&str> = page.split("<g class=\"c ").skip(1).collect();
    assert!(!blocks.is_empty());
    for b in blocks {
        let head = &b[..b.find('>').unwrap()];
        let ghost = head
            .split('"')
            .next()
            .unwrap()
            .split(' ')
            .any(|c| c == "gh");
        let title = &b[..b.find("</title>").unwrap()];
        assert_eq!(ghost, title.contains("hidden-crate"), "{head}");
    }
    // Picks come from the page drawn: the public cube knows no private crate.
    let leak = draw(&["draw", "--cube", "--public", "--view", "focus=hidden-crate"]);
    assert_eq!(leak.status.code(), Some(2));
    assert!(text(&leak.stderr).contains("no crate is named hidden-crate"));
    for (args, why) in [
        (
            &["draw", "--cube", "--public", "--view", "size=lines"][..],
            "the public cube",
        ),
        (&["draw", "--cube", "--view", "colour=nope"], "colour takes"),
        (&["draw", "--cube", "--view", "tokens=50"], "tokens"),
        (&["draw", "--view", "colour=reach"], "--view needs --cube"),
    ] {
        let out = draw(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(
            text(&out.stderr).contains(why),
            "{args:?}: {}",
            text(&out.stderr)
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
