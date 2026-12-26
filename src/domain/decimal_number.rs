//! Calculates with numbers and knows whether the result is exact, so that a
//! rounded one is never shown as if it were exact.

use std::cmp::Ordering;
use std::ops::{Add, Div, Mul, Neg, Rem, Sub};

/// More digits do not fit into a floating-point number.
const EXACT_DIGITS_LIMIT: i128 = 1_000_000_000_000_000;
const MAXIMUM_EXACT_DECIMALS: usize = 15;
/// What a difference of rounded numbers can be off by, compared with these numbers.
const ROUNDING_ERROR: f64 = 1e-15;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DecimalNumber {
    value: f64,
    /// How many decimals the number has. `None` when it had to be rounded.
    decimals: Option<usize>,
}

impl DecimalNumber {
    pub const ZERO: Self = Self { value: 0.0, decimals: Some(0) };

    /// Rounds away the error of a floating-point calculation whose exact result has
    /// no more than `decimals`.
    pub fn new(value: f64, decimals: usize) -> Self {
        if decimals > MAXIMUM_EXACT_DECIMALS {
            return Self::rounded(value);
        }
        // Values that are too large stay above the limit, and `NaN` does not occur.
        Self::from_digits((value * power_of_ten(decimals) as f64).round() as i128, decimals)
            .unwrap_or_else(|| Self::rounded(value))
    }

    /// `digits` without the decimal separator. `None` when there are too many.
    fn from_digits(mut digits: i128, mut decimals: usize) -> Option<Self> {
        while decimals > 0 && digits % 10 == 0 {
            digits /= 10;
            decimals -= 1;
        }
        (digits.unsigned_abs() < EXACT_DIGITS_LIMIT.unsigned_abs()).then(|| Self {
            value: digits as f64 / power_of_ten(decimals) as f64,
            decimals: Some(decimals),
        })
    }

    fn rounded(value: f64) -> Self {
        if value == 0.0 { Self::ZERO } else { Self { value, decimals: None } }
    }

    pub const fn value(self) -> f64 {
        self.value
    }

    pub const fn exact_decimals(self) -> Option<usize> {
        self.decimals
    }

    pub fn percent(self) -> Self {
        self * Self { value: 0.01, decimals: Some(2) }
    }

    /// The decimals of an exact result, which `decimals_of` calculates from those of
    /// both numbers.
    fn combine(
        self,
        other: Self,
        value: f64,
        decimals_of: impl FnOnce(usize, usize) -> usize,
    ) -> Self {
        match (self.decimals, other.decimals) {
            (Some(first), Some(second)) => Self::new(value, decimals_of(first, second)),
            _ => Self::rounded(value),
        }
    }

    /// Both numbers as whole ones, multiplied by the same power of ten.
    fn to_whole_numbers(self, other: Self) -> Option<(i128, i128, usize)> {
        let (first, second) = (self.decimals?, other.decimals?);
        let decimals = first.max(second);
        let to_whole = |number: Self, own_decimals: usize| {
            let digits = (number.value * power_of_ten(own_decimals) as f64).round() as i128;
            digits * power_of_ten(decimals - own_decimals)
        };
        Some((to_whole(self, first), to_whole(other, second), decimals))
    }

    /// `None` when the division never ends, as in `1 / 3`.
    fn divide_exactly(self, divisor: Self) -> Option<Self> {
        let (dividend, divisor, _) = self.to_whole_numbers(divisor)?;
        let mut digits = dividend / divisor;
        let mut remainder = dividend % divisor;
        let mut decimals = 0;
        while remainder != 0 {
            if decimals == MAXIMUM_EXACT_DECIMALS || digits.abs() >= EXACT_DIGITS_LIMIT {
                return None;
            }
            digits = digits * 10 + remainder * 10 / divisor;
            remainder = remainder * 10 % divisor;
            decimals += 1;
        }
        Self::from_digits(digits, decimals)
    }
}

