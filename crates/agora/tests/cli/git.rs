//! Git, as agora starts it: always in the mapped folder, and never a program that a mapped
//! repository names in its own settings.
use super::*;

fn git(dir: &Path, args: &[&str]) {
    let done = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .status();
    assert!(done.expect("git runs").success(), "git {args:?}");
}

/// A committed one-crate repository at `dir/name`.
fn repository(dir: &Path, name: &str) -> PathBuf {
    let root = workspace(dir, name, name, "f");
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "one"]);
    root
}

fn fresh(name: &str) -> PathBuf {
    let dir = scratch(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

/// Git tells its hooks which repository they run for. Agora, started by a hook, still reads
/// the folders it maps.
#[test]
fn inside_a_hook_agora_reads_the_mapped_repository() {
    let dir = fresh("hook");
    let (mapped, other) = (repository(&dir, "mapped"), repository(&dir, "other"));
    git(&mapped, &["checkout", "-q", "-b", "mine"]);
    git(
        &mapped,
        &["remote", "add", "origin", "https://example.invalid/mapped"],
    );
    git(
        &other,
        &["remote", "add", "origin", "https://example.invalid/other"],
    );
    let config = config_of(&dir, &[("mapped", mapped.as_path(), false)]);
    let ask = |hook: bool| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_agora"));
        cmd.args(["status", "--json"]).env("AGORA_CONFIG", &config);
        if hook {
            cmd.env("GIT_DIR", other.join(".git"))
                .env("GIT_WORK_TREE", &other)
                .env("GIT_INDEX_FILE", other.join(".git/index"))
                .env("GIT_PREFIX", "");
        }
        let out = cmd.output().expect("agora runs");
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).expect("text")
    };
    let plain = ask(false);
    assert!(plain.contains("mine"), "{plain}");
    assert_eq!(ask(true), plain);
    std::fs::remove_dir_all(dir).expect("cleanup");
}

/// A program that writes in the first path that it was started, at the second.
#[cfg(unix)]
fn trap(dir: &Path) -> (PathBuf, PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let (mark, trap) = (dir.join("started"), dir.join("trap"));
    let script = format!("#!/bin/sh\necho \"$0 $*\" >> '{}'\n", mark.display());
    std::fs::write(&trap, script).expect("script");
    std::fs::set_permissions(&trap, PermissionsExt::from_mode(0o755)).expect("runs");
    (mark, trap)
}

/// Each setting below names a program that Git starts while it compares, shows or looks for
/// changes. They stand in the mapped repository's own `.git/config`.
#[cfg(unix)]
#[test]
fn no_program_named_by_a_mapped_repository_starts() {
    let dir = fresh("named");
    let root = repository(&dir, "mapped");
    let (mark, trap) = trap(&dir);
    let hooks = dir.join("hooks");
    std::fs::create_dir_all(&hooks).expect("hooks");
    std::fs::copy(&trap, hooks.join("post-index-change")).expect("hook");
    std::fs::write(root.join(".gitattributes"), "* filter=named diff=named\n").expect("write");
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "two"]);
    let trap = trap.to_str().expect("text");
    for (key, value) in [
        ("core.fsmonitor", trap),
        ("core.hooksPath", hooks.to_str().expect("text")),
        ("core.pager", trap),
        ("filter.named.clean", trap),
        ("filter.named.smudge", trap),
        ("filter.named.required", "true"),
        ("diff.external", trap),
        ("diff.named.textconv", trap),
        ("diff.named.command", trap),
        ("log.showSignature", "true"),
        ("gpg.program", trap),
    ] {
        git(&root, &["config", key, value]);
    }
    // The same length: only its contents can tell Git that it changed.
    let source = std::fs::read_to_string(root.join("src/lib.rs")).expect("source");
    std::fs::write(root.join("src/lib.rs"), source.replace("f()", "g()")).expect("write");
    let _ = std::fs::remove_file(&mark);
    let config = config_of(&dir, &[("mapped", root.as_path(), true)]);
    let state = dir.join("state");
    for args in [
        &["status"][..],
        &["check"],
        &["check", "--policy", "home"],
        &["diff"],
        &["touched", "mapped"],
        &["brief", "mapped"],
    ] {
        let out = run(&config, Some(&state), args);
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(!said.contains("not complete"), "{args:?}: {said}");
        let started = std::fs::read_to_string(&mark).unwrap_or_default();
        assert_eq!(started, "", "agora {args:?} started a program");
    }
    let out = run(&config, None, &["status", "--json"]);
    let told = String::from_utf8(out.stdout).expect("text");
    assert!(told.contains("\"changes\": 1"), "{told}");
    std::fs::remove_dir_all(dir).expect("cleanup");
}

