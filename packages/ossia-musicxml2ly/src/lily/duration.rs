use crate::{defaults::FloatType, duration::Duration};

/// music21's name for a duration's value: `complex` for one of several
/// values and `zero` for none.
pub(super) fn duration_type(duration: &Duration) -> String {
    let values = duration.written_values();
    match values.as_slice() {
        [] => "zero".to_string(),
        [one] => one.duration_type().map_or_else(
            || "inexpressible".to_string(),
            |value| value.music21_name().to_string(),
        ),
        _ => "complex".to_string(),
    }
}

/// The dots of a duration's first value: music21's `dots`.
pub(super) fn duration_dots(duration: &Duration) -> u32 {
    duration
        .written_values()
        .first()
        .map_or(0, |value| value.dots())
}

/// A length as music21's `repr` writes it: a float, or a fraction where
/// music21 keeps one.
pub(super) fn quarter_length_repr(length: FloatType) -> String {
    match crate::duration::limited_fraction(length, 65535) {
        Some((numerator, denominator))
            if denominator != 0
                && !(denominator as u64).is_power_of_two()
                && ((numerator as FloatType / denominator as FloatType) - length).abs() < 1e-9 =>
        {
            format!("{numerator}/{denominator}")
        }
        _ => python_repr(length),
    }
}

/// A float as Python's `repr` writes it: the fewest digits that read back
/// as the same float, `1.0` for a whole number, and an exponent, `1e-05` or
/// `1.5e+16`, where the decimal point would sit more than four places
/// before the first digit or sixteen after it.
pub(super) fn python_repr(value: FloatType) -> String {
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
