//! Partition meter ratios into groups for display and beat validation.
//! When several groupings fit, use the first conventional one.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use crate::defaults::{FloatType, UnsignedIntegerType};
use crate::error::{Error, Result};
use crate::meter::tools;

/// The partition options of each ratio asked for so far, as music21 keeps
/// its `getPartitionOptions` in an `lru_cache`: every time signature
/// divides its spans several levels deep, and building the options as text
/// each time was most of what making one cost.
type Options = Arc<[Vec<String>]>;
static OPTIONS: LazyLock<Mutex<HashMap<(UnsignedIntegerType, UnsignedIntegerType), Options>>> =
    LazyLock::new(Mutex::default);

/// The ways a ratio divides: the conventional options, kept.
fn options_of(numerator: UnsignedIntegerType, denominator: UnsignedIntegerType) -> Options {
    let key = (numerator, denominator);
    let mut kept = OPTIONS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(found) = kept.get(&key) {
        return Arc::clone(found);
    }
    let made: Options = built_options(numerator, denominator).into();
    kept.insert(key, Arc::clone(&made));
    made
}

/// The options built afresh: the algorithmic ones, then the presets, each
/// once and none empty.
fn built_options(
    numerator: UnsignedIntegerType,
    denominator: UnsignedIntegerType,
) -> Vec<Vec<String>> {
    let mut options = tools::division_options_algo(numerator, denominator);
    options.extend(tools::division_options_preset(numerator, denominator));
    let mut seen = Vec::new();
    options.retain(|option| {
        if option.is_empty() || seen.contains(option) {
            return false;
        }
        seen.push(option.clone());
        true
    });
    options
}

/// How close two quarter lengths must be to count as the same boundary.
const OFFSET_TOLERANCE: FloatType = 1e-9;

/// A written span of a bar, optionally divided into smaller spans.
#[derive(Clone, Debug, PartialEq)]
pub struct MeterTerminal {
    numerator: UnsignedIntegerType,
    denominator: UnsignedIntegerType,
    /// What this span is itself divided into, if anything. A terminal with
    /// parts is music21's `MeterSequence`; one without is a leaf.
    parts: Vec<MeterTerminal>,
    /// Whether this was written with its numerators summed over one
    /// denominator, `3+2/8`, rather than part by part, `3/8+2/8`: music21's
    /// `summedNumerator`.
    summed_numerator: bool,
}

impl MeterTerminal {
    /// A span of `numerator/denominator`, undivided. A
    /// numerator of nought is a span of no length, which is what music21's
    /// `MeterTerminal()` given nothing is.
    pub fn new(numerator: UnsignedIntegerType, denominator: UnsignedIntegerType) -> Result<Self> {
        if denominator == 0 {
            return Err(Error::Meter(
                "a meter terminal denominator must be non-zero".to_string(),
            ));
        }
        Ok(Self {
            numerator,
            denominator,
            parts: Vec::new(),
            summed_numerator: false,
        })
    }

    /// The same, read from `"3/8"`.
    pub fn from_ratio_string(ratio: &str) -> Result<Self> {
        let (numerator, denominator) = split_ratio(ratio)?;
        Self::new(numerator, denominator)
    }

    /// A span written as parts joined by `+`, each part a ratio: music21's
    /// `MeterSequence('2/4+2/4')`, which is a bar of four quarters divided in
    /// two. A part written as a bare numerator takes the denominator of the
    /// next part that gives one, so `3+2/8` is three eighths and two eighths.
    ///
    /// The span itself is written over the denominator its parts share, or
    /// the least one they all divide into: `3/4+2/4+1/8` is `11/8`.
    ///
    /// A span written with a bare numerator is one whose numerators were
    /// summed, and says so: [`Self::summed_numerator`].
    pub fn from_partition_string(written: &str) -> Result<Self> {
        let mut parts = Vec::new();
        let tokens: Vec<&str> = written.split('+').map(str::trim).collect();
        // Read from the right, so a bare numerator can take the denominator
        // of the part that follows it.
        let mut denominators: Vec<UnsignedIntegerType> = vec![0; tokens.len()];
        let mut carried = None;
        for (index, token) in tokens.iter().enumerate().rev() {
            if let Some((_, denominator)) = token.split_once('/') {
                carried = Some(parse_number(denominator)?);
            }
            denominators[index] = carried.ok_or_else(|| {
                Error::Meter(format!(
                    "cannot read a denominator from {token:?} in {written:?}"
                ))
            })?;
        }

        parts.reserve(tokens.len());
        for (token, denominator) in tokens.iter().zip(denominators) {
            let numerator = parse_number(token.split('/').next().unwrap_or(token))?;
            parts.push(Self::new(numerator, denominator)?);
        }
        let mut span = Self::from_parts(parts, written)?;
        span.summed_numerator = tokens.iter().any(|token| !token.contains('/'));
        Ok(span)
    }

