//! music21's `meter.tools`: reading meters written as text, and the ways
//! music21 conventionally divides a meter.
//!
//! A meter is written `3/8`, `slow 6/8`, `3/8+2/8` or `3+2/8`, the last
//! sharing one denominator among the numerators before it. The division
//! options are what the meter parser chooses
//! among, in music21's order of preference.

use crate::defaults::UnsignedIntegerType;

/// The denominators music21 will write a meter in, in order: music21's
/// `validDenominators`.
pub const VALID_DENOMINATORS: [UnsignedIntegerType; 8] = [1, 2, 4, 8, 16, 32, 64, 128];

/// The same ratio in shorter notes, while the denominator allows: music21's
/// `divisionOptionsFractionsUpward`.
#[must_use]
pub fn fractions_upward(
    numerator: UnsignedIntegerType,
    denominator: UnsignedIntegerType,
) -> Vec<String> {
    let largest = VALID_DENOMINATORS[VALID_DENOMINATORS.len() - 1];
    let mut out = Vec::new();
    if denominator >= largest {
        return out;
    }
    let (mut numerator, mut denominator) = (numerator * 2, denominator * 2);
    while denominator <= largest {
        out.push(format!("{numerator}/{denominator}"));
        numerator *= 2;
        denominator *= 2;
    }
    out
}

/// The same ratio in longer notes, while it stays whole: music21's
/// `divisionOptionsFractionsDownward`.
#[must_use]
pub fn fractions_downward(
    numerator: UnsignedIntegerType,
    denominator: UnsignedIntegerType,
) -> Vec<String> {
    let smallest = VALID_DENOMINATORS[0];
    let mut out = Vec::new();
    if denominator <= smallest || !numerator.is_multiple_of(2) {
        return out;
    }
    let (mut numerator, mut denominator) = (numerator / 2, denominator / 2);
    loop {
        out.push(format!("{numerator}/{denominator}"));
        if !numerator.is_multiple_of(2) || denominator <= smallest {
            break;
        }
        numerator /= 2;
        denominator /= 2;
    }
    out
}

/// One unit at a time, then twice as many half as long: music21's
/// `divisionOptionsAdditiveMultiplesUpward`, which stops at sixteen parts or
/// at the numerator where that is larger.
#[must_use]
pub fn additive_multiples_upward(
    numerator: UnsignedIntegerType,
    denominator: UnsignedIntegerType,
) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    if numerator <= 1 {
        return out;
    }
    let largest = VALID_DENOMINATORS[VALID_DENOMINATORS.len() - 1];
    let limit = if numerator > 16 { numerator } else { 16 };
    let (mut denominator, mut count) = (denominator, numerator);
    while denominator <= largest && count <= limit {
        out.push(vec![format!("1/{denominator}"); count as usize]);
        denominator *= 2;
        count *= 2;
    }
    out
}

/// The bar halved, and halved again while it stays even: music21's
/// `divisionOptionsAdditiveMultiplesEvenDivision`. A `4/4` bar reads
/// `1/2+1/2`, written in the note value a half of it actually is.
#[must_use]
pub fn additive_multiples_halved(
    numerator: UnsignedIntegerType,
    denominator: UnsignedIntegerType,
) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    if !numerator.is_multiple_of(2) || denominator < 2 {
        return out;
    }
    let (mut count, mut denominator) = (numerator / 2, denominator / 2);
    while denominator >= 1 && count > 1 {
        out.push(vec![format!("1/{denominator}"); count as usize]);
        if !count.is_multiple_of(2) || denominator == 1 {
            break;
        }
        denominator /= 2;
        count /= 2;
    }
    out
}

/// Even groupings in the bar's own note value: music21's
/// `divisionOptionsAdditiveMultiples`, which reads `6/4` as `3/4+3/4`.
#[must_use]
pub fn additive_multiples(
    numerator: UnsignedIntegerType,
    denominator: UnsignedIntegerType,
) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    if numerator <= 3 || !numerator.is_multiple_of(2) {
        return out;
    }
    let mut divisor = 2;
    while numerator.is_multiple_of(divisor) {
        let count = numerator / divisor;
        if count <= 1 {
            break;
        }
        out.push(vec![format!("{count}/{denominator}"); divisor as usize]);
        divisor *= 2;
    }
    out
}

/// A single unit split into smaller ones: music21's
/// `divisionOptionsAdditiveMultiplesDownward`, which only ever applies where
/// the numerator is one.
#[must_use]
pub fn additive_multiples_downward(
    numerator: UnsignedIntegerType,
    denominator: UnsignedIntegerType,
) -> Vec<Vec<String>> {
    let largest = VALID_DENOMINATORS[VALID_DENOMINATORS.len() - 1];
    let mut out = Vec::new();
    if denominator >= largest || numerator != 1 {
        return out;
    }
    let (mut count, mut denominator) = (2usize, denominator * 2);
    while denominator <= largest {
        out.push(vec![format!("{numerator}/{denominator}"); count]);
        denominator *= 2;
        count *= 2;
    }
    out
}

/// The ways music21 divides a meter, in the order it prefers them, each
/// once: music21's `divisionOptionsAlgo`.
///
/// The order is the behaviour, not decoration:
/// [`super::MeterTerminal::partitioned_by_count`] takes the first option of the right
/// length, so these pieces are composed in the same sequence music21
/// composes them in.
#[must_use]
pub fn division_options_algo(
    numerator: UnsignedIntegerType,
    denominator: UnsignedIntegerType,
) -> Vec<Vec<String>> {
    let mut options: Vec<Vec<String>> = Vec::new();

    // Compound meters divide into threes first: 6/8 is two dotted beats.
    if numerator > 3 && numerator.is_multiple_of(3) {
        options.push(vec![format!("3/{denominator}"); (numerator / 3) as usize]);
    }
    // The odd meters music21 keeps a grouping for.
    let groupings: &[&[UnsignedIntegerType]] = match numerator {
        5 => &[&[2, 3], &[3, 2]],
        7 => &[&[2, 2, 3], &[3, 2, 2], &[2, 3, 2]],
        10 => &[&[2, 2, 3, 3]],
        _ => &[],
    };
    for grouping in groupings {
        options.push(
            grouping
                .iter()
                .map(|count| format!("{count}/{denominator}"))
                .collect(),
        );
    }
    options.extend(additive_multiples_upward(numerator, denominator));
    options.extend(additive_multiples_halved(numerator, denominator));
    options.push(vec![format!("{numerator}/{denominator}")]);
    options.extend(additive_multiples(numerator, denominator));
    options.extend(additive_multiples_downward(numerator, denominator));
    for written in fractions_downward(numerator, denominator) {
        options.push(vec![written]);
    }
    for written in fractions_upward(numerator, denominator) {
        options.push(vec![written]);
    }
    // music21 hands each option out once.
    let mut seen: Vec<Vec<String>> = Vec::new();
    options.retain(|option| {
        if seen.contains(option) {
            return false;
        }
        seen.push(option.clone());
        true
    });
    options
}

/// The divisions music21 keeps by hand because no rule produces them: only
/// the two extra readings of a five.
#[must_use]
pub fn division_options_preset(
    numerator: UnsignedIntegerType,
    denominator: UnsignedIntegerType,
) -> Vec<Vec<String>> {
    if numerator != 5 {
        return Vec::new();
    }
    vec![
        vec![
            format!("2/{denominator}"),
            format!("2/{denominator}"),
            format!("1/{denominator}"),
        ],
        vec![
            format!("2/{denominator}"),
            format!("1/{denominator}"),
            format!("2/{denominator}"),
        ],
    ]
}
