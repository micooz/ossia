//! music21's `common.numberTools`: quarter lengths kept exact, numbers
//! rounded and written the way music21 writes them, Roman numerals and
//! ordinals.

use std::convert::TryFrom;
use std::fmt::{self, Display};
use std::sync::LazyLock;

use num::bigint::BigInt;
use num::{Integer, One, Signed, ToPrimitive, Zero};
use num_traits::Float;

use crate::defaults::{FloatType, UnsignedIntegerType};
use crate::error::{Error, Result};

macro_rules! define_ordinals {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $($variant:ident => ($display:expr, $lower:expr)),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Copy, Clone, PartialEq, Eq)]
        #[repr(u8)]
        $vis enum $name {
            $($variant),*
        }

        impl TryFrom<UnsignedIntegerType> for $name {
            type Error = crate::error::Error;
            fn try_from(value: UnsignedIntegerType) -> Result<Self, Self::Error> {
                const VARIANTS: &[$name] = &[$($name::$variant),*];
                let idx = value as usize;
                if idx < VARIANTS.len() {
                    Ok(VARIANTS[idx])
                } else {
                    Err(Error::Ordinal(format!(
                        "Invalid {} value: {}",
                        stringify!($name),
                        value
                    )))
                }
            }
        }

        impl TryFrom<&str> for $name {
            type Error = crate::error::Error;
            fn try_from(value: &str) -> Result<Self, Self::Error> {
                match value.to_lowercase().as_str() {
                    $(
                        $lower => Ok($name::$variant),
                    )*
                    _ => Err(Error::Ordinal(format!(
                        "Invalid {} string: {}",
                        stringify!($name),
                        value
                    ))),
                }
            }
        }

        impl Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let s = match self {
                    $(
                        $name::$variant => $display,
                    )*
                };
                write!(f, "{}", s)
            }
        }
    };
}

// Define the musical ordinals (override a few names)
define_ordinals! {
    pub(crate) enum MusicOrdinals {
        Zeroth      => ("Zeroth", "zeroth"),
        Unison      => ("Unison", "unison"),          // instead of First
        Second      => ("Second", "second"),
        Third       => ("Third", "third"),
        Fourth      => ("Fourth", "fourth"),
        Fifth       => ("Fifth", "fifth"),
        Sixth       => ("Sixth", "sixth"),
        Seventh     => ("Seventh", "seventh"),
        Octave      => ("Octave", "octave"),           // instead of Eighth
        Ninth       => ("Ninth", "ninth"),
        Tenth       => ("Tenth", "tenth"),
        Eleventh    => ("Eleventh", "eleventh"),
        Twelfth     => ("Twelfth", "twelfth"),
        Thirteenth  => ("Thirteenth", "thirteenth"),
        Fourteenth  => ("Fourteenth", "fourteenth"),
        DoubleOctave=> ("Double-octave", "double-octave"), // instead of Fifteenth
        Sixteenth   => ("Sixteenth", "sixteenth"),
        Seventeenth => ("Seventeenth", "seventeenth"),
        Eighteenth  => ("Eighteenth", "eighteenth"),
        Nineteenth  => ("Nineteenth", "nineteenth"),
        Twentieth   => ("Twentieth", "twentieth"),
        TwentyFirst => ("Twenty-first", "twenty-first"),
        TripleOctave=> ("Triple-octave", "triple-octave"), // instead of Twenty-second
    }
}

/// music21's plain `ordinals` list, as far as any chord inversion can reach.
pub(crate) const ORDINALS: [&str; 8] = [
    "Zeroth", "First", "Second", "Third", "Fourth", "Fifth", "Sixth", "Seventh",
];

pub(crate) static MUSICAL_ORDINAL_STRINGS: LazyLock<[String; 23]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let val: UnsignedIntegerType = i as UnsignedIntegerType;
        let ordinal = MusicOrdinals::try_from(val).unwrap();
        format!("{ordinal}")
    })
});

/// The same names lowered, for the case-insensitive search an interval name
/// does over all twenty-three of them.
pub(crate) static MUSICAL_ORDINAL_STRINGS_LOWER: LazyLock<[String; 23]> =
    LazyLock::new(|| std::array::from_fn(|i| MUSICAL_ORDINAL_STRINGS[i].to_ascii_lowercase()));

/// music21's `defaults.limitOffsetDenominator`: the largest denominator
/// [`op_frac`] keeps a quarter length as a fraction over.
pub const DENOM_LIMIT: u64 = 65535;

/// music21's `ordinals`: the names of the numbers from nought to
/// twenty-two, in English.
pub const ORDINAL_NAMES: [&str; 23] = [
    "Zeroth",
    "First",
    "Second",
    "Third",
    "Fourth",
    "Fifth",
    "Sixth",
    "Seventh",
    "Eighth",
    "Ninth",
    "Tenth",
    "Eleventh",
    "Twelfth",
    "Thirteenth",
    "Fourteenth",
    "Fifteenth",
    "Sixteenth",
    "Seventeenth",
    "Eighteenth",
    "Nineteenth",
    "Twentieth",
    "Twenty-first",
    "Twenty-second",
];