    /// Whether this span was written with its numerators summed over one
    /// denominator, as `3+2/8` is and `3/8+2/8` is not: music21's
    /// `summedNumerator`. The two are the same parts; what differs is how
    /// the meter is printed, and that a bar written this way is beamed in the
    /// parts it was written in.
    #[must_use]
    pub fn summed_numerator(&self) -> bool {
        self.summed_numerator
    }

    /// The same span, saying whether its numerators are written summed:
    /// music21's `modify(summedNumerator=...)`.
    pub fn with_summed_numerator(&self, summed: bool) -> Self {
        let mut out = self.clone();
        out.summed_numerator = summed;
        out
    }

    /// A span of `numerator/denominator` divided into `parts`, taken as
    /// given: music21's `makeSequence`, which does not check that the parts
    /// come to the ratio. No parts at all is an undivided span.
    pub fn sequence(
        numerator: UnsignedIntegerType,
        denominator: UnsignedIntegerType,
        parts: Vec<Self>,
    ) -> Result<Self> {
        let mut span = Self::new(numerator, denominator)?;
        span.parts = parts;
        Ok(span)
    }

    fn from_parts(mut parts: Vec<Self>, written: &str) -> Result<Self> {
        if parts.len() == 1 {
            // One part joined to nothing is just that span, as music21 reads
            // `MeterSequence('4/4')` -- the sequence wrapping is the caller's.
            return Ok(parts.remove(0));
        }
        Self::joining(parts, written)
    }

    /// A span written over what its parts come to, divided into them: the
    /// ratio is read off the parts rather than given, which is music21's
    /// `_updateRatio`.
    fn joining(parts: Vec<Self>, written: &str) -> Result<Self> {
        let shared = parts
            .iter()
            .map(Self::denominator)
            .reduce(num::integer::lcm)
            .ok_or_else(|| Error::Meter(format!("{written:?} is no meter at all")))?;
        let total = parts
            .iter()
            .map(|part| part.numerator() * (shared / part.denominator()))
            .sum();
        Self::sequence(total, shared, parts)
    }

    /// The numerator this span is written with.
    #[must_use]
    pub fn numerator(&self) -> UnsignedIntegerType {
        self.numerator
    }

    /// The denominator this span is written with.
    #[must_use]
    pub fn denominator(&self) -> UnsignedIntegerType {
        self.denominator
    }

    /// How long this span is in quarter notes.
    #[must_use]
    pub fn quarter_length(&self) -> FloatType {
        FloatType::from(self.numerator) * (4.0 / FloatType::from(self.denominator))
    }

    /// What this span is divided into. Empty where it is a leaf.
    #[must_use]
    pub fn parts(&self) -> &[MeterTerminal] {
        &self.parts
    }

    /// The same span with the part at `index` replaced by `value`, which has
    /// to be written over the same ratio: music21's `setIndex`.
    pub fn set_index(&self, index: usize, value: Self) -> Result<Self> {
        let current = self
            .parts
            .get(index)
            .ok_or_else(|| Error::Meter(format!("MeterSequence does not have entry {index}.")))?;
        if !value.ratio_equal(current) {
            return Err(Error::Meter(format!(
                "cannot insert {value} into space of {current}"
            )));
        }
        let mut out = self.clone();
        out.parts[index] = value;
        Ok(out)
    }

