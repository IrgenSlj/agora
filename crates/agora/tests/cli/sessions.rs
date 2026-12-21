//! Session records: what is read only after a grant, what spend counts, and how grants end.

use super::*;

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
fn sessions_measure_context_and_tool_text_without_echoing_results() {
    use agora_model::agora_json::{self, Value};
    let (records, config, state) = sessions_setup("sessions-metrics");
    let file = records.join("proj-a/s2.jsonl");
    let mut lines = std::fs::read_to_string(&file).unwrap();
    lines.push_str(concat!(
        r#"{"type":"assistant","sessionId":"s2-second-session","requestId":"early","timestamp":"2026-12-16T14:00:01.000Z","message":{"usage":{"input_tokens":10}}}"#, "\n",
        r#"{"type":"assistant","sessionId":"s2-second-session","requestId":"missing","message":{"usage":{"output_tokens":5}}}"#, "\n",
        r#"{"type":"user","sessionId":"s2-second-session","message":{"content":[{"type":"tool_result","tool_use_id":"t10","content":[{"type":"text","text":"ø"},{"type":"image","text":"IGNORED"}]},{"type":"tool_result","tool_use_id":"t15","content":"HIDDEN"}]}}"#, "\n",
    ));
    std::fs::write(file, lines).unwrap();
    let allow = records.to_str().unwrap();
    let result = run(
        &config,
        Some(&state),
        &["sessions", "--allow", allow, "--json"],
    );
    let table = run(&config, Some(&state), &["sessions", "--allow", allow]);
    for out in [&result, &table] {
        assert!(out.status.success());
        for stream in [&out.stdout, &out.stderr] {
            let body = text(stream);
            assert!(!body.contains("HIDDEN") && !body.contains("IGNORED"));
        }
    }
    let report = agora_json::parse_bytes(&result.stdout).unwrap();
    let s = &report.get("sessions").unwrap().as_array().unwrap()[1];
    let expected =
        agora_json::parse(r#"{"requests":2,"first":10,"mean":6165,"peak":12320}"#).unwrap();
    assert_eq!(s.get("context"), Some(&expected));
    let bytes = s.get("tool_output_bytes").unwrap();
    assert_eq!(bytes.get("Read").and_then(Value::as_u64), Some(2));
    assert_eq!(bytes.get("Bash").and_then(Value::as_u64), Some(6));
    let table = text(&table.stdout);
    assert!(
        table.contains("Read 25%") && table.contains("Bash 75%"),
        "{table}"
    );
    assert!(!state.join("sessions-grants.json").exists());
}

#[test]
fn sessions_use_fixed_output_labels_and_distinguish_unknown_context_from_zero() {
    use agora_model::agora_json::{self, Value};
    let (records, config, state) = sessions_setup("sessions-partial");
    let file = records.join("proj-a/s2.jsonl");
    let records_text = std::fs::read_to_string(&file).unwrap();
    let start = records_text.lines().next().unwrap();
    std::fs::write(file, format!("{start}\n{}", r#"{"type":"user","sessionId":"s2-second-session","message":{"content":[{"type":"tool_result","tool_use_id":"u","content":"abc"},{"type":"tool_result","tool_use_id":"orphan","content":"x"}]}}
{"type":"assistant","sessionId":"s2-second-session","message":{"content":[{"type":"tool_use","id":"u","name":"odd\u001b[0m"}]}}"#)).unwrap();
    grant(&state, &records);
    let json = run(&config, Some(&state), &["sessions", "--json"]);
    let report = agora_json::parse_bytes(&json.stdout).unwrap();
    let s = &report.get("sessions").unwrap().as_array().unwrap()[1];
    assert_eq!(s.get("context"), Some(&Value::Null));
    let bytes = s.get("tool_output_bytes").unwrap();
    assert_eq!(bytes.get("Other").and_then(Value::as_u64), Some(3));
    assert_eq!(bytes.get("Unmatched").and_then(Value::as_u64), Some(1));
    let table = run(&config, Some(&state), &["sessions"]);
    let table = text(&table.stdout);
    assert!(!table.contains("odd") && table.contains("Other 75%"));
}
