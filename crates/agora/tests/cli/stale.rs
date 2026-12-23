//! `agora check` asks about a description that its crate has outgrown.
use super::*;

#[test]
fn check_asks_about_an_outgrown_description_until_it_is_reworded() {
    let dir = scratch("stale");
    let _ = std::fs::remove_dir_all(&dir);
    let root = workspace(&dir, "one", "solid", "f");
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).expect("manifest");
    let write = |says: &str, opens: &str| {
        let text = format!("{manifest}description = \"{says}\"\n");
        std::fs::write(root.join("Cargo.toml"), text).expect("manifest");
        std::fs::write(root.join("src/lib.rs"), format!("//! {opens}\n")).expect("source");
    };
    let git = |args: &[&str]| {
        let done = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(&root)
            .status();
        assert!(done.expect("git runs").success(), "git {args:?}");
    };
    let commit = || {
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "step"]);
    };
    let config = config_of(&dir, &[("one", root.as_path(), false)]);
    // The findings of the `stale` rule, and how many findings fail the check.
    let ask = || {
        let out = run(&config, None, &["check", "--json"]);
        let v = agora_model::agora_json::parse_bytes(&out.stdout).expect("valid JSON");
        let found = v.get("findings").and_then(|f| f.as_array()).expect("list");
        let text = |f: &agora_model::Value, key: &str| {
            f.get(key)
                .and_then(|v| v.as_str())
                .expect("text")
                .to_string()
        };
        let stale: Vec<_> = found
            .iter()
            .filter(|f| text(f, "check") == "stale")
            .map(|f| [text(f, "level"), text(f, "subject"), text(f, "message")])
            .collect();
        (stale, v.get("fail").and_then(|n| n.as_u64()))
    };

    write("Flat faces", "Flat faces.");
    git(&["init", "-q", "-b", "main"]);
    let (stale, fail) = ask();
    assert!(stale.is_empty(), "no commit yet: {stale:?}");
    commit();
    assert!(ask().0.is_empty());

    write("Flat faces", "Flat faces, arcs and cylinders.");
    commit();
    let (stale, still) = ask();
    let [[level, subject, message]] = &stale[..] else {
        panic!("one finding: {stale:?}");
    };
    assert_eq!(
        (level.as_str(), subject.as_str()),
        ("warn", "crate:one/solid")
    );
    assert!(message.contains("also says: arcs, cylinders."), "{message}");
    assert_eq!(fail, still, "the question never fails a run");

    write("Flat and round faces", "Flat faces, arcs and cylinders.");
    commit();
    assert!(ask().0.is_empty());
    std::fs::remove_dir_all(&dir).expect("cleanup");
}