    /// How many parts this span has at its top level, music21's `len`.
    #[must_use]
    pub fn len(&self) -> usize {
        self.parts.len()
    }

    /// Whether another span is written over the same ratio: music21's
    /// `ratioEqual`. Two spans may weigh differently and be divided
    /// differently and still be the same meter.
    #[must_use]
    pub fn ratio_equal(&self, other: &Self) -> bool {
        self.numerator == other.numerator && self.denominator == other.denominator
    }

    /// This span divided into the parts named, as `["2/8", "3/8"]`: music21's
    /// `partitionedByList` given ratios.
    ///
    /// The parts must come to what this span already is; a partition that
    /// lengthened or shortened the bar would not be one.
    pub fn partitioned_by_parts(&self, parts: &[&str]) -> Result<Self> {
        let mut built = Vec::with_capacity(parts.len());
        for part in parts {
            built.push(MeterTerminal::from_ratio_string(part)?);
        }
        let total: FloatType = built.iter().map(MeterTerminal::quarter_length).sum();
        if (total - self.quarter_length()).abs() > OFFSET_TOLERANCE {
            return Err(Error::Meter(format!(
                "Cannot set partition by {}",
                python_list(parts)
            )));
        }
        let mut out = self.clone();
        out.parts = built;
        Ok(out)
    }

    /// This span divided into `count` parts, the way music21 divides it:
    /// music21's `partitionedByCount`.
    ///
    /// The first of the available partitions with that many parts wins. A
    /// count nothing divides into leaves the first option standing, which is
    /// music21's `loadDefault`.
    pub fn partitioned_by_count(&self, count: usize, load_default: bool) -> Result<Self> {
        let options = options_of(self.numerator, self.denominator);
        let chosen = options.iter().find(|option| option.len() == count);
        let chosen = match chosen {
            Some(option) => option,
            None => {
                if !load_default || options.is_empty() {
                    return Err(Error::Meter(format!(
                        "Cannot set partition by {count} ({}/{})",
                        self.numerator, self.denominator
                    )));
                }
                &options[0]
            }
        };
        let borrowed: Vec<&str> = chosen.iter().map(String::as_str).collect();
        self.partitioned_by_parts(&borrowed)
    }

    /// This span divided by a list of numerators, as `[3, 1]` for
    /// `{3/4+1/4}`: music21's `partitionedByList`.
    ///
    /// music21 reads the list against this span's own denominator where the
    /// numerators come to its numerator, and against a finer one where they
    /// come to a multiple of it — `[1, 1, 1, 1]` of a `2/4` bar is four
    /// eighths, not four quarters.
    ///
    /// Failing both, it looks for a division of its own whose numerators are
    /// the ones asked for, which is how `[1, 1]` of a `4/4` bar comes out as
    /// two halves and `[1]` as a whole.
    pub fn partitioned_by_list(&self, numerators: &[UnsignedIntegerType]) -> Result<Self> {
        if numerators.is_empty() {
            return Err(Error::Meter(
                "cannot partition a meter into nothing".to_string(),
            ));
        }
        let total: UnsignedIntegerType = numerators.iter().sum();
        for multiple in 1..=8 {
            if total != self.numerator * multiple {
                continue;
            }
            let denominator = self.denominator * multiple;
            let parts: Vec<String> = numerators
                .iter()
                .map(|numerator| format!("{numerator}/{denominator}"))
                .collect();
            let borrowed: Vec<&str> = parts.iter().map(String::as_str).collect();
            return self.partitioned_by_parts(&borrowed);
        }
        let asked: Vec<UnsignedIntegerType> = numerators.to_vec();
        let options = options_of(self.numerator, self.denominator);
        let matching = options.iter().find(|option| {
            option
                .iter()
                .map(|part| {
                    part.split('/')
                        .next()
                        .and_then(|numerator| numerator.parse().ok())
                })
                .collect::<Option<Vec<UnsignedIntegerType>>>()
                == Some(asked.clone())
        });
        if let Some(option) = matching {
            let borrowed: Vec<&str> = option.iter().map(String::as_str).collect();
            return self.partitioned_by_parts(&borrowed);
        }
        Err(Error::Meter(format!(
            "Cannot set partition by {} ({}/{})",
            python_list(numerators),
            self.numerator,
            self.denominator
        )))
    }

