use std::fmt::{self, Write};

use crate::number::push_number;
use crate::value::{Object, Value};

impl fmt::Display for Value {
    /// The compact form.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&to_string(self))
    }
}

/// The compact form: no spaces, members in stored order.
pub fn to_string(value: &Value) -> String {
    let mut out = String::new();
    compact(&mut out, value);
    out
}

/// Two-space indent, one member or element per line. The same bytes as
/// `JSON.stringify(v, null, 2)`.
pub fn to_string_pretty(value: &Value) -> String {
    let mut out = String::new();
    pretty(&mut out, value, 0);
    out
}

/// The RFC 8785 canonical form: members sorted by UTF-16 code units, no spaces.
pub fn to_canonical(value: &Value) -> String {
    let mut out = String::new();
    canonical(&mut out, value);
    out
}

fn scalar(out: &mut String, value: &Value) -> bool {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(n) => push_number(out, n.as_f64()),
        Value::String(s) => push_string(out, s),
        Value::Array(_) | Value::Object(_) => return false,
    }
    true
}

fn compact(out: &mut String, value: &Value) {
    if scalar(out, value) {
        return;
    }
    match value {
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                compact(out, item);
            }
            out.push(']');
        }
        Value::Object(o) => {
            out.push('{');
            for (i, (key, item)) in o.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                push_string(out, key);
                out.push(':');
                compact(out, item);
            }
            out.push('}');
        }
        _ => {}
    }
}

fn newline(out: &mut String, depth: usize) {
    out.push('\n');
    for _ in 0..depth {
        out.push_str("  ");
    }
}

fn pretty(out: &mut String, value: &Value, depth: usize) {
    match value {
        Value::Array(items) if !items.is_empty() => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                newline(out, depth + 1);
                pretty(out, item, depth + 1);
            }
            newline(out, depth);
            out.push(']');
        }
        Value::Object(o) if !o.is_empty() => {
            out.push('{');
            for (i, (key, item)) in o.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                newline(out, depth + 1);
                push_string(out, key);
                out.push_str(": ");
                pretty(out, item, depth + 1);
            }
            newline(out, depth);
            out.push('}');
        }
        other => compact(out, other),
    }
}

fn canonical(out: &mut String, value: &Value) {
    if scalar(out, value) {
        return;
    }
    match value {
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                canonical(out, item);
            }
            out.push(']');
        }
        Value::Object(o) => {
            out.push('{');
            for (i, (key, item)) in sorted(o).into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                push_string(out, key);
                out.push(':');
                canonical(out, item);
            }
            out.push('}');
        }
        _ => {}
    }
}

fn sorted(o: &Object) -> Vec<(&String, &Value)> {
    let mut members: Vec<(&String, &Value)> = o.iter().collect();
    members.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    members
}

fn push_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