impl PartialOrd for DecimalNumber {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.value.partial_cmp(&other.value)
    }
}

impl Neg for DecimalNumber {
    type Output = Self;

    fn neg(self) -> Self {
        // Zero has no sign.
        Self { value: 0.0 - self.value, ..self }
    }
}

impl Add for DecimalNumber {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        let sum = self.combine(other, self.value + other.value, usize::max);
        let largest_error = ROUNDING_ERROR * self.value.abs().max(other.value.abs());
        let is_only_error = sum.decimals.is_none() && sum.value.abs() < largest_error;
        if is_only_error { Self::ZERO } else { sum }
    }
}

impl Sub for DecimalNumber {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        self + -other
    }
}

impl Mul for DecimalNumber {
    type Output = Self;

    fn mul(self, other: Self) -> Self {
        self.combine(other, self.value * other.value, usize::add)
    }
}

/// The divisor must not be zero.
impl Div for DecimalNumber {
    type Output = Self;

    fn div(self, divisor: Self) -> Self {
        self.divide_exactly(divisor)
            .unwrap_or_else(|| Self::rounded(self.value / divisor.value))
    }
}

/// The divisor must not be zero.
impl Rem for DecimalNumber {
    type Output = Self;

    fn rem(self, divisor: Self) -> Self {
        self.to_whole_numbers(divisor)
            .and_then(|(dividend, divisor, decimals)| {
                Self::from_digits(dividend % divisor, decimals)
            })
            .unwrap_or_else(|| Self::rounded(self.value % divisor.value))
    }
}

const fn power_of_ten(exponent: usize) -> i128 {
    10i128.pow(exponent as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(value: f64, decimals: usize) -> DecimalNumber {
        DecimalNumber::new(value, decimals)
    }

    #[test]
    fn exact_results_have_no_floating_point_error() {
        let (tenth, fifth) = (number(0.1, 1), number(0.2, 1));
        assert_eq!(tenth + fifth, number(0.3, 1));
        assert_eq!(tenth + fifth - number(0.3, 1), DecimalNumber::ZERO);
        assert_eq!(number(0.3, 1) % tenth, DecimalNumber::ZERO);
        assert_eq!(number(1.1, 1) * number(1.1, 1), number(1.21, 2));
        assert_eq!(number(0.3, 1) / tenth, number(3.0, 0));
        assert_eq!(number(1.0, 0) / number(8.0, 0), number(0.125, 3));
        assert_eq!(number(-7.0, 0) / number(2.0, 0), number(-3.5, 1));
        assert_eq!(number(50.0, 0).percent(), number(0.5, 1));
    }

    #[test]
    fn rounded_results_are_recognized() {
        let third = number(1.0, 0) / number(3.0, 0);
        assert_eq!(third.exact_decimals(), None);
        assert_eq!((third + number(1.0, 0)).exact_decimals(), None);
        assert_eq!(third - third, DecimalNumber::ZERO);
        let large = number(123_456_789.0, 0);
        assert_eq!((large * large).exact_decimals(), None);
        assert_eq!(number(1e30, 0).exact_decimals(), None);
        assert_eq!(number(-1e300, 0).exact_decimals(), None);
    }

    #[test]
    fn extreme_numbers_do_not_overflow() {
        let small = number(1e-15, 15);
        let large = number(999_999_999_999_999.0, 0);
        assert_eq!((large / small).exact_decimals(), None);
        assert_eq!((small / large).exact_decimals(), None);
        assert_eq!(large % small, DecimalNumber::ZERO);
        assert_eq!(number(1e300, 0) * number(1e300, 0), DecimalNumber::rounded(f64::INFINITY));
    }

    #[test]
    fn zero_is_never_negative() {
        assert!((-DecimalNumber::ZERO).value().is_sign_positive());
        assert!((DecimalNumber::ZERO * number(-1.0, 0)).value().is_sign_positive());
    }
}
