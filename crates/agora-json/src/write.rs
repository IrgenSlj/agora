use std::fmt::Write;

use crate::object::Object;
use crate::value::Value;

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

/// ECMAScript `Number::toString` for a finite double.
pub(crate) fn push_number(out: &mut String, n: f64) {
    if n == 0.0 {
        out.push('0');
        return;
    }
    // The standard library gives the fewest digits that read back, as `d.ddde-x`.
    let shortest = format!("{:e}", n.abs());
    let (mantissa, exponent) = shortest
        .split_once('e')
        .expect("`{:e}` always has an exponent");
    let exponent: i32 = exponent.parse().expect("`{:e}` exponent is an integer");
    let mut digits: String = mantissa.chars().filter(|&c| c != '.').collect();
    if let Some(even) = tie_to_even(n.abs(), digits.len()) {
        digits = even.to_string();
    }
    let (lead, rest) = digits.split_at(1);
    // ECMAScript's terms: k digits, the point after the first `point` of them.
    let k = digits.len() as i32;
    let point = exponent + 1;
    if n < 0.0 {
        out.push('-');
    }
    if (k..=21).contains(&point) {
        out.push_str(&digits);
        for _ in k..point {
            out.push('0');
        }
    } else if (1..=21).contains(&point) {
        let split = point as usize;
        out.push_str(&digits[..split]);
        out.push('.');
        out.push_str(&digits[split..]);
    } else if (-5..=0).contains(&point) {
        out.push_str("0.");
        for _ in point..0 {
            out.push('0');
        }
        out.push_str(&digits);
    } else {
        out.push_str(lead);
        if !rest.is_empty() {
            out.push('.');
            out.push_str(rest);
        }
        out.push('e');
        out.push(if exponent < 0 { '-' } else { '+' });
        let _ = write!(out, "{}", exponent.abs());
    }
}

/// When the exact value of `x` lies halfway between two `k`-digit numbers,
/// the standard library takes the upper one and ECMAScript the even one. Gives
/// the even digits, if they differ and read back to `x`. A tie needs the exact
/// value to have `k + 1 <= 18` digits ending in 5, so only values whose exact
/// digits fit a `u128` can have one.
fn tie_to_even(x: f64, k: usize) -> Option<u128> {
    let bits = x.to_bits();
    let (biased, fraction) = ((bits >> 52) as i32, bits & ((1 << 52) - 1));
    let (mut m, mut e) = match biased {
        0 => (fraction, -1074),
        _ => (fraction | 1 << 52, biased - 1075),
    };
    let zeros = m.trailing_zeros();
    m >>= zeros;
    e += zeros as i32;
    // x = m * 2^e with m odd, so x = digits * 10^scale exactly.
    let (digits, scale) = match e {
        // m * 2^-n = m * 5^n / 10^n; past 5^25 there are more than 18 digits.
        -25..=-1 => (u128::from(m) * 5u128.pow(e.unsigned_abs()), e),
        // An odd last digit needs as many factors of 10 as of 2.
        0..=74 => {
            let (mut digits, mut scale) = (u128::from(m) << e, 0);
            while digits % 10 == 0 {
                digits /= 10;
                scale += 1;
            }
            (digits, scale)
        }
        _ => return None,
    };
    let lower = digits / 10;
    if digits % 10 != 5 || lower % 2 != 0 || digits.ilog10() as usize != k {
        return None;
    }
    let text = format!("{lower}e{}", scale + 1);
    (text.parse::<f64>() == Ok(x)).then_some(lower)
}
