use std::collections::BTreeMap;
use std::fmt;

use crate::number::Number;
use crate::value::{Object, Value};

/// Turns a Rust value into JSON.
///
/// Integers beyond 2^53 and non-finite doubles cannot be held exactly: the
/// first are rounded to the nearest double, the second become `null`.
pub trait ToJson {
    /// The JSON form.
    fn to_json(&self) -> Value;
}

/// Reads a Rust value from JSON.
pub trait FromJson: Sized {
    /// Reads the value, or says what was wrong and where.
    fn from_json(v: &Value) -> Result<Self, FromJsonError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    Key(String),
    Index(usize),
}

/// A typed-reading error: what was expected, what was found, and the path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FromJsonError {
    message: String,
    path: Vec<Step>,
}

impl FromJsonError {
    /// An error with a free-form message and an empty path.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            path: Vec::new(),
        }
    }

    /// "expected X, found Y" for a value.
    pub fn expected(what: &str, found: &Value) -> Self {
        Self::new(format!("expected {what}, found {}", kind_name(found)))
    }

    /// Adds an object key at the front of the path.
    pub fn in_key(mut self, key: &str) -> Self {
        self.path.insert(0, Step::Key(key.to_owned()));
        self
    }

    /// Adds an array index at the front of the path.
    pub fn in_index(mut self, index: usize) -> Self {
        self.path.insert(0, Step::Index(index));
        self
    }

    /// The message without the path.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The path as text, like `repos[2].path`. Empty for the root.
    pub fn path(&self) -> String {
        let mut out = String::new();
        for step in &self.path {
            match step {
                Step::Key(k) => {
                    if !out.is_empty() {
                        out.push('.');
                    }
                    out.push_str(k);
                }
                Step::Index(i) => out.push_str(&format!("[{i}]")),
            }
        }
        out
    }
}

impl fmt::Display for FromJsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.path.is_empty() {
            f.write_str(&self.message)
        } else {
            write!(f, "{}: {}", self.path(), self.message)
        }
    }
}

impl std::error::Error for FromJsonError {}

fn kind_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

/// Reads fields of an object with the path kept in every error.
pub struct ObjectReader<'a> {
    object: &'a Object,
}

/// Starts reading an object, or fails if the value is not one.
pub fn obj(v: &Value) -> Result<ObjectReader<'_>, FromJsonError> {
    match v {
        Value::Object(object) => Ok(ObjectReader { object }),
        other => Err(FromJsonError::expected("an object", other)),
    }
}

impl ObjectReader<'_> {
    /// A field that must be there.
    pub fn req<T: FromJson>(&self, key: &str) -> Result<T, FromJsonError> {
        match self.object.get(key) {
            Some(v) => T::from_json(v).map_err(|e| e.in_key(key)),
            None => Err(FromJsonError::new("missing field").in_key(key)),
        }
    }

    /// A field that may be missing or `null`.
    pub fn opt<T: FromJson>(&self, key: &str) -> Result<Option<T>, FromJsonError> {
        match self.object.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => T::from_json(v).map(Some).map_err(|e| e.in_key(key)),
        }
    }
}

impl<T: ToJson + ?Sized> ToJson for &T {
    fn to_json(&self) -> Value {
        (**self).to_json()
    }
}

impl ToJson for bool {
    fn to_json(&self) -> Value {
        Value::Bool(*self)
    }
}

impl FromJson for bool {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        v.as_bool()
            .ok_or_else(|| FromJsonError::expected("a boolean", v))
    }
}

impl ToJson for str {
    fn to_json(&self) -> Value {
        Value::String(self.to_owned())
    }
}

impl ToJson for String {
    fn to_json(&self) -> Value {
        Value::String(self.clone())
    }
}

impl FromJson for String {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        v.as_str()
            .map(str::to_owned)
            .ok_or_else(|| FromJsonError::expected("a string", v))
    }
}