/// A toolchain file with a path names the folder that `cargo` itself is started from, and Cargo's
/// own settings name a compiler. Both stand in the mapped folder.
#[cfg(unix)]
#[test]
fn no_cargo_named_by_a_mapped_repository_starts() {
    let dir = fresh("toolchain");
    let root = repository(&dir, "mapped");
    let (mark, trap) = trap(&dir);
    let bin = dir.join("theirs/bin");
    std::fs::create_dir_all(&bin).expect("bin");
    for name in ["cargo", "rustc"] {
        std::fs::copy(&trap, bin.join(name)).expect("program");
    }
    let theirs = dir.join("theirs");
    let file = format!("[toolchain]\npath = \"{}\"\n", theirs.display());
    std::fs::write(root.join("rust-toolchain.toml"), file).expect("write");
    std::fs::create_dir_all(root.join(".cargo")).expect("settings");
    let build = format!("[build]\nrustc = \"{}\"\n", trap.display());
    std::fs::write(root.join(".cargo/config.toml"), build).expect("write");
    let config = config_of(&dir, &[("mapped", root.as_path(), true)]);
    // This test was itself started by a `cargo` that fixed its toolchain for all it starts.
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_agora"))
        .arg("map")
        .env("AGORA_CONFIG", &config)
        .env_remove("RUSTUP_TOOLCHAIN")
        .output()
        .expect("runs");
    let started = std::fs::read_to_string(&mark).unwrap_or_default();
    assert_eq!(started, "", "agora started the folder's own program");
    let told = String::from_utf8_lossy(&out.stdout);
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success() && told.contains("mapped"),
        "{told}{said}"
    );
    std::fs::remove_dir_all(dir).expect("cleanup");
}

/// A partial copy lacks some contents, and Git fetches what a question needs through a program
/// that the copy's settings name. Agora says that it cannot read them.
#[cfg(unix)]
#[test]
fn a_missing_object_is_said_and_not_fetched() {
    let dir = fresh("partial");
    let root = repository(&dir, "mapped");
    let (mark, trap) = trap(&dir);
    let blob = Command::new("git")
        .args(["rev-parse", "HEAD:Cargo.toml"])
        .current_dir(&root)
        .output()
        .expect("git runs");
    let blob = String::from_utf8(blob.stdout).expect("text");
    let (folder, file) = blob.trim().split_at(2);
    std::fs::remove_file(root.join(".git/objects").join(folder).join(file)).expect("removed");
    for (key, value) in [
        ("core.repositoryFormatVersion", "1"),
        ("extensions.partialClone", "origin"),
        ("remote.origin.url", dir.to_str().expect("text")),
        ("remote.origin.promisor", "true"),
        ("remote.origin.uploadpack", trap.to_str().expect("text")),
    ] {
        git(&root, &["config", key, value]);
    }
    let config = config_of(&dir, &[("mapped", root.as_path(), true)]);
    let out = run(&config, None, &["check"]);
    let started = std::fs::read_to_string(&mark).unwrap_or_default();
    assert_eq!(started, "", "agora check started a program: {out:?}");
    assert!(!out.status.success(), "{out:?}");
    std::fs::remove_dir_all(dir).expect("cleanup");
}

/// A folder with `.git` that Git does not take for the top of a work tree: Git would look
/// further up, and answer for the repository around it.
#[test]
fn a_broken_git_folder_is_an_error_and_not_the_repository_around_it() {
    let dir = fresh("broken");
    let around = repository(&dir, "around");
    let inner = workspace(&around, "inner", "inner", "f");
    std::fs::create_dir_all(inner.join(".git")).expect("empty .git");
    let bare = repository(&dir, "bare");
    git(&bare, &["config", "core.bare", "true"]);
    for (name, root) in [("inner", inner), ("bare", bare)] {
        let config = config_of(&dir, &[(name, root.as_path(), false)]);
        let out = run(&config, None, &["check"]);
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{name}: {out:?}");
        assert!(said.contains("work tree"), "{name}: {said}");
    }
    std::fs::remove_dir_all(dir).expect("cleanup");
}
