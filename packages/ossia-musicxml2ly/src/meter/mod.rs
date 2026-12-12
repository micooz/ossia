//! Time signatures, additive groupings and bar lengths for MusicXML measures.

pub(crate) mod sequence;
pub(crate) mod tools;

pub(crate) use sequence::MeterTerminal;

use crate::defaults::{FloatType, UnsignedIntegerType};
use crate::duration::Duration;
use crate::error::{Error, Result};

/// A time signature, such as `4/4` or `6/8`.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct TimeSignature {
    numerator: UnsignedIntegerType,
    denominator: UnsignedIntegerType,
    favor_compound: bool,
    display_sequence: MeterTerminal,
    beat_sequence: MeterTerminal,
    beam_sequence: MeterTerminal,
    /// How the signature is drawn where it is not drawn as numbers.
    symbol: Option<String>,
    symbolize_denominator: bool,
    color: crate::display::Color,
    /// Whether this is an earlier measure's meter standing a second time.
    restated: crate::display::Drawn<bool>,
    hidden: crate::display::Drawn<bool>,
    /// A bar length written over the meter's own: music21's
    /// `_overriddenBarDuration`, which contradicts the meter on purpose.
    overridden_bar_duration: Option<Duration>,
}

impl Default for TimeSignature {
    /// Returns `4/4`, matching music21's default `TimeSignature()`.
    fn default() -> Self {
        Self::common()
    }
}

/// The largest numerator a [`TimeSignature`] takes. A meter is built with
/// a part for each beat it counts, so the limit bounds the work one
/// signature costs; meters in use count far fewer.
pub const MAX_NUMERATOR: UnsignedIntegerType = 10_000;

impl TimeSignature {
    /// Creates a time signature from a numerator and denominator.
    ///
    /// Both must be non-zero, and the numerator no more than
    /// [`MAX_NUMERATOR`]. The denominator need not be a power of two —
    /// music21 accepts irrational meters such as `4/3`, and so does this.
    pub fn new(numerator: UnsignedIntegerType, denominator: UnsignedIntegerType) -> Result<Self> {
        if numerator == 0 {
            return Err(Error::Meter(
                "time signature numerator must be non-zero".to_string(),
            ));
        }
        if denominator == 0 {
            return Err(Error::Meter(
                "time signature denominator must be non-zero".to_string(),
            ));
        }
        if numerator > MAX_NUMERATOR {
            return Err(Error::Meter(format!(
                "time signature numerator {numerator} is more than {MAX_NUMERATOR}"
            )));
        }
        let mut signature = Self {
            numerator,
            denominator,
            favor_compound: favor_compound(numerator, denominator, None),
            display_sequence: whole_bar(numerator, denominator)?,
            beat_sequence: whole_bar(numerator, denominator)?,
            beam_sequence: whole_bar(numerator, denominator)?,
            symbol: None,
            symbolize_denominator: false,
            color: crate::display::Drawn(None),
            restated: crate::display::Drawn(false),
            hidden: crate::display::Drawn(false),
            overridden_bar_duration: None,
        };
        signature.set_default_partitions()?;
        Ok(signature)
    }

    /// How the signature is drawn where it is not drawn as numbers: music21's
    /// `symbol`, `common` for the C of `4/4` or `cut` for the struck C of
    /// `2/2`, and nothing where it is written as numbers.
    pub fn symbol(&self) -> Option<&str> {
        self.symbol.as_deref()
    }

    /// Says how the signature is drawn, or that it is written as numbers.
    pub fn set_symbol(&mut self, symbol: Option<String>) {
        self.symbol = symbol.filter(|symbol| !symbol.is_empty());
    }

    /// Says whether the denominator is drawn as a note.
    pub fn set_symbolize_denominator(&mut self, symbolize: bool) {
        self.symbolize_denominator = symbolize;
    }

    /// Sets the colour the signature is drawn in.
    pub fn set_color(&mut self, color: Option<String>) {
        self.color.0 = color;
    }

    /// Says whether the signature is left off the page.
    pub fn set_hidden(&mut self, hidden: bool) {
        self.hidden.0 = hidden;
    }

    fn set_default_partitions(&mut self) -> Result<()> {
        self.set_default_beam_partitions()?;
        self.set_default_beat_partitions()
    }

