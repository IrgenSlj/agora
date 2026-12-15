use std::fmt;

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

    /// `None` beyond 2^53, where integers stop being exact.
    pub fn from_u64(n: u64) -> Option<Number> {
        (n <= 1 << 53).then_some(Number(n as f64))
    }

    /// `None` beyond plus or minus 2^53, where integers stop being exact.
    pub fn from_i64(n: i64) -> Option<Number> {
        (n.unsigned_abs() <= 1 << 53).then_some(Number(n as f64))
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
        crate::write::push_number(&mut out, self.0);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors_check_range() {
        assert!(Number::from_f64(f64::NAN).is_none());
        assert!(Number::from_f64(f64::INFINITY).is_none());
        assert!(Number::from_f64(1.5).is_some());
        assert!(Number::from_u64(1 << 53).is_some());
        assert!(Number::from_u64((1 << 53) + 1).is_none());
        assert!(Number::from_i64(-(1 << 53)).is_some());
        assert!(Number::from_i64(-(1 << 53) - 1).is_none());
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
