use crate::{defaults::FloatType, duration::Duration};

/// music21's name for a duration's value: `complex` for one of several
/// values and `zero` for none.
pub(crate) fn duration_type(duration: &Duration) -> String {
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
pub(crate) fn duration_dots(duration: &Duration) -> u32 {
    duration
        .written_values()
        .first()
        .map_or(0, |value| value.dots())
}

/// A length as music21's `repr` writes it: a float, or a fraction where
/// music21 keeps one.
pub(crate) fn quarter_length_repr(length: FloatType) -> String {
    match crate::duration::limited_fraction(length, 65535) {
        Some((numerator, denominator))
            if denominator != 0
                && !(denominator as u64).is_power_of_two()
                && ((numerator as FloatType / denominator as FloatType) - length).abs() < 1e-9 =>
        {
            format!("{numerator}/{denominator}")
        }
        _ => crate::statistics::python_repr(length),
    }
}