    /// music21's `_setDefaultBeamPartitions`: a short bar of short notes is
    /// beamed all together, and anything else in the groups its numerator is
    /// felt in.
    ///
    /// A meter written additively is beamed by these rules too — music21
    /// beams `"3/8+2/8"` as `{2/8+3/8}`, by the rule for a five, and not in
    /// the parts it was written in. One written with its numerators summed,
    /// `"3+2/8"`, is the exception: it is left in the parts it was written in.
    fn set_default_beam_partitions(&mut self) -> Result<()> {
        let numerator = self.numerator;
        let denominator = self.denominator;
        if self.beam_sequence.summed_numerator() {
            return Ok(());
        }
        if (denominator == 8 && matches!(numerator, 1..=3))
            || (denominator == 16 && matches!(numerator, 1..=5))
            || (denominator == 32 && matches!(numerator, 1..=11))
        {
            return Ok(());
        }
        let beams = &self.beam_sequence;
        self.beam_sequence = match numerator {
            2..=4 => {
                let mut beams = beams.partitioned_by_count(numerator as usize, false)?;
                if denominator == 4 {
                    for index in 0..beams.len() {
                        let divided = beams.parts()[index].subdivide_by_count(2)?;
                        beams = beams.set_index(index, divided)?;
                    }
                }
                beams
            }
            5 => {
                let mut beams = beams.partitioned_by_list(&[2, 3])?;
                if denominator == 4 {
                    for (index, count) in [2, 3].into_iter().enumerate() {
                        let divided = beams.parts()[index].subdivide_by_count(count)?;
                        beams = beams.set_index(index, divided)?;
                    }
                }
                beams
            }
            7 => beams.partitioned_by_count(3, false)?,
            // Every compound numerator is beamed in threes.
            other if other >= 6 && other.is_multiple_of(3) => {
                beams.partitioned_by_list(&vec![3; (other / 3) as usize])?
            }
            _ => return Ok(()),
        };
        Ok(())
    }

