use std::fmt::{self, Write};

/// The largest integer a double holds exactly, 2^53.
const EXACT: f64 = 9_007_199_254_740_992.0;

/// A finite double. I-JSON: every number fits one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Number(f64);

impl Number {
    /// `None` for NaN and infinities.
    pub fn from_f64(n: f64) -> Option<Number> {
        n.is_finite().then_some(Number(n))
    }

    /// The double.
    pub fn as_f64(&self) -> f64 {
        self.0
    }

    /// Some only when the number is a whole, exact, non-negative integer.
    pub fn as_u64(&self) -> Option<u64> {
        (self.0 >= 0.0 && self.0 <= EXACT && self.0.fract() == 0.0).then_some(self.0 as u64)
    }

    /// Some only when the number is a whole integer within plus or minus 2^53.
    pub fn as_i64(&self) -> Option<i64> {
        (self.0.abs() <= EXACT && self.0.fract() == 0.0).then_some(self.0 as i64)
    }
}

impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = String::new();
        push_number(&mut out, self.0);
        f.write_str(&out)
    }
}

macro_rules! number_from {
    ($($t:ty),*) => {$(
        impl From<$t> for Number {
            fn from(n: $t) -> Self {
                Number(f64::from(n))
            }
        }
    )*};
}
number_from!(u8, u16, u32, i8, i16, i32);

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors_check_range() {
        assert!(Number::from_f64(f64::NAN).is_none());
        assert!(Number::from_f64(f64::INFINITY).is_none());
        assert!(Number::from_f64(1.5).is_some());
    }

    #[test]
    fn accessors_need_exact_integers() {
        let n = |x| Number::from_f64(x).unwrap();
        assert_eq!(n(3.0).as_u64(), Some(3));
        assert_eq!(n(3.5).as_u64(), None);
        assert_eq!(n(-3.0).as_u64(), None);
        assert_eq!(n(-3.0).as_i64(), Some(-3));
        assert_eq!(n(1e300).as_i64(), None);
        assert_eq!(n(1e300).as_u64(), None);
        assert_eq!(Number::from(7u8).as_f64(), 7.0);
    }
}