macro_rules! unsigned {
    ($($t:ty),*) => {$(
        impl ToJson for $t {
            fn to_json(&self) -> Value {
                Value::Number(Number::from_f64(*self as f64).unwrap_or(Number::from(0u8)))
            }
        }
        impl FromJson for $t {
            fn from_json(v: &Value) -> Result<Self, FromJsonError> {
                match v {
                    Value::Number(n) => n
                        .as_u64()
                        .and_then(|n| <$t>::try_from(n).ok())
                        .ok_or_else(|| FromJsonError::new(concat!("expected ", stringify!($t), ", found ") .to_owned() + &n.to_string())),
                    other => Err(FromJsonError::expected(concat!("a ", stringify!($t)), other)),
                }
            }
        }
    )*};
}
unsigned!(u8, u16, u32, u64, usize);

macro_rules! signed {
    ($($t:ty),*) => {$(
        impl ToJson for $t {
            fn to_json(&self) -> Value {
                Value::Number(Number::from_f64(*self as f64).unwrap_or(Number::from(0u8)))
            }
        }
        impl FromJson for $t {
            fn from_json(v: &Value) -> Result<Self, FromJsonError> {
                match v {
                    Value::Number(n) => n
                        .as_i64()
                        .and_then(|n| <$t>::try_from(n).ok())
                        .ok_or_else(|| FromJsonError::new(concat!("expected ", stringify!($t), ", found ") .to_owned() + &n.to_string())),
                    other => Err(FromJsonError::expected(concat!("a ", stringify!($t)), other)),
                }
            }
        }
    )*};
}
signed!(i8, i16, i32, i64);

impl ToJson for f64 {
    fn to_json(&self) -> Value {
        Number::from_f64(*self).map_or(Value::Null, Value::Number)
    }
}

impl FromJson for f64 {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        v.as_f64()
            .ok_or_else(|| FromJsonError::expected("a number", v))
    }
}

impl<T: ToJson> ToJson for Option<T> {
    fn to_json(&self) -> Value {
        self.as_ref().map_or(Value::Null, ToJson::to_json)
    }
}

impl<T: FromJson> FromJson for Option<T> {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        match v {
            Value::Null => Ok(None),
            other => T::from_json(other).map(Some),
        }
    }
}

impl<T: ToJson> ToJson for Vec<T> {
    fn to_json(&self) -> Value {
        Value::Array(self.iter().map(ToJson::to_json).collect())
    }
}

impl<T: FromJson> FromJson for Vec<T> {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        let items = v
            .as_array()
            .ok_or_else(|| FromJsonError::expected("an array", v))?;
        items
            .iter()
            .enumerate()
            .map(|(i, item)| T::from_json(item).map_err(|e| e.in_index(i)))
            .collect()
    }
}

impl<T: ToJson> ToJson for BTreeMap<String, T> {
    fn to_json(&self) -> Value {
        let mut o = Object::new();
        for (k, v) in self {
            o.insert(k.as_str(), v.to_json());
        }
        Value::Object(o)
    }
}

impl<T: FromJson> FromJson for BTreeMap<String, T> {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        let o = v
            .as_object()
            .ok_or_else(|| FromJsonError::expected("an object", v))?;
        o.iter()
            .map(|(k, item)| {
                T::from_json(item)
                    .map(|t| (k.clone(), t))
                    .map_err(|e| e.in_key(k))
            })
            .collect()
    }
}

impl ToJson for Value {
    fn to_json(&self) -> Value {
        self.clone()
    }
}

impl FromJson for Value {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        Ok(v.clone())
    }
}

impl Object {
    /// Adds a member written with [`ToJson`]; for building objects in field order.
    pub fn with(mut self, key: impl Into<String>, value: impl ToJson) -> Self {
        self.insert(key, value.to_json());
        self
    }
}

impl ToJson for Object {
    fn to_json(&self) -> Value {
        Value::Object(self.clone())
    }
}

impl FromJson for Object {
    fn from_json(v: &Value) -> Result<Self, FromJsonError> {
        v.as_object()
            .cloned()
            .ok_or_else(|| FromJsonError::expected("an object", v))
    }
}
