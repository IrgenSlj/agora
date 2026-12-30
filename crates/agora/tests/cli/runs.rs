//! CI runs and local checks: `speed` and the last runs on the `health` page, with a stand-in `gh`,
//! which is a shell script: so not on Windows.

use super::*;

/// The contracts of E35 and E36. A stand-in `gh` serves one green push made today, and a
/// granted session folder holds two checks: today's, and yesterday's, a day without CI. Each
/// day shows its row; the days with neither show nothing.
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
            "  DAY           CHECK  GREEN  RED  CI MIN  TO GREEN     LIVE".into(),
            format!("  {today}   3m 07s      1    0       2    1m 40s        -"),
            format!("  {yesterday}   0m 41s      0    0       0         -        -"),
        ]
    );
    assert_eq!(lines.len(), 8, "two days, then the legend: {lines:?}");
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

/// A repository `rp` with an address on GitHub, and a stand-in `gh` that notes each question: the
/// newest push is green, the newest run by hand is red. Gives the configuration and a PATH.
fn red_by_hand(dir: &Path) -> (PathBuf, String) {
    use std::os::unix::fs::PermissionsExt;
    let repo = dir.join("repo");
    std::fs::create_dir_all(&repo).expect("repo folder");
    let git = |args: &[&str]| {
        let ran = Command::new("git").current_dir(&repo).args(args).output();
        assert!(ran.expect("git runs").status.success(), "{args:?}");
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["remote", "add", "origin", "git@github.com:someone/rp.git"]);
    let script = r#"#!/bin/sh
echo "$*" >> ASKED
d=$(date -u +%Y-%m-%d)
case "$*" in
  *"--branch main --event push "*) end=success id=2 ;;
  *"--event workflow_dispatch "*) end=failure id=1 ;;
  "run view 1 "*) echo '{"jobs":[{"name":"mac","conclusion":"failure","steps":[{}]}]}'; exit ;;
  "run view 2 "*) echo '{"jobs":[{"name":"linux","conclusion":"success","steps":[{}]}]}'; exit ;;
  *) echo '[]'; exit ;;
esac
printf '[{"workflowName":"check","event":"%s","status":"completed","conclusion":"%s",
"createdAt":"%sT00:00:00Z","startedAt":"%sT00:00:00Z","updatedAt":"%sT00:00:00Z",
"databaseId":%s}]' "$8" $end $d $d $d $id
"#;
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).expect("bin folder");
    let asked = format!("{:?}", dir.join("asked.txt"));
    std::fs::write(bin.join("gh"), script.replace("ASKED", &asked)).expect("stand-in gh");
    std::fs::set_permissions(bin.join("gh"), std::fs::Permissions::from_mode(0o755))
        .expect("executable");
    let config = dir.join("config.json");
    let path = repo.to_string_lossy();
    let repos = format!(r#"{{"v":1,"repos":[{{"name":"rp","path":{path:?}}}]}}"#);
    std::fs::write(&config, repos).expect("config");
    let path = std::env::var("PATH").expect("PATH");
    (config, format!("{}:{path}", bin.display()))
}

/// Runs a command on that repository with a PATH.
fn with_path(dir: &Path, config: &Path, path: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_agora"))
        .args(args)
        .env("AGORA_CONFIG", config)
        .env("AGORA_STATE", dir.join("state"))
        .env("PATH", path)
        .output()
        .expect("agora runs")
}

