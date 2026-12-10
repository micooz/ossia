//! Python's `statistics` module where music21 leans on it: each answer the
//! exact one, rounded once.
//!
//! Python reads every float as the fraction it is exactly and rounds only
//! the answer, so these do the same: each value becomes an integer over one
//! shared power of two, everything is summed exactly, and the answer is
//! rounded once to the nearest float.

use num::Signed;

use crate::defaults::FloatType;

/// A float as Python's `repr` writes it: the fewest digits that read back
/// as the same float, `1.0` for a whole number, and an exponent, `1e-05` or
/// `1.5e+16`, where the decimal point would sit more than four places
/// before the first digit or sixteen after it.
pub(crate) fn python_repr(value: FloatType) -> String {
    if value.is_nan() {
        return "nan".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 { "inf" } else { "-inf" }.to_string();
    }
    let sign = if value.is_sign_negative() { "-" } else { "" };
    if value == 0.0 {
        return format!("{sign}0.0");
    }
    // Rust's shortest round-trip digits, as `d.ddde±x`.
    let scientific = format!("{:e}", value.abs());
    let (mantissa, exponent) = scientific
        .split_once('e')
        .expect("a float written with an exponent");
    let exponent: i32 = exponent.parse().expect("a whole exponent");
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let point = exponent + 1;
    let body = if point <= -4 || point > 16 {
        let (first, rest) = digits.split_at(1);
        let fraction = if rest.is_empty() {
            String::new()
        } else {
            format!(".{rest}")
        };
        let exponent_sign = if exponent < 0 { '-' } else { '+' };
        format!("{first}{fraction}e{exponent_sign}{:02}", exponent.abs())
    } else if point <= 0 {
        format!("0.{}{digits}", "0".repeat(point.unsigned_abs() as usize))
    } else if point as usize >= digits.len() {
        format!("{digits}{}.0", "0".repeat(point as usize - digits.len()))
    } else {
        let (whole, fraction) = digits.split_at(point as usize);
        format!("{whole}.{fraction}")
    };
    format!("{sign}{body}")
}