    /// This span with every part divided again, the way music21 divides it
    /// when nobody has said how: music21's `subdividedPartitionsEqual`.
    ///
    /// `divisions` says how many parts each part becomes; `None` asks for
    /// the division each part conventionally takes — two for a part written
    /// in a binary numerator, three for one written in three, and threes for
    /// the compound numerators. A part nothing divides into is an error,
    /// which is what music21 raises and what a meter written in notes
    /// shorter than a 128th is forgiven.
    pub fn subdivided_partitions_equal(&self, divisions: Option<usize>) -> Result<Self> {
        let mut out = self.clone();
        for part in &mut out.parts {
            let count = match divisions {
                Some(count) => count,
                None => match part.numerator {
                    1 | 2 | 4 | 8 | 16 | 32 | 64 => 2,
                    3 => 3,
                    6 | 9 | 12 | 15 | 18 | 21 | 24 | 27 => (part.numerator / 3) as usize,
                    other => other as usize,
                },
            };
            *part = part.partitioned_by_count(count, false)?;
        }
        Ok(out)
    }

    /// The parts written out without the braces around them: music21's
    /// `partitionDisplay`, so a bar of `2/4+6/8` reads as it was written.
    #[must_use]
    pub fn partition_display(&self) -> String {
        self.parts
            .iter()
            .map(MeterTerminal::to_string)
            .collect::<Vec<String>>()
            .join("+")
    }

    /// This span divided into `count` parts, as a new sequence: music21's
    /// `subdivideByCount`. A count
    /// it cannot be divided into is an error.
    pub fn subdivide_by_count(&self, count: usize) -> Result<Self> {
        let out = Self::new(self.numerator, self.denominator)?;
        out.partitioned_by_count(count, false)
    }

    /// How this span is written: `3/4` undivided, `{1/4+1/4+1/4}` divided.
    #[must_use]
    pub fn partition_string(&self) -> String {
        if self.parts.is_empty() {
            return format!("{}/{}", self.numerator, self.denominator);
        }
        let inner: Vec<String> = self
            .parts
            .iter()
            .map(MeterTerminal::partition_string)
            .collect();
        format!("{{{}}}", inner.join("+"))
    }
}

impl std::fmt::Display for MeterTerminal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.partition_string())
    }
}

/// A list of parts as Python prints it, since music21 names a partition it
/// cannot set by printing the list it was handed: `['3/4', '1/8']` for the
/// written parts, `[1, 1]` for their numerators.
fn python_list<T: std::fmt::Display>(parts: &[T]) -> String {
    let quote = |part: &T| {
        let written = part.to_string();
        if written.parse::<FloatType>().is_ok() {
            written
        } else {
            format!("'{written}'")
        }
    };
    format!(
        "[{}]",
        parts.iter().map(quote).collect::<Vec<String>>().join(", ")
    )
}

/// One of the numbers a meter is written with.
fn parse_number(text: &str) -> Result<UnsignedIntegerType> {
    text.trim()
        .parse()
        .map_err(|_| Error::Meter(format!("{text:?} is not a number a meter is written with")))
}

/// `"3/8"` as the two numbers it is written with.
fn split_ratio(ratio: &str) -> Result<(UnsignedIntegerType, UnsignedIntegerType)> {
    let trimmed = ratio.trim();
    let (numerator, denominator) = trimmed.split_once('/').ok_or_else(|| {
        Error::Meter(format!(
            "a meter terminal is written numerator/denominator, not {ratio:?}"
        ))
    })?;
    let read = |part: &str, label: &str| {
        part.trim()
            .parse::<UnsignedIntegerType>()
            .map_err(|_| Error::Meter(format!("cannot read a {label} from {part:?} in {ratio:?}")))
    };
    Ok((
        read(numerator, "numerator")?,
        read(denominator, "denominator")?,
    ))
}
