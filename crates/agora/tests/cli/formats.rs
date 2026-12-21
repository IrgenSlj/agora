//! Formats on the map: declared in the configuration, shown, checked, logged and published
//! only when every crate they name is public.

use super::*;

/// The fixture's `greeting` format: alpha writes it and `reader` reads it.
fn greeting(reader: &str) -> String {
    format!(
        r#","formats":[{{"id":"greeting","name":"Greeting text","v":1,"writers":["fx/alpha"],"readers":["{reader}"]}}]"#
    )
}

#[test]
fn a_changed_reader_shows_in_diff() {
    let dir = scratch("format-diff");
    let state = dir.join("state");
    let _ = std::fs::remove_dir_all(&state);
    let config = config_with(&dir, &greeting("fx/beta"));
    let first = run(&config, Some(&state), &["diff", "--plain"]);
    assert_eq!(first.status.code(), Some(0), "{}", text(&first.stderr));
    let config = config_with(&dir, &greeting("fx/alpha"));
    let second = run(&config, Some(&state), &["diff", "--json"]);
    let out = text(&second.stdout);
    assert_eq!(second.status.code(), Some(0), "{}", text(&second.stderr));
    for want in [
        "format:greeting@1",
        "format.reader",
        "crate:fx/alpha",
        "crate:fx/beta",
    ] {
        assert!(out.contains(want), "{want}: {out}");
    }
    assert!(
        !out.contains("format.writer"),
        "the writer did not change: {out}"
    );
}

#[test]
fn show_finds_a_format_by_id_and_names_its_ends() {
    let dir = scratch("format-show");
    let config = config_with(&dir, &greeting("fx/beta"));
    let out = run(&config, None, &["show", "--plain", "greeting@1", "beta"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let out = text(&out.stdout);
    assert!(out.contains("Greeting text  v1"), "{out}");
    assert!(out.contains("WRITERS  ■ fx/alpha"), "{out}");
    assert!(out.contains("READS    ◇ greeting@1"), "{out}");
    let missing = run(&config, None, &["show", "greeting@2"]);
    assert!(text(&missing.stderr).contains("close names: greeting@1"));
}

#[test]
fn check_warns_on_a_format_with_no_reader_or_a_missing_crate() {
    let dir = scratch("format-check");
    let config = config_with(
        &dir,
        r#","formats":[{"id":"lonely","name":"Lonely","v":1,"writers":["fx/alpha","fx/gone"]}]"#,
    );
    let out = run(&config, None, &["check", "--plain"]);
    let out = text(&out.stdout);
    assert!(out.contains("\nformats\n  lonely@1\n"), "{out}");
    assert!(out.contains("lonely@1 has no reader."), "{out}");
    assert!(
        out.contains("lonely@1 names fx/gone as a writer, but the map has no such crate."),
        "{out}"
    );
    assert!(!out.contains("has no writer"), "{out}");
}

#[test]
fn a_format_that_names_an_unknown_repository_is_a_configuration_error() {
    let dir = scratch("format-config");
    let config = config_with(&dir, &greeting("nowhere/beta"));
    let out = run(&config, None, &["status"]);
    assert_eq!(out.status.code(), Some(1));
    let err = text(&out.stderr);
    assert!(
        err.contains("formats[0].readers[0]: nowhere is not a repository in repos"),
        "{err}"
    );
}

#[test]
fn a_format_with_a_private_crate_stays_out_of_public_output() {
    let dir = scratch("format-public");
    let open = workspace(&dir, "open", "maker", "make");
    let closed = workspace(&dir, "closed", "hidden", "hidden_item");
    let config = config_of(&dir, &[("open", &open, true), ("closed", &closed, false)]);
    let base = std::fs::read_to_string(&config).expect("config");
    let formats = r#","formats":[
        {"id":"shared-shape","name":"Shared shape","v":1,"writers":["open/maker"]},
        {"id":"leaky-shape","name":"Leaky shape","v":1,"writers":["open/maker"],"readers":["closed/hidden"]}]}"#;
    std::fs::write(
        &config,
        format!("{}{formats}", base.trim_end().trim_end_matches('}')),
    )
    .expect("formats");
    let state = dir.join("state");
    for args in PUBLIC {
        let out = run(&config, Some(&state), args);
        assert!(out.status.success(), "{args:?}: {}", text(&out.stderr));
        let out = text(&out.stdout);
        for hidden in ["leaky", "closed", "hidden"] {
            assert!(!out.contains(hidden), "{args:?} leaked {hidden}: {out}");
        }
        if args == ["catalogue"] {
            assert!(out.contains(r#""id":"shared-shape""#), "{out}");
        }
    }
    let private = run(&config, Some(&state), &["map", "--json"]);
    assert!(text(&private.stdout).contains("format:leaky-shape@1"));
}

#[test]
fn the_brief_names_a_format_whose_reader_changed() {
    let dir = scratch("format-brief");
    let state = dir.join("state");
    let _ = std::fs::remove_dir_all(&state);
    for reader in ["fx/beta", "fx/alpha"] {
        let config = config_with(&dir, &greeting(reader));
        let diff = run(&config, Some(&state), &["diff", "--plain"]);
        assert_eq!(diff.status.code(), Some(0), "{}", text(&diff.stderr));
    }
    let config = config_with(&dir, &greeting("fx/alpha"));
    let args = ["brief", "fx", "--since", "1", "--through", "2"];
    let out = run(&config, Some(&state), &args);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let out = text(&out.stdout);
    assert!(
        out.contains("\nFormats\n  greeting@1  reader added fx/alpha; reader dropped fx/beta\n"),
        "{out}"
    );
}
