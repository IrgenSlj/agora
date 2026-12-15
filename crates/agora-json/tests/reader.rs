//! Tests for agora-json.

use agora_json::{ErrorKind, Value, parse, parse_bytes};
use std::time::{Duration, Instant};

fn kind(text: &str) -> ErrorKind {
    parse(text)
        .expect_err(&format!("{text:?} should fail"))
        .kind
}

#[test]
fn accepts_the_grammar() {
    for good in [
        "null",
        "true",
        "false",
        "0",
        "-0",
        "12",
        "-1.5",
        "1e5",
        "1E+5",
        "1e-5",
        "0.5e0",
        "\"\"",
        "[]",
        "{}",
        " \t\r\n[ 1 , 2 ]\n",
        r#"{"a":{"b":[null,true]}}"#,
        r#""\" \\ \/ \b \f \n \r \t \u00e9""#,
    ] {
        assert!(parse(good).is_ok(), "{good:?}");
    }
}

#[test]
fn rejects_what_json_forbids() {
    for bad in [
        "",
        " ",
        "[1,]",
        "{\"a\":1,}",
        "[,1]",
        "{,}",
        "{'a':1}",
        "['a']",
        "// c\n1",
        "/* c */ 1",
        "[1 // c\n]",
        "01",
        "[01]",
        "-01",
        "+1",
        ".5",
        "5.",
        "-.5",
        "1.e5",
        "-",
        "1e",
        "1e+",
        "0x10",
        "NaN",
        "Infinity",
        "-Infinity",
        "nul",
        "tru",
        "True",
        "\u{feff}1",
        "\u{a0}1",
        "\u{b}1",
        "\u{c}1",
        "\"a\u{0}b\"",
        "\"a\nb\"",
        "\"a\tb\"",
        "\"\u{1f}\"",
        r#""\q""#,
        r#""\x41""#,
        r#""\u12""#,
        r#""\u12g4""#,
        r#""\u+123""#,
        "\"abc",
        "\"abc\\",
        "[1] 2",
        "1 1",
        "{\"a\" 1}",
        "{\"a\"}",
        "{1:2}",
        "[1 2]",
        "{",
        "[",
    ] {
        assert!(parse(bad).is_err(), "{bad:?} should fail");
    }
}

