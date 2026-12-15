//! Tests for agora-json.

use agora_json::{Number, Object, Value, parse, to_canonical, to_string, to_string_pretty};

fn num(x: f64) -> Value {
    Value::Number(Number::from_f64(x).unwrap())
}

fn text(x: f64) -> String {
    to_string(&num(x))
}

#[test]
fn compact_text() {
    let v =
        parse(r#" { "b" : [ 1 , 2.5 , "x\n" , null , true ] , "a" : { } , "c" : [ ] } "#).unwrap();
    assert_eq!(
        to_string(&v),
        r#"{"b":[1,2.5,"x\n",null,true],"a":{},"c":[]}"#
    );
    assert_eq!(v.to_string(), to_string(&v));
}

#[test]
fn pretty_text() {
    let v = parse(r#"{"a":[],"b":{},"c":[1.5,{"d":"x\n"},[[]]],"e":null,"f":true}"#).unwrap();
    let expected = "{\n  \"a\": [],\n  \"b\": {},\n  \"c\": [\n    1.5,\n    {\n      \
                    \"d\": \"x\\n\"\n    },\n    [\n      []\n    ]\n  ],\n  \"e\": null,\n  \
                    \"f\": true\n}";
    assert_eq!(to_string_pretty(&v), expected);
    assert_eq!(parse(expected).unwrap(), v);
    assert_eq!(to_string_pretty(&Value::Array(vec![])), "[]");
    assert_eq!(to_string_pretty(&Value::Object(Object::new())), "{}");
    assert_eq!(to_string_pretty(&Value::from(3u8)), "3");
}

#[test]
fn canonical_key_order_is_utf16() {
    let v = parse(
        r#"{"\u20ac":1,"\r":2,"\ufb33":3,"1":4,"\ud83d\ude00":5,"\u0080":6,"\u00f6":7,"\uff61":8}"#,
    )
    .unwrap();
    assert_eq!(
        to_canonical(&v),
        "{\"\\r\":2,\"1\":4,\"\u{80}\":6,\"\u{f6}\":7,\"\u{20ac}\":1,\"\u{1f600}\":5,\
         \"\u{fb33}\":3,\"\u{ff61}\":8}"
    );
    let v = parse(r#"{"b":[{"z":1,"a":[3,1]}],"a":{"d":null,"c":true}}"#).unwrap();
    assert_eq!(
        to_canonical(&v),
        r#"{"a":{"c":true,"d":null},"b":[{"a":[3,1],"z":1}]}"#
    );
    assert_eq!(
        to_string(&v),
        r#"{"b":[{"z":1,"a":[3,1]}],"a":{"d":null,"c":true}}"#
    );
}

#[test]
fn string_escaping() {
    let controls: String = (0u8..0x20)
        .map(char::from)
        .chain("\"\\/\u{7f}\u{2028}\u{e9}\u{1f600}".chars())
        .collect();
    let expected = "\"\\u0000\\u0001\\u0002\\u0003\\u0004\\u0005\\u0006\\u0007\\b\\t\\n\\u000b\\f\\r\
                    \\u000e\\u000f\\u0010\\u0011\\u0012\\u0013\\u0014\\u0015\\u0016\\u0017\\u0018\
                    \\u0019\\u001a\\u001b\\u001c\\u001d\\u001e\\u001f\\\"\\\\/\u{7f}\u{2028}\u{e9}\u{1f600}\"";
    let v = Value::from(controls);
    assert_eq!(to_canonical(&v), expected);
    assert_eq!(to_string(&v), expected);
    assert_eq!(to_string_pretty(&v), expected);
}

#[test]
fn number_text() {
    for (x, want) in [
        (0.0, "0"),
        (-0.0, "0"),
        (1.0, "1"),
        (-1.0, "-1"),
        (0.5, "0.5"),
        (4.5, "4.5"),
        (0.002, "0.002"),
        (0.000001, "0.000001"),
        (1e-7, "1e-7"),
        (1.5e-7, "1.5e-7"),
        (1e21, "1e+21"),
        (1e20, "100000000000000000000"),
        (123456789012345680000.0, "123456789012345680000"),
        (9007199254740992.0, "9007199254740992"),
        (5e-324, "5e-324"),
        (1.7976931348623157e308, "1.7976931348623157e+308"),
        (-1.7976931348623157e308, "-1.7976931348623157e+308"),
        (123.456, "123.456"),
        (1e100, "1e+100"),
        (0.1, "0.1"),
    ] {
        assert_eq!(text(x), want, "{x:e}");
        assert_eq!(to_canonical(&num(x)), want);
        assert_eq!(to_string_pretty(&num(x)), want);
    }
}

#[test]
fn rfc_8785_numbers() {
    for (bits, want) in [
        (0x0000000000000001u64, "5e-324"),
        (0x8000000000000001, "-5e-324"),
        (0x4430000000000000, "295147905179352830000"),
        (0x44b52d02c7e14af5, "9.999999999999997e+22"),
        (0x44b52d02c7e14af6, "1e+23"),
        (0x44b52d02c7e14af7, "1.0000000000000001e+23"),
        (0x444b1ae4d6e2ef4e, "999999999999999700000"),
        (0x444b1ae4d6e2ef4f, "999999999999999900000"),
        (0x444b1ae4d6e2ef50, "1e+21"),
        (0x3eb0c6f7a0b5ed8c, "9.999999999999997e-7"),
        (0x3eb0c6f7a0b5ed8d, "0.000001"),
        (0x41b3de4355555553, "333333333.3333332"),
        (0x41b3de4355555554, "333333333.33333325"),
        (0x41b3de4355555555, "333333333.3333333"),
        (0x41b3de4355555556, "333333333.3333334"),
        (0x41b3de4355555557, "333333333.33333343"),
        (0xbecbf647612f3696, "-0.0000033333333333333333"),
        (0x43143ff3c1cb0959, "1424953923781206.2"),
    ] {
        assert_eq!(text(f64::from_bits(bits)), want, "{bits:016x}");
    }
}

#[test]
fn ties_take_the_even_digit() {
    let x = parse("1658206780088562.25").unwrap().as_f64().unwrap();
    assert_eq!(text(x), "1658206780088562.2");
    assert_eq!(text(-(1424953923781206.0 + 0.25)), "-1424953923781206.2");
    assert_eq!(text(1424953923781206.0 + 0.75), "1424953923781206.8");
}

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let mut z = self.0;
        z ^= z >> 33;
        z = z.wrapping_mul(0xff51afd7ed558ccd);
        z ^ (z >> 33)
    }
}

#[test]
fn random_doubles_round_trip() {
    let mut rng = Lcg(42);
    let mut tried = 0;
    while tried < 5000 {
        let x = f64::from_bits(rng.next());
        if !x.is_finite() {
            continue;
        }
        tried += 1;
        let back = parse(&text(x)).unwrap().as_f64().unwrap();
        if x == 0.0 {
            assert_eq!(back, 0.0);
        } else {
            assert_eq!(back.to_bits(), x.to_bits(), "{x:e}");
        }
    }
    for _ in 0..3000 {
        let x = (rng.next() % 1_000_000_000_000_000) as f64 / 4.0
            * if rng.next().is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
        let back = parse(&text(x)).unwrap().as_f64().unwrap();
        assert_eq!(back.to_bits(), x.to_bits(), "{x}");
    }
}

#[test]
fn round_trip_documents() {
    let src = r#"{"b":[1,-2.5,0.1,1e-7,true,null],"a":{"c":"x\"y\n\u0001é"},"d":[]}"#;
    let v = parse(src).unwrap();
    assert_eq!(parse(&to_string(&v)).unwrap(), v);
    assert_eq!(parse(&to_string_pretty(&v)).unwrap(), v);
    assert_eq!(
        to_canonical(&parse(&to_canonical(&v)).unwrap()),
        to_canonical(&v)
    );
}
