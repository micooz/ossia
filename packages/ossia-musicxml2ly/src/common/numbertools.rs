//! Exact quarter lengths and offsets.

use num::bigint::BigInt;
use num::traits::Float;
use num::{Integer, One, Signed, ToPrimitive, Zero};

use crate::defaults::FloatType;
use crate::error::{Error, Result};

/// music21's `defaults.limitOffsetDenominator`: the largest denominator
/// [`op_frac`] keeps a quarter length as a fraction over.
pub const DENOM_LIMIT: u64 = 65535;

/// A quarter length or an offset as music21 keeps one: a float where a
/// float says it exactly, a fraction where none does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OffsetQL {
    /// A value a float holds exactly.
    Float(FloatType),
    /// A value in lowest terms whose denominator is not a power of two.
    Fraction {
        /// The numerator, which carries the sign.
        numerator: i64,
        /// The denominator, always positive.
        denominator: i64,
    },
}

/// The exact fraction a float stands for, in lowest terms, as Python's
/// `float.as_integer_ratio` gives it.
pub fn float_ratio(value: FloatType) -> Option<(BigInt, BigInt)> {
    if !value.is_finite() {
        return None;
    }
    let (mantissa, exponent, sign) = Float::integer_decode(value);
    if mantissa == 0 {
        return Some((BigInt::zero(), BigInt::one()));
    }
    let zeros = mantissa.trailing_zeros();
    let mantissa = BigInt::from(mantissa >> zeros) * BigInt::from(sign);
    let exponent = i32::from(exponent) + zeros as i32;
    if exponent >= 0 {
        return Some((mantissa << exponent as usize, BigInt::one()));
    }
    Some((mantissa, BigInt::one() << exponent.unsigned_abs() as usize))
}

/// The fraction nearest `numerator / denominator` whose denominator is at
/// most `limit`: Python's `Fraction.limit_denominator`, which music21's
/// `_preFracLimitDenominator` copies. A fraction already within the limit
/// comes back as it is.
///
///
/// # Errors
///
/// A limit below one, which no denominator meets.
pub fn limit_denominator(
    numerator: &BigInt,
    denominator: &BigInt,
    limit: &BigInt,
) -> Result<(BigInt, BigInt)> {
    if *limit < BigInt::one() {
        return Err(Error::Value(
            "max_denominator should be at least 1".to_string(),
        ));
    }
    if denominator <= limit {
        return Ok((numerator.clone(), denominator.clone()));
    }
    let (mut p0, mut q0, mut p1, mut q1) =
        (BigInt::zero(), BigInt::one(), BigInt::one(), BigInt::zero());
    let (mut n, mut d) = (numerator.clone(), denominator.clone());
    loop {
        // Only a fraction not in lowest terms runs out before the limit.
        if d.is_zero() {
            return Ok((p1, q1));
        }
        let a = n.div_floor(&d);
        let q2 = &q0 + &a * &q1;
        if q2 > *limit {
            break;
        }
        let p2 = &p0 + &a * &p1;
        (p0, q0, p1, q1) = (p1, q1, p2, q2);
        let next = &n - &a * &d;
        n = d;
        d = next;
    }
    let k = (limit - &q0).div_floor(&q1);
    let far_n = &p0 + &k * &p1;
    let far_d = &q0 + &k * &q1;
    let far_off = (&far_n * denominator - numerator * &far_d).abs();
    let near_off = (&p1 * denominator - numerator * &q1).abs();
    if far_off * (denominator * &q1) - near_off * (denominator * &far_d) >= BigInt::zero() {
        return Ok((p1, q1));
    }
    Ok((far_n, far_d))
}

/// music21's `opFrac` for a float: the float itself where its exact
/// fraction has a denominator up to [`DENOM_LIMIT`], and otherwise the
/// nearest fraction within the limit, written as a float again where its
/// denominator is a power of two.
///
/// It is what keeps three triplet eighths summing to exactly one beat.
///
///
/// # Errors
///
/// A value that is not finite, which has no fraction.
pub fn op_frac(value: FloatType) -> Result<OffsetQL> {
    let (numerator, denominator) = float_ratio(value).ok_or_else(|| {
        let which = if value.is_nan() { "NaN" } else { "Infinity" };
        Error::Value(format!("cannot convert {which} to integer ratio"))
    })?;
    let limit = BigInt::from(DENOM_LIMIT);
    if denominator <= limit {
        return Ok(OffsetQL::Float(value));
    }
    let (numerator, denominator) = limit_denominator(&numerator, &denominator, &limit)?;
    // Within the limit, a numerator is far inside an `i64`: a float with
    // bits below 2^-16 is under 2^37.
    let numerator = numerator.to_i64().unwrap_or(i64::MAX);
    let denominator = denominator.to_i64().unwrap_or(1);
    if denominator & (denominator - 1) == 0 {
        return Ok(OffsetQL::Float(
            numerator as FloatType / denominator as FloatType,
        ));
    }
    Ok(OffsetQL::Fraction {
        numerator,
        denominator,
    })
}

#[cfg(test)]
#[path = "../../tests/common/numbertools.rs"]
mod tests;
