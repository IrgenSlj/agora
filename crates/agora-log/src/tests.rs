//! Tests of the log: its lines, its chain, its locks and its patches.
use super::*;
use agora_model::json;
use std::sync::atomic::{AtomicUsize, Ordering};

pub(crate) struct Temp(pub(crate) PathBuf);

impl Temp {
    pub(crate) fn new() -> Temp {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "agora-log-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).expect("temp dir");
        Temp(dir)
    }

    fn log(&self) -> PathBuf {
        self.0.join("log.jsonl")
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fact(subject: &str, key: &str, value: Value, at: &str) -> Fact {
    Fact::new(subject, key, value, "test", at)
}

fn scan() -> Vec<Fact> {
    vec![
        fact("crate:r/a", "cargo.version", json!("0.1.0"), "t1"),
        fact("crate:r/a", "cargo.uses", json!("b"), "t1"),
        fact("crate:r/a", "cargo.uses", json!("c"), "t1"),
    ]
}

fn write_first(t: &Temp) -> Log {
    let mut log = Log::open(&t.log()).expect("open");
    let change = log.changes(&scan());
    log.append(change, "2026-01-01T00:00:00Z").expect("append");
    log
}

#[test]
fn the_first_entry_holds_every_fact() {
    let t = Temp::new();
    let mut log = Log::open(&t.log()).expect("open");
    let change = log.changes(&scan());
    assert_eq!(change.added.len(), 3);
    let entry = log
        .append(change, "2026-01-01T00:00:00Z")
        .expect("append")
        .expect("an entry");
    assert_eq!(entry.seq, 1);
    assert_eq!(entry.prev, "");
    assert_eq!(entry.hash.len(), 64);
    let text = fs::read_to_string(t.log()).expect("read");
    assert_eq!(text.lines().count(), 1);
    assert!(text.ends_with('\n'));
    assert!(!t.0.join("log.jsonl.lock").exists());
    assert_eq!(Log::open(&t.log()).expect("reopen").facts().len(), 3);
}

#[test]
fn a_rescan_with_no_change_appends_nothing() {
    let t = Temp::new();
    let mut log = write_first(&t);
    let later: Vec<Fact> = scan()
        .into_iter()
        .map(|mut f| {
            f.at = "t2".into();
            f
        })
        .collect();
    let change = log.changes(&later);
    assert!(change.is_empty());
    assert!(log.append(change, "x").expect("append").is_none());
    assert_eq!(
        fs::read_to_string(t.log()).expect("read").lines().count(),
        1
    );
}

#[test]
fn a_value_change_is_one_removed_and_one_added() {
    let t = Temp::new();
    let mut log = write_first(&t);
    let mut now = scan();
    now[0].value = json!("0.2.0");
    let change = log.changes(&now);
    assert_eq!(change.removed.len(), 1);
    assert_eq!(change.added.len(), 1);
    assert_eq!(change.removed[0].value, json!("0.1.0"));
    assert_eq!(change.added[0].value, json!("0.2.0"));
    let entry = log
        .append(change, "2026-01-02T00:00:00Z")
        .expect("append")
        .expect("an entry");
    assert_eq!(entry.seq, 2);
    assert_eq!(entry.prev, log.entries()[0].hash);
    let again = Log::open(&t.log()).expect("reopen");
    assert_eq!(again.entries().len(), 2);
    assert!(again.changes(&now).is_empty());
}

#[test]
fn changes_are_sorted() {
    let t = Temp::new();
    let log = Log::open(&t.log()).expect("open");
    let mut now = scan();
    now.reverse();
    let change = log.changes(&now);
    let keys: Vec<_> = change
        .added
        .iter()
        .map(|f| (f.key.as_str(), agora_json::to_canonical(&f.value)))
        .collect();
    assert_eq!(
        keys,
        vec![
            ("cargo.uses", "\"b\"".to_string()),
            ("cargo.uses", "\"c\"".to_string()),
            ("cargo.version", "\"0.1.0\"".to_string()),
        ]
    );
}

#[test]
fn an_edited_value_is_found_on_its_line() {
    let t = Temp::new();
    let mut log = write_first(&t);
    let mut now = scan();
    now.push(fact("crate:r/a", "cargo.edition", json!("2024"), "t"));
    let change = log.changes(&now);
    log.append(change, "2026-01-02T00:00:00Z").expect("append");
    let text = fs::read_to_string(t.log()).expect("read");
    let edited = text.replacen("2024", "2021", 1);
    assert_ne!(text, edited);
    fs::write(t.log(), edited).expect("write");
    match Log::open(&t.log()) {
        Err(LogError::BadHash { line }) => assert_eq!(line, 2),
        other => panic!("expected a bad hash, got {other:?}"),
    }
}

#[test]
fn a_broken_prev_is_found() {
    let t = Temp::new();
    let log = write_first(&t);
    let wrong = Entry::new(
        2,
        "2026-01-02T00:00:00Z",
        "not the previous hash",
        Change {
            added: vec![fact("crate:r/a", "cargo.edition", json!("2024"), "t")],
            removed: vec![],
        },
    );
    let mut text = fs::read_to_string(t.log()).expect("read");
    text.push_str(&wrong.to_line());
    text.push('\n');
    fs::write(t.log(), text).expect("write");
    assert_eq!(log.entries().len(), 1);
    match Log::open(&t.log()) {
        Err(LogError::BadPrev { line }) => assert_eq!(line, 2),
        other => panic!("expected a broken prev, got {other:?}"),
    }
}

#[test]
fn a_gap_in_seq_is_found() {
    let t = Temp::new();
    let log = write_first(&t);
    let skip = Entry::new(
        3,
        "2026-01-02T00:00:00Z",
        &log.entries()[0].hash,
        Change::default(),
    );
    let mut text = fs::read_to_string(t.log()).expect("read");
    text.push_str(&skip.to_line());
    text.push('\n');
    fs::write(t.log(), text).expect("write");
    match Log::open(&t.log()) {
        Err(LogError::BadSeq {
            line: 2,
            expected: 2,
            found: 3,
        }) => {}
        other => panic!("expected a gap, got {other:?}"),
    }
}

#[test]
fn a_torn_tail_is_reported_and_left_alone() {
    let t = Temp::new();
    write_first(&t);
    let mut text = fs::read_to_string(t.log()).expect("read");
    text.push_str("{\"v\":1,\"seq\":2");
    fs::write(t.log(), &text).expect("write");
    match Log::open(&t.log()) {
        Err(LogError::Torn { line }) => assert_eq!(line, 2),
        other => panic!("expected a torn write, got {other:?}"),
    }
    assert_eq!(fs::read_to_string(t.log()).expect("read"), text);
}

#[test]
fn garbage_names_its_line() {
    let t = Temp::new();
    fs::write(t.log(), "not json\n").expect("write");
    match Log::open(&t.log()) {
        Err(LogError::BadLine { line, .. }) => assert_eq!(line, 1),
        other => panic!("expected a bad line, got {other:?}"),
    }
}

#[test]
fn an_existing_lock_stops_the_write() {
    let t = Temp::new();
    let mut log = Log::open(&t.log()).expect("open");
    let lock = t.0.join("log.jsonl.lock");
    fs::write(&lock, "").expect("lock");
    let change = log.changes(&scan());
    let err = log
        .append(change, "2026-01-01T00:00:00Z")
        .expect_err("locked");
    assert!(matches!(err, LogError::Locked { .. }));
    assert!(err.to_string().contains("log.jsonl.lock"));
    assert!(err.to_string().contains("delete"));
    assert!(!t.log().exists());
    assert!(lock.exists());
}

#[test]
fn the_lock_is_removed_after_an_error() {
    let t = Temp::new();
    write_first(&t);
    let mut stale = Log::open(&t.log()).expect("open");
    write_first_again(&t);
    let change = stale.changes(&[]);
    let err = stale.append(change, "x").expect_err("changed");
    assert!(matches!(err, LogError::Changed { .. }));
    assert!(!t.0.join("log.jsonl.lock").exists());
}

#[test]
fn a_change_that_does_not_fit_writes_nothing_and_leaves_the_log_usable() {
    let t = Temp::new();
    let ghost = fact("crate:r/ghost", "cargo.version", json!("9"), "t");
    let new = fact("crate:r/a", "cargo.edition", json!("2024"), "t");
    let mut empty = Log::open(&t.log()).expect("open");
    let missing = Change {
        added: vec![],
        removed: vec![ghost.clone()],
    };
    empty.append(missing, "x").expect_err("nothing to remove");
    assert!(!t.log().exists());

    let mut log = write_first(&t);
    let bytes = fs::read(t.log()).expect("read");
    let held = scan();
    let bad = [
        (vec![], vec![held[0].clone(), ghost]),
        (vec![], vec![held[0].clone(), held[0].clone()]),
        (vec![new.clone(), new.clone()], vec![held[0].clone()]),
        (vec![held[1].clone()], vec![held[0].clone()]),
    ];
    for (added, removed) in bad {
        let err = log.append(Change { added, removed }, "x");
        assert!(matches!(err, Err(LogError::Inconsistent { line: 2, .. })));
        assert_eq!(fs::read(t.log()).expect("read"), bytes);
        assert_eq!(log.facts().len(), 3);
    }
    let swap = Change {
        added: vec![new, held[0].clone()],
        removed: vec![held[0].clone()],
    };
    log.append(swap, "x").expect("append").expect("an entry");
    let again = Log::open(&t.log()).expect("reopen");
    assert_eq!((again.entries().len(), again.facts()), (2, log.facts()));
}

#[test]
fn a_log_replaced_by_one_of_the_same_length_is_refused() {
    let t = Temp::new();
    let mut stale = write_first(&t);
    let text = fs::read_to_string(t.log()).expect("read");
    fs::remove_file(t.log()).expect("remove");
    let mut other = Log::open(&t.log()).expect("open");
    let change = other.changes(&scan());
    other
        .append(change, "2026-01-09T00:00:00Z")
        .expect("append");
    let swapped = fs::read_to_string(t.log()).expect("read");
    assert_eq!(text.len(), swapped.len());
    let err = stale.append(stale.changes(&[]), "x").expect_err("changed");
    assert!(matches!(err, LogError::Changed { .. }));
    assert_eq!(fs::read_to_string(t.log()).expect("read"), swapped);
}

fn write_first_again(t: &Temp) {
    let mut other = Log::open(&t.log()).expect("open");
    let mut now = scan();
    now.pop();
    let change = other.changes(&now);
    other
        .append(change, "2026-01-03T00:00:00Z")
        .expect("append");
}

/// A scan holding one long list, so a small change to it shows in the line's size.
fn list_scan(names: &[&str]) -> Vec<Fact> {
    let items: Vec<Value> = names
        .iter()
        .map(|n| {
            Value::Object(
                Object::new()
                    .with("kind", "fn")
                    .with("name", *n)
                    .with("path", "src/lib.rs"),
            )
        })
        .collect();
    let mut facts = scan();
    facts.push(fact("crate:r/a", "rust.items", Value::Array(items), "t1"));
    facts
}

fn names(count: usize) -> Vec<String> {
    (0..count).map(|n| format!("item_number_{n:03}")).collect()
}

/// A log of two entries: a list of 100 items, then one item put in the middle.
fn write_patched(t: &Temp) -> (Vec<Fact>, Vec<Fact>) {
    let before = names(100);
    let mut after = before.clone();
    after.insert(50, "a_new_item".into());
    let first = list_scan(&before.iter().map(String::as_str).collect::<Vec<_>>());
    let second = list_scan(&after.iter().map(String::as_str).collect::<Vec<_>>());
    let mut log = Log::open(&t.log()).expect("open");
    log.append(log.changes(&first), "2026-01-01T00:00:00Z")
        .expect("append");
    log.append(log.changes(&second), "2026-01-02T00:00:00Z")
        .expect("append");
    (first, second)
}

#[test]
fn a_changed_list_is_stored_as_a_patch() {
    let t = Temp::new();
    let (_, second) = write_patched(&t);
    let text = fs::read_to_string(t.log()).expect("read");
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[0].starts_with(r#"{"v":1,"#), "{}", lines[0]);
    assert!(lines[1].starts_with(r#"{"v":2,"#), "{}", lines[1]);
    assert!(lines[1].contains(r#""changed":[{"#), "{}", lines[1]);
    assert!(lines[1].contains("a_new_item"));
    assert!(!lines[1].contains("item_number_049"), "{}", lines[1]);
    assert!(lines[1].len() < lines[0].len() / 5, "{}", lines[1].len());
    let again = Log::open(&t.log()).expect("reopen");
    assert!(again.changes(&second).is_empty());
    let entry = &again.entries()[1];
    assert_eq!(entry.removed.len(), 1);
    assert_eq!(entry.added.len(), 1);
    assert_eq!(entry.added[0].value.as_array().map(Vec::len), Some(101));
    assert_eq!(entry.removed[0].value.as_array().map(Vec::len), Some(100));
}

#[test]
fn the_facts_before_a_patch_come_back() {
    let t = Temp::new();
    let (first, _) = write_patched(&t);
    let log = Log::open(&t.log()).expect("open");
    let mut expected = first;
    sort_facts(&mut expected);
    assert_eq!(log.facts_at(1).expect("entry 1"), expected);
}

#[test]
fn an_entry_with_no_list_change_stays_version_1() {
    let t = Temp::new();
    write_patched(&t);
    let mut log = Log::open(&t.log()).expect("open");
    let mut now = list_scan(&[]);
    now.retain(|f| f.key != "rust.items");
    now[0].value = json!("0.2.0");
    let mut facts = log.facts();
    facts.retain(|f| f.key == "rust.items");
    now.extend(facts);
    log.append(log.changes(&now), "2026-01-03T00:00:00Z")
        .expect("append");
    let text = fs::read_to_string(t.log()).expect("read");
    let third = text.lines().nth(2).expect("a third line");
    assert!(third.starts_with(r#"{"v":1,"#), "{third}");
    assert!(!third.contains("changed"));
}

#[test]
fn a_list_held_twice_is_stored_whole() {
    let t = Temp::new();
    let list = |n: &str| fact("crate:r/a", "rust.items", json!([n]), "t1");
    let mut log = Log::open(&t.log()).expect("open");
    log.append(log.changes(&[list("x"), list("y")]), "a")
        .expect("append");
    log.append(log.changes(&[list("x"), list("z")]), "b")
        .expect("append");
    let text = fs::read_to_string(t.log()).expect("read");
    let second = text.lines().nth(1).expect("a second line");
    assert!(second.starts_with(r#"{"v":1,"#), "{second}");
    assert!(Log::open(&t.log()).is_ok());
}

/// Rewrites line 2 with `edit` and a fresh hash, so only the patch's meaning is wrong.
fn rewrite_second(t: &Temp, edit: impl Fn(&mut Object)) {
    let text = fs::read_to_string(t.log()).expect("read");
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let Value::Object(mut o) = agora_json::parse(&lines[1]).expect("json") else {
        panic!("not an object");
    };
    o.remove("hash");
    edit(&mut o);
    let hash = hash_of(&o);
    lines[1] = agora_json::to_string(&Value::Object(o.with("hash", hash)));
    fs::write(t.log(), lines.join("\n") + "\n").expect("write");
}

#[test]
fn a_patch_that_does_not_fit_names_its_line() {
    let t = Temp::new();
    write_patched(&t);
    rewrite_second(&t, |o| {
        let Some(Value::Array(changed)) = o.remove("changed") else {
            panic!("no changed");
        };
        let mut c = changed[0].as_object().expect("object").clone();
        c.insert("patch", agora_json::parse("[[999,1,[]]]").expect("json"));
        o.insert("changed", Value::Array(vec![Value::Object(c)]));
    });
    match Log::open(&t.log()) {
        Err(LogError::Inconsistent { line: 2, reason }) => {
            assert!(reason.contains("does not fit"), "{reason}");
        }
        other => panic!("expected line 2 to be refused, got {other:?}"),
    }
}

#[test]
fn a_patch_with_its_fact_also_whole_is_refused() {
    let t = Temp::new();
    write_patched(&t);
    rewrite_second(&t, |o| {
        let whole = fact("crate:r/a", "rust.items", json!([]), "t9");
        o.insert("added", Value::Array(vec![whole.to_json()]));
    });
    assert!(matches!(
        Log::open(&t.log()),
        Err(LogError::Inconsistent { line: 2, .. })
    ));
}

#[test]
fn one_changed_byte_in_a_patch_fails_the_hash() {
    let t = Temp::new();
    write_patched(&t);
    let text = fs::read_to_string(t.log()).expect("read");
    fs::write(t.log(), text.replacen("a_new_item", "a_new_iteM", 1)).expect("write");
    assert!(matches!(
        Log::open(&t.log()),
        Err(LogError::BadHash { line: 2 })
    ));
}

#[test]
fn the_newest_state_that_held_a_removed_subject_is_found() {
    let t = Temp::new();
    let mut log = Log::open(&t.log()).expect("log");
    let gone = fact("crate:r/gone", "cargo.targets", json!(["lib"]), "t");
    let stays = fact("crate:r/stays", "cargo.targets", json!(["lib"]), "t");
    let lines = fact("crate:r/stays", "rust.lines", json!(3), "t");
    for (added, removed) in [
        (vec![gone.clone(), stays], vec![]),
        (vec![lines], vec![]),
        (vec![], vec![gone]),
    ] {
        log.append(Change { added, removed }, "t").expect("append");
    }
    let held = ["gone", "stays", "never"].map(|c| log.last_held(&format!("crate:r/{c}"), "cargo."));
    assert_eq!(held, [Some(2), Some(3), None]);
}