#[test]
fn error_kinds() {
    assert_eq!(kind("["), ErrorKind::UnexpectedEnd);
    assert_eq!(kind("[1,]"), ErrorKind::UnexpectedChar(']'));
    assert_eq!(kind("01"), ErrorKind::InvalidNumber);
    assert_eq!(kind("1."), ErrorKind::InvalidNumber);
    assert_eq!(kind("1e400"), ErrorKind::NumberOutOfRange);
    assert_eq!(kind("-1e999"), ErrorKind::NumberOutOfRange);
    assert_eq!(kind(r#""\q""#), ErrorKind::InvalidEscape);
    assert_eq!(kind("\"\u{1}\""), ErrorKind::ControlInString);
    assert_eq!(kind("1 2"), ErrorKind::TrailingContent);
    assert_eq!(
        kind(r#"{"a":1,"a":2}"#),
        ErrorKind::DuplicateKey("a".into())
    );
}

#[test]
fn underflow_is_accepted() {
    assert_eq!(parse("1e-400").unwrap().as_f64(), Some(0.0));
    assert_eq!(parse("5e-324").unwrap().as_f64(), Some(5e-324));
}

#[test]
fn numbers_read_exactly() {
    for (text, n) in [
        ("-0", -0.0),
        ("0.5", 0.5),
        ("1E+2", 100.0),
        ("1e-2", 0.01),
        ("123456789012345678901234567890", 1.2345678901234568e29),
    ] {
        assert_eq!(parse(text).unwrap().as_f64(), Some(n), "{text}");
    }
    assert!(parse("-0").unwrap().as_f64().unwrap().is_sign_negative());
}

#[test]
fn surrogates() {
    assert_eq!(
        parse(r#""\ud83d\ude00\u00e9""#).unwrap().as_str(),
        Some("\u{1f600}\u{e9}")
    );
    assert_eq!(
        parse(r#""\uD83D\uDE00""#).unwrap().as_str(),
        Some("\u{1f600}")
    );
    for bad in [
        r#""\ud800""#,
        r#""\udc00""#,
        r#""\udc00x""#,
        r#""\ud800x""#,
        r#""\ud800\u0041""#,
        r#""\ud800\ud800""#,
        r#""\ude00\ud83d""#,
    ] {
        assert_eq!(kind(bad), ErrorKind::LoneSurrogate, "{bad}");
    }
}

#[test]
fn duplicate_keys() {
    for bad in [
        r#"{"a":1,"a":2}"#,
        r#"{"a":{"b":1},"c":2,"a":3}"#,
        r#"[{"x":1,"y":2,"x":3}]"#,
        "{\"\\u0061\":1,\"a\":2}",
    ] {
        assert!(matches!(kind(bad), ErrorKind::DuplicateKey(_)), "{bad}");
    }
    assert!(parse(r#"{"a":{"a":1},"b":[{"a":1},{"a":2}]}"#).is_ok());
    let e = parse("{\n  \"a\": 1,\n  \"a\": 2\n}").unwrap_err();
    assert_eq!((e.line, e.column), (3, 3));
    assert_eq!(e.to_string(), "line 3, column 3: duplicate key \"a\"");
}

#[test]
fn error_places() {
    let e = parse("{\n  \"a\": [1,\n    ?]\n}").unwrap_err();
    assert_eq!(e.kind, ErrorKind::UnexpectedChar('?'));
    assert_eq!((e.line, e.column), (3, 5));
    assert_eq!(e.offset, 17);
    assert_eq!(e.to_string(), "line 3, column 5: unexpected character '?'");
    let e = parse("[\"\u{e9}\u{e9}\", x]").unwrap_err();
    assert_eq!((e.line, e.column), (1, 8));
    let e = parse("").unwrap_err();
    assert_eq!((e.line, e.column, e.offset), (1, 1, 0));
    let _: &dyn std::error::Error = &e;
}

#[test]
fn depth_limit() {
    let nest = |n: usize| "[".repeat(n) + &"]".repeat(n);
    assert!(parse(&nest(128)).is_ok());
    assert_eq!(kind(&nest(129)), ErrorKind::TooDeep);
    let objects = |n: usize| r#"{"a":"#.repeat(n) + "1" + &"}".repeat(n);
    assert!(parse(&objects(128)).is_ok());
    assert_eq!(kind(&objects(129)), ErrorKind::TooDeep);
    let mixed = "[{\"a\":".repeat(64) + "1" + &"}]".repeat(64);
    assert!(parse(&mixed).is_ok());
    let mixed = "[{\"a\":".repeat(65) + "1" + &"}]".repeat(65);
    assert_eq!(kind(&mixed), ErrorKind::TooDeep);
}

#[test]
fn bytes_check_utf8() {
    assert_eq!(parse_bytes(b"[1]").unwrap().to_string(), "[1]");
    let e = parse_bytes(b"[\"a\xff\"]").unwrap_err();
    assert_eq!(e.kind, ErrorKind::InvalidUtf8);
    assert_eq!(e.offset, 3);
    assert_eq!((e.line, e.column), (1, 4));
    assert!(parse_bytes(b"\"\xc3\"").is_err());
    assert!(parse_bytes(b"\"\xed\xa0\x80\"").is_err());
}

fn quick(f: impl FnOnce()) {
    let start = Instant::now();
    f();
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn hostile_many_keys() {
    quick(|| {
        let mut text = String::from("{");
        for i in 0..200_000 {
            if i > 0 {
                text.push(',');
            }
            text.push_str(&format!("\"k{i}\":{i}"));
        }
        text.push('}');
        let v = parse(&text).unwrap();
        assert_eq!(v.as_object().unwrap().len(), 200_000);
        text.insert_str(1, "\"k7\":0,");
        assert!(parse(&text).is_err());
    });
}

#[test]
fn hostile_long_string() {
    quick(|| {
        let text = format!("\"{}\"", "x\u{e9}".repeat(500_000));
        assert_eq!(
            parse(&text).unwrap().as_str().unwrap().chars().count(),
            1_000_000
        );
        let escaped = format!("\"{}\"", "\\n".repeat(500_000));
        assert!(parse(&escaped).is_ok());
    });
}

#[test]
fn hostile_deep_input() {
    quick(|| {
        assert_eq!(kind(&"[".repeat(1_000_000)), ErrorKind::TooDeep);
        assert_eq!(kind(&"{\"a\":".repeat(1_000_000)), ErrorKind::TooDeep);
    });
}

#[test]
fn never_panics_on_truncation() {
    let text = "{\"a\":[1,-2.5e3,\"x\\u00e9\\ud83d\\ude00\",true,null],\"b\":{\"c\":\"d\"}}";
    assert!(parse(text).is_ok());
    for end in 0..text.len() {
        if text.is_char_boundary(end) {
            assert!(parse(&text[..end]).is_err());
        }
        let _ = parse_bytes(&text.as_bytes()[..end]);
    }
    let _: Value = parse(text).unwrap();
}