/// The contract of E42b: June's check on every system was red for eleven hours on 2026-12-23
/// while each push was green.
#[test]
fn health_shows_a_red_run_on_every_system_though_the_pushes_are_green() {
    let dir = scratch("health-ci");
    let (config, path) = red_by_hand(&dir);
    let out = with_path(&dir, &config, &path, &["health"]);
    assert!(out.status.success(), "{out:?}");
    let page = text(&out.stdout);
    let red = page.lines().find(|line| line.starts_with("  red  "));
    let red = red.expect("a red line");
    assert!(red.starts_with("  red  check by hand: "), "{page}");
    assert!(
        red.ends_with(" ago, no green one read; gh run view 1"),
        "{page}"
    );
    assert!(page.contains("\ngreen  1 last CI run, "), "{page}");
    let json = with_path(&dir, &config, &path, &["health", "--json"]);
    let json = text(&json.stdout);
    assert!(json.contains(r#""red_in_a_row": 1"#), "{json}");

    // Each question names the repository, so a copy of another's is not mistaken for the other.
    let asked = std::fs::read_to_string(dir.join("asked.txt")).expect("gh was asked");
    let named = |line: &str| line.ends_with(" --repo github.com/someone/rp");
    assert!(asked.lines().all(named), "{asked}");

    // The rest of the page stands when CI cannot be read, and the command says it failed.
    let out = with_path(&dir, &config, &git_only(&dir), &["health"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let page = text(&out.stdout);
    assert!(
        page.contains("CI: cannot be read: could not run gh"),
        "{page}"
    );
    assert!(page.contains("    0  debug-only"), "{page}");
    std::fs::remove_dir_all(&dir).expect("cleanup");
}

/// A PATH on which `git` is found and `gh` is not.
fn git_only(dir: &Path) -> String {
    let folder = dir.join("git-only");
    std::fs::create_dir_all(&folder).expect("folder");
    let found = Command::new("which").arg("git").output();
    let found = text(&found.expect("which runs").stdout);
    std::os::unix::fs::symlink(found.trim(), folder.join("git")).expect("link");
    folder.to_string_lossy().into_owned()
}

/// The contract of E44: a session starts with `brief --advance`, and a red run stands at the top
/// of it for as long as it is red. A brief read again asks nothing over the network.
#[test]
fn a_red_run_stands_in_the_brief_a_session_starts_with() {
    let dir = scratch("brief-ci");
    let (config, path) = red_by_hand(&dir);
    let run = |args: &[&str]| {
        let out = with_path(&dir, &config, &path, args);
        assert!(out.status.success(), "{args:?} {out:?}");
        text(&out.stdout)
    };
    run(&["diff"]);
    run(&["brief", "rp"]);
    assert!(!dir.join("asked.txt").exists(), "gh was asked");
    for _ in 0..2 {
        let brief = run(&["brief", "rp", "--advance"]);
        let second = brief.lines().nth(1).expect("two lines");
        assert!(second.starts_with("CI red  check by hand: "), "{brief}");
        assert!(!brief.contains("on a push"), "{brief}");
    }

    // Nothing else changed, and still a session is told that it does not know of CI.
    let out = with_path(
        &dir,
        &config,
        &git_only(&dir),
        &["brief", "rp", "--advance"],
    );
    let brief = text(&out.stdout);
    assert!(
        brief.contains("\nCI cannot be read: could not run gh"),
        "{out:?}"
    );
    std::fs::remove_dir_all(&dir).expect("cleanup");
}

/// The contract of E42c: the page reads what `scripts/measure.sh` saved, names the file, and
/// runs nothing. A link in place of the folder is not followed.
#[test]
fn health_shows_the_last_saved_measurement_with_its_file() {
    let dir = scratch("health-measured");
    let (config, path) = red_by_hand(&dir);
    let page = |args: &[&str]| text(&with_path(&dir, &config, &path, args).stdout);
    assert!(page(&["health"]).contains("not measured"));
    let saved = dir.join("repo/lab/measure");
    std::fs::create_dir_all(&saved).expect("folder");
    let result =
        "at 2020-01-01T00:00:00Z\ncommit abc\nclean_build_ms 35210\ntests_ms 900\nfailed 0\n";
    std::fs::write(saved.join("last.txt"), result).expect("result");
    let got = page(&["health"]);
    assert!(
        got.contains("clean build 35.2 s, after one edit not measured, tests 0.9 s"),
        "{got}"
    );
    assert!(
        got.contains("over two weeks: measure again; commit abc, lab/measure/last.txt"),
        "{got}"
    );
    let json = page(&["health", "--json"]);
    assert!(json.contains("\"clean_build_ms\": 35210"), "{json}");
    assert!(json.contains("\"rebuild_ms\": null"), "{json}");
    let aside = dir.join("aside");
    std::fs::rename(&saved, &aside).expect("moved");
    std::os::unix::fs::symlink(&aside, &saved).expect("link");
    assert!(page(&["health"]).contains("not measured:"));
    std::fs::remove_dir_all(&dir).expect("cleanup");
}