/// music21's `musicOrdinals`: [`ORDINAL_NAMES`] with an interval's own
/// names for the first, the eighth, the fifteenth and the twenty-second.
pub const MUSIC_ORDINAL_NAMES: [&str; 23] = [
    "Zeroth",
    "Unison",
    "Second",
    "Third",
    "Fourth",
    "Fifth",
    "Sixth",
    "Seventh",
    "Octave",
    "Ninth",
    "Tenth",
    "Eleventh",
    "Twelfth",
    "Thirteenth",
    "Fourteenth",
    "Double-octave",
    "Sixteenth",
    "Seventeenth",
    "Eighteenth",
    "Nineteenth",
    "Twentieth",
    "Twenty-first",
    "Triple-octave",
];

/// A quarter length or an offset as music21 keeps one: a float where a
/// float says it exactly, a fraction where none does.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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

impl OffsetQL {}

/// A whole number or a float, which is what music21's `numToIntOrFloat`
/// and `roundToHalfInteger` give back.
#[derive(Clone, Debug, PartialEq)]
pub enum IntOrFloat {
    /// A whole number, of any size.
    Int(BigInt),
    /// Anything else.
    Float(FloatType),
}

/// The exact fraction a float stands for, in lowest terms, as Python's
/// `float.as_integer_ratio` gives it.
///
/// ```
/// use music21::common::numbertools::float_ratio;
/// use num::BigInt;
///
/// assert_eq!(float_ratio(0.75), Some((BigInt::from(3), BigInt::from(4))));
/// assert_eq!(float_ratio(f64::NAN), None);
/// ```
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
/// ```
/// use music21::common::numbertools::limit_denominator;
/// use num::BigInt;
///
/// let third = limit_denominator(&100_001.into(), &300_001.into(), &65535.into())?;
/// assert_eq!(third, (BigInt::from(1), BigInt::from(3)));
/// # Ok::<(), music21::Error>(())
/// ```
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
/// ```
/// use music21::common::numbertools::{op_frac, OffsetQL};
///
/// assert_eq!(op_frac(0.25)?, OffsetQL::Float(0.25));
/// assert_eq!(
///     op_frac(1.0 / 3.0)?,
///     OffsetQL::Fraction { numerator: 1, denominator: 3 }
/// );
/// assert_eq!(op_frac(0.99999999842)?, OffsetQL::Float(1.0));
/// # Ok::<(), music21::Error>(())
/// ```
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

/// The multiple of a unit nearest a value, as [`nearest_multiple`] finds
/// it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NearestMultiple {
    /// The multiple itself.
    pub multiple: FloatType,
    /// How far the value is from it, to seven decimals.
    pub error: FloatType,
    /// The value less the multiple, to seven decimals.
    pub signed_error: FloatType,
}

/// music21's `_DOT_LOOKUP`: what one to eight dots multiply a length by.
const DOT_MULTIPLIERS: [FloatType; 9] = [
    1.0, 1.5, 1.75, 1.875, 1.9375, 1.96875, 1.984375, 1.9921875, 1.99609375,
];

/// A Roman numeral, upper or lower case, read as a number: music21's
/// `fromRoman`. The medieval `IIII` and `IC` are read too, unless
/// `strict_modern` refuses a subtraction of less than a tenth.
///
/// ```
/// use music21::common::numbertools::from_roman;
///
/// assert_eq!(from_roman("MCDLXXXIX", false)?, 1489);
/// assert_eq!(from_roman("ic", false)?, 99);
/// assert!(from_roman("ic", true).is_err());
/// # Ok::<(), music21::Error>(())
/// ```
///
/// # Errors
///
/// A letter that is not a numeral, or a subtraction no Roman wrote.
pub fn from_roman(text: &str, strict_modern: bool) -> Result<i64> {
    let upper = text.to_uppercase();
    let value_of = |letter: char| match letter {
        'M' => Some(1000),
        'D' => Some(500),
        'C' => Some(100),
        'L' => Some(50),
        'X' => Some(10),
        'V' => Some(5),
        'I' => Some(1),
        _ => None,
    };
    let values: Vec<i64> = upper
        .chars()
        .map(value_of)
        .collect::<Option<_>>()
        .ok_or_else(|| Error::Value(format!("value is not a valid roman numeral: {upper}")))?;
    let mut sum = 0;
    for (index, value) in values.iter().enumerate() {
        let mut value = *value;
        if let Some(next) = values.get(index + 1).copied() {
            if next > value && [1, 10, 100].contains(&value) {
                if strict_modern && next >= value * 10 {
                    return Err(Error::Value(format!(
                        "input contains an invalid subtraction element (modern interpretation): \
                         {text}"
                    )));
                }
                value = -value;
            } else if next > value {
                return Err(Error::Value(format!(
                    "input contains an invalid subtraction element: {text}"
                )));
            }
        }
        sum += value;
    }
    Ok(sum)
}

/// A number from 1 to 3999 as a Roman numeral: music21's `toRoman`.
///
/// ```
/// use music21::common::numbertools::to_roman;
///
/// assert_eq!(to_roman(1999)?, "MCMXCIX");
/// assert!(to_roman(0).is_err());
/// # Ok::<(), music21::Error>(())
/// ```
///
/// # Errors
///
/// A number outside that range.
pub fn to_roman(number: i64) -> Result<String> {
    if !(1..4000).contains(&number) {
        return Err(Error::Value(
            "Argument must be between 1 and 3999".to_string(),
        ));
    }
    const NUMERALS: [(i64, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut rest = number;
    let mut written = String::new();
    for (value, numeral) in NUMERALS {
        let count = rest / value;
        written.push_str(&numeral.repeat(count as usize));
        rest -= value * count;
    }
    Ok(written)
}