    /// music21's `_setDefaultBeatPartitions`: the top-level count of the bar,
    /// then each beat divided into what it is felt in.
    ///
    /// A meter written additively is counted in the parts it was written in,
    /// each keeping the note it was written in — `"2/4+3/8"` is counted
    /// `{{1/4+1/4}+{1/8+1/8+1/8}}`.
    fn set_default_beat_partitions(&mut self) -> Result<()> {
        let numerator = self.numerator;
        let compound = self.favor_compound;
        let beats = &self.beat_sequence;
        self.beat_sequence = if self.display_sequence.len() == 1 {
            match numerator {
                2 => beats.partitioned_by_count(2, false)?,
                6 if compound => beats.partitioned_by_count(2, false)?,
                3 if compound => beats.partitioned_by_count(1, false)?,
                3 => beats.partitioned_by_list(&[1, 1, 1])?,
                9 if compound => beats.partitioned_by_list(&[3, 3, 3])?,
                4 => beats.partitioned_by_count(4, false)?,
                12 if compound => beats.partitioned_by_count(4, false)?,
                other if other >= 15 && other.is_multiple_of(3) && compound => {
                    beats.partitioned_by_list(&vec![3; (other / 3) as usize])?
                }
                other => beats.partitioned_by_count(other as usize, false)?,
            }
        } else {
            let written: Vec<String> = self
                .display_sequence
                .parts()
                .iter()
                .map(|part| format!("{}/{}", part.numerator(), part.denominator()))
                .collect();
            let borrowed: Vec<&str> = written.iter().map(String::as_str).collect();
            beats.partitioned_by_parts(&borrowed)?
        };
        if self.beat_sequence.len() > 1 {
            // music21 forgives a bar written in notes shorter than a 128th
            // for being too short to divide again, and nothing else.
            match self.beat_sequence.subdivided_partitions_equal(None) {
                Ok(divided) => self.beat_sequence = divided,
                Err(error) if self.denominator >= 128 => {
                    let _ = error;
                }
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    /// Parses a `"numerator/denominator"` string such as `"6/8"`.
    ///
    /// music21 writes more than a bare ratio here. A word before the ratio
    /// says how the beat is felt — `"slow 6/8"` is counted in six and
    /// `"fast 6/8"` in two — and a meter can be written additively, as
    /// `"3/8+2/8"` or `"3+2/8"`, where a numerator with no denominator of
    /// its own takes the next one written. What the parts add up to is the
    /// meter this returns; how they are grouped is [`Self::parts`].
    pub fn from_ratio_string(ratio: &str) -> Result<Self> {
        let parts = Self::parts(ratio)?;
        if parts.iter().any(|(_, part)| *part == 0) {
            return Err(Error::Meter(format!(
                "time signature denominator must be non-zero: {ratio}"
            )));
        }
        let word = division_word(ratio);
        let summed = ratio.split('+').any(|part| !part.contains('/'));
        let denominator = parts[0].1;
        if parts.iter().all(|(_, part)| *part == denominator) {
            let numerator = parts
                .iter()
                .fold(0, |sum: UnsignedIntegerType, (count, _)| {
                    sum.saturating_add(*count)
                });
            let mut signature = Self::new(numerator, denominator)?;
            signature.write_as(&parts, word, summed)?;
            return Ok(signature);
        }
        // Parts measured in different notes: what they come to together is
        // the meter, over the shortest note any of them is written in.
        let denominator = parts
            .iter()
            .map(|(_, part)| *part)
            .max()
            .unwrap_or(denominator);
        let numerator = parts
            .iter()
            .fold(0, |sum: UnsignedIntegerType, (count, part)| {
                sum.saturating_add(count.saturating_mul(denominator / part))
            });
        let mut signature = Self::new(numerator, denominator)?;
        signature.write_as(&parts, word, summed)?;
        Ok(signature)
    }

    /// Records how the meter was written — the parts it was written in, and
    /// the word saying how it is counted — and rebuilds what depends on
    /// either.
    fn write_as(
        &mut self,
        parts: &[(UnsignedIntegerType, UnsignedIntegerType)],
        word: Option<&str>,
        summed: bool,
    ) -> Result<()> {
        self.favor_compound = favor_compound(self.numerator, self.denominator, word);
        self.beat_sequence = whole_bar(self.numerator, self.denominator)?;
        self.beam_sequence = whole_bar(self.numerator, self.denominator)?;
        if parts.len() > 1 {
            // music21 reads every sequence out of the one string, and a
            // sequence read from its parts weighs one for each of them --
            // which is not what partitioning a bar into the same parts
            // gives, since that shares out the one the bar weighed. The
            // beams and the beats begin as written; the rules by numerator
            // then either replace those parts or leave them standing.
            let written = parts
                .iter()
                .map(|(count, part)| format!("{count}/{part}"))
                .collect::<Vec<_>>()
                .join("+");
            let loaded = MeterTerminal::from_partition_string(&written)?;
            self.display_sequence = loaded.clone();
            self.beat_sequence = loaded.clone();
            self.beam_sequence = loaded;
        }
        // Every sequence is read from the one string, so each says how that
        // string was written.
        for sequence in [
            &mut self.display_sequence,
            &mut self.beat_sequence,
            &mut self.beam_sequence,
        ] {
            *sequence = sequence.with_summed_numerator(summed);
        }
        self.set_default_partitions()
    }

    /// The `(numerator, denominator)` pairs a meter string is written in,
    /// in the order written: music21's `slashMixedToFraction`.
    ///
    /// `"3/8+2/8"` is two parts and `"6/8"` is one. A part written as a bare
    /// numerator takes the denominator of the next part that has one, which
    /// is how `"3+2/8"` is two eighth-note parts; a string whose last part
    /// says no denominator at all says nothing about how it is measured, and
    /// is refused.
    pub fn parts(ratio: &str) -> Result<Vec<(UnsignedIntegerType, UnsignedIntegerType)>> {
        let unworded = without_division_word(ratio);
        let written = unworded.trim();
        if written.is_empty() {
            return Err(Error::Meter("a time signature says nothing".to_string()));
        }
        let mut pre: Vec<(UnsignedIntegerType, Option<UnsignedIntegerType>)> = Vec::new();
        for part in written.split('+') {
            let part = part.trim();
            match part.split_once('/') {
                Some((numerator, denominator)) => pre.push((
                    Self::count(numerator, "numerator", written)?,
                    Some(Self::count(denominator, "denominator", written)?),
                )),
                None => pre.push((Self::count(part, "numerator", written)?, None)),
            }
        }
        let mut out = Vec::with_capacity(pre.len());
        for (index, (numerator, denominator)) in pre.iter().enumerate() {
            let denominator = match denominator {
                Some(denominator) => *denominator,
                None => pre[index + 1..]
                    .iter()
                    .find_map(|(_, later)| *later)
                    .ok_or_else(|| {
                        Error::Meter(format!(
                            "cannot match a denominator to every numerator in {written:?}"
                        ))
                    })?,
            };
            out.push((*numerator, denominator));
        }
        Ok(out)
    }

    /// One number out of a meter string, with the word music21 allows before
    /// it — `"slow 6"` is six — taken off first.
    fn count(part: &str, label: &str, ratio: &str) -> Result<UnsignedIntegerType> {
        let digits = part
            .trim()
            .rsplit(|character: char| character.is_whitespace())
            .next()
            .unwrap_or("")
            .trim();
        digits
            .parse::<UnsignedIntegerType>()
            .map_err(|_| Error::Meter(format!("cannot read a {label} from {part:?} in {ratio:?}")))
    }

    /// Returns common time, `4/4`.
    pub fn common() -> Self {
        Self::new(4, 4).expect("4/4 is a meter")
    }

    /// Returns the numerator.
    pub fn numerator(&self) -> UnsignedIntegerType {
        self.numerator
    }

    /// Returns the denominator.
    pub fn denominator(&self) -> UnsignedIntegerType {
        self.denominator
    }

    /// Returns the `"numerator/denominator"` spelling.
    pub fn ratio_string(&self) -> String {
        // music21 reads this off the display sequence, so a bar written
        // additively says what it was written as. The parts come back in
        // the order they were written, which is what makes `2/8+3/8` and
        // `3/8+2/8` different meters rather than two spellings of `5/8`.
        if self.display_sequence.len() > 1 {
            return self.display_sequence.partition_display();
        }
        format!("{}/{}", self.numerator, self.denominator)
    }

    /// Returns the length of one bar in quarter lengths.
    pub fn bar_quarter_length(&self) -> FloatType {
        FloatType::from(self.numerator) * 4.0 / FloatType::from(self.denominator)
    }
}

impl std::fmt::Display for TimeSignature {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.ratio_string())
    }
}

/// An undivided bar starts as a sequence containing a single span.
fn whole_bar(
    numerator: UnsignedIntegerType,
    denominator: UnsignedIntegerType,
) -> Result<MeterTerminal> {
    let whole = format!("{numerator}/{denominator}");
    MeterTerminal::new(numerator, denominator)?.partitioned_by_parts(&[whole.as_str()])
}

/// The word music21 allows beside a ratio, saying how the bar is counted:
/// `"slow 6/8"` is counted in six and `"fast 6/8"` in two. music21 looks for
/// it anywhere in the string and in any case, so `"6/8 Fast"` says it too.
fn division_word(ratio: &str) -> Option<&'static str> {
    let lower = ratio.to_ascii_lowercase();
    if lower.contains("slow") {
        Some("slow")
    } else if lower.contains("fast") {
        Some("fast")
    } else {
        None
    }
}

/// The ratio with the word saying how it is counted taken out.
fn without_division_word(ratio: &str) -> String {
    let mut out = ratio.to_string();
    for word in ["slow", "fast"] {
        while let Some(at) = out.to_ascii_lowercase().find(word) {
            out.replace_range(at..at + word.len(), " ");
        }
    }
    out
}

/// Whether a bar is felt in compound beats: music21's `favorCompound`.
///
/// The word written before the ratio decides it where there is one. Where
/// there is not, a bare three written in quarters or longer is felt slow,
/// which is what counts `3/4` in three while `3/8` is counted in one.
fn favor_compound(
    numerator: UnsignedIntegerType,
    denominator: UnsignedIntegerType,
    word: Option<&str>,
) -> bool {
    match word {
        Some("slow") => false,
        Some("fast") => true,
        _ => !(numerator == 3 && denominator < 8),
    }
}

#[cfg(test)]
#[path = "../../tests/meter/mod.rs"]
mod tests;
