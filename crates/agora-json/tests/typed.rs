//! Tests for agora-json.

use agora_json::{FromJson, FromJsonError, Object, ToJson, Value, obj, parse, to_string};
use std::collections::BTreeMap;

#[derive(Debug, PartialEq)]
struct Repo {
    name: String,
    path: String,
    tag: Option<String>,
}

impl ToJson for Repo {
    fn to_json(&self) -> Value {
        Value::Object(
            Object::new()
                .with("name", &self.name)
                .with("path", &self.path)
                .with("tag", &self.tag),
        )
    }
}

impl FromJson for Repo {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        let o = obj(v)?;
        Ok(Repo {
            name: o.req("name")?,
            path: o.req("path")?,
            tag: o.opt("tag")?,
        })
    }
}

#[derive(Debug, PartialEq)]
struct Config {
    v: u32,
    repos: Vec<Repo>,
}

impl ToJson for Config {
    fn to_json(&self) -> Value {
        Value::Object(Object::new().with("v", 1).with("repos", &self.repos))
    }
}

impl FromJson for Config {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        let o = obj(v)?;
        Ok(Config {
            v: o.req("v")?,
            repos: o.req("repos")?,
        })
    }
}

#[test]
fn struct_round_trip() {
    let c = Config {
        v: 1,
        repos: vec![
            Repo {
                name: "a".into(),
                path: "x".into(),
                tag: None,
            },
            Repo {
                name: "b".into(),
                path: "y".into(),
                tag: Some("t".into()),
            },
        ],
    };
    let json = c.to_json();
    assert_eq!(
        to_string(&json),
        r#"{"v":1,"repos":[{"name":"a","path":"x","tag":null},{"name":"b","path":"y","tag":"t"}]}"#
    );
    assert_eq!(Config::from_json(&json).unwrap(), c);
}

#[test]
fn path_errors() {
    let v = parse(r#"{"v":1,"repos":[{"name":"a","path":"x"},{"name":"b","path":"y"},{"name":"c","path":5}]}"#).unwrap();
    let e = Config::from_json(&v).unwrap_err();
    assert_eq!(e.path(), "repos[2].path");
    assert_eq!(
        e.to_string(),
        "repos[2].path: expected a string, found a number"
    );

    let v = parse(r#"{"v":1,"repos":[{"name":"a"}]}"#).unwrap();
    assert_eq!(
        Config::from_json(&v).unwrap_err().to_string(),
        "repos[0].path: missing field"
    );

    let e = Config::from_json(&Value::Null).unwrap_err();
    assert_eq!(e.to_string(), "expected an object, found null");
    let _: &dyn std::error::Error = &e;
}

#[test]
fn numbers() {
    let n = |s: &str| parse(s).unwrap();
    assert_eq!(u8::from_json(&n("255")).unwrap(), 255);
    assert!(u8::from_json(&n("256")).is_err());
    assert!(u8::from_json(&n("-1")).is_err());
    assert!(u8::from_json(&n("1.5")).is_err());
    assert_eq!(i8::from_json(&n("-128")).unwrap(), -128);
    assert_eq!(usize::from_json(&n("9007199254740992")).unwrap(), 1 << 53);
    assert!(usize::from_json(&n("9007199254740994")).is_err());
    assert_eq!(i64::from_json(&n("-5")).unwrap(), -5);
    assert_eq!(f64::from_json(&n("2.5")).unwrap(), 2.5);
    assert_eq!(7u64.to_json(), Value::from(7u8));
    assert_eq!(f64::NAN.to_json(), Value::Null);
    assert!(bool::from_json(&n("1")).is_err());
}

#[test]
fn containers() {
    let v = parse(r#"{"a":[1,2],"b":[]}"#).unwrap();
    let m = BTreeMap::<String, Vec<u8>>::from_json(&v).unwrap();
    assert_eq!(m["a"], [1, 2]);
    assert_eq!(to_string(&m.to_json()), r#"{"a":[1,2],"b":[]}"#);
    let e = BTreeMap::<String, Vec<String>>::from_json(&v).unwrap_err();
    assert_eq!(e.to_string(), "a[0]: expected a string, found a number");
    assert_eq!(Option::<u8>::from_json(&Value::Null).unwrap(), None);
    assert_eq!(Option::<u8>::from_json(&Value::from(3u8)).unwrap(), Some(3));
    assert_eq!(Value::from_json(&v).unwrap(), v);
    assert_eq!("hi".to_json(), Value::from("hi"));
    assert_eq!(Object::from_json(&v).unwrap().len(), 2);
}

#[test]
fn value_accessors() {
    let v = parse(r#"{"a":[1,-2],"s":"x","t":true,"n":null,"f":1.5}"#).unwrap();
    assert!(v.get("n").unwrap().is_null());
    assert_eq!(v.get("t").unwrap().as_bool(), Some(true));
    assert_eq!(v.get("s").unwrap().as_str(), Some("x"));
    assert_eq!(v.get("f").unwrap().as_f64(), Some(1.5));
    assert_eq!(v.get("f").unwrap().as_u64(), None);
    let a = v.get("a").unwrap().as_array().unwrap();
    assert_eq!(a[0].as_u64(), Some(1));
    assert_eq!(a[1].as_i64(), Some(-2));
    assert_eq!(a[1].as_u64(), None);
    assert!(v.get("a").unwrap().get("x").is_none());
    assert!(v.as_object().is_some());
}
