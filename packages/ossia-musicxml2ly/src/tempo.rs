//! Metronome marks, a port of the stream-free part of music21's `tempo`.

use crate::{defaults::FloatType, display::Drawn, duration::Duration, notation::Placement};

/// The tempo words music21 knows and the beats per minute each implies,
/// in music21's order.
pub const DEFAULT_TEMPO_VALUES: [(&str, FloatType); 30] = [
    ("larghissimo", 16.0),
    ("largamente", 32.0),
    ("grave", 40.0),
    ("molto adagio", 40.0),
    ("largo", 46.0),
    ("lento", 52.0),
    ("adagio", 56.0),
    ("slow", 56.0),
    ("langsam", 56.0),
    ("larghetto", 60.0),
    ("adagietto", 66.0),
    ("andante", 72.0),
    ("andantino", 80.0),
    ("andante moderato", 83.0),
    ("maestoso", 88.0),
    ("moderato", 92.0),
    ("moderate", 92.0),
    ("allegretto", 108.0),
    ("animato", 120.0),
    ("allegro moderato", 128.0),
    ("allegro", 132.0),
    ("fast", 132.0),
    ("schnell", 132.0),
    ("allegrissimo", 140.0),
    ("molto allegro", 144.0),
    ("très vite", 144.0),
    ("vivace", 160.0),
    ("vivacissimo", 168.0),
    ("presto", 184.0),
    ("prestissimo", 208.0),
];

/// Converts a tempo counted in one note value into the same tempo counted in
/// another, both given in quarter lengths.
///
/// Sixty half notes a minute is a hundred and twenty quarters.
pub fn convert_tempo_by_referent(
    number: FloatType,
    source_quarter_length: FloatType,
    destination_quarter_length: FloatType,
) -> FloatType {
    let seconds_per_source_beat = 60.0 / number;
    let seconds_per_quarter = seconds_per_source_beat / source_quarter_length;
    60.0 / (seconds_per_quarter * destination_quarter_length)
}

/// A number within a millionth of a whole one as that whole number, which is
/// what music21's `numToIntOrFloat` makes of every number a mark is given:
/// a tempo counted in another note value comes back a hair off, and the mark
/// keeps `165`, not `165.00000000000003`.
fn whole_where_nearly(number: FloatType) -> FloatType {
    let rounded = number.round_ties_even();
    if (rounded - number).abs() < 1e-6 {
        rounded
    } else {
        number
    }
}

/// Returns the tempo word music21 pairs with a beats-per-minute value, when
/// one lies within two beats of it. Ties go to the lower value, then the
/// alphabetically earlier word, as music21 sorts them.
pub fn default_text_for_number(number: FloatType) -> Option<&'static str> {
    let mut sorted = DEFAULT_TEMPO_VALUES;
    sorted.sort_by(|left, right| {
        left.1
            .partial_cmp(&right.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.0.cmp(right.0))
    });
    sorted
        .iter()
        .find(|(_, value)| (value - 2.0..=value + 2.0).contains(&number))
        .map(|(text, _)| *text)
}

/// Returns the beats per minute music21 pairs with a tempo word, matching the
/// whole text case-insensitively first and any single word of it second.
pub fn default_number_for_text(text: &str) -> Option<FloatType> {
    let lowered = text.to_lowercase();
    let lookup = |candidate: &str| {
        DEFAULT_TEMPO_VALUES
            .iter()
            .find(|(name, _)| *name == candidate)
            .map(|(_, value)| *value)
    };
    lookup(&lowered).or_else(|| lookup(text)).or_else(|| {
        text.split(' ')
            .filter_map(|word| lookup(&word.to_lowercase()))
            .next_back()
    })
}

/// A metronome marking: a beats-per-minute number, a tempo word, and the
/// note value the number counts.
///
/// Either half may be implied from the other: a number alone picks up the
/// nearest tempo word, and a word alone picks up its conventional number.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct MetronomeMark {
    number: Option<FloatType>,
    text: Option<String>,
    referent: Duration,
    number_implicit: bool,
    text_implicit: bool,
    /// What the mark is played at, where that is not what it says.
    number_sounding: Option<FloatType>,
    parentheses: Drawn<bool>,
    placement: Drawn<Option<Placement>>,
    /// Whether it is left off the page: music21's
    /// `style.hideObjectOnPrint`.
    hidden: Drawn<bool>,
}

impl Default for MetronomeMark {
    /// A mark that says nothing yet: no number, no word, counting quarters.
    /// music21 builds one of these and fills it in.
    fn default() -> Self {
        Self::build(None, None, Duration::quarter())
    }
}

impl MetronomeMark {
    /// Changes the note value the number counts, so `Duration::half()` makes
    /// the number a count of half notes.
    pub fn with_referent(mut self, referent: Duration) -> Self {
        self.referent = referent;
        self
    }

    fn build(number: Option<FloatType>, text: Option<String>, referent: Duration) -> Self {
        let number = number.map(whole_where_nearly);
        let number_implicit = number.is_none();
        let text_implicit = text.is_none();
        let number = number.or_else(|| text.as_deref().and_then(default_number_for_text));
        let text = text.or_else(|| number.and_then(default_text_for_number).map(String::from));
        Self {
            number_implicit: number_implicit && number.is_some(),
            text_implicit: text_implicit && text.is_some(),
            number,
            text,
            referent,
            number_sounding: None,
            parentheses: Drawn(false),
            placement: Drawn(None),
            hidden: Drawn(false),
        }
    }

    /// Says whether the mark is written in parentheses.
    pub fn set_parentheses(&mut self, parentheses: bool) {
        self.parentheses.0 = parentheses;
    }

    /// Says which side of the staff it is written on.
    pub fn set_placement(&mut self, placement: Option<Placement>) {
        self.placement.0 = placement;
    }

    /// The same tempo counted in a different note value: music21's
    /// `getEquivalentByReferent`, so quarter = 60 becomes eighth = 120. The
    /// tempo word is carried over unchanged, implied or not.
    pub fn equivalent_by_referent(&self, referent: Duration) -> MetronomeMark {
        let number = self.number.map(|number| {
            convert_tempo_by_referent(
                number,
                self.referent.quarter_length(),
                referent.quarter_length(),
            )
        });
        Self::build(number, self.text.clone(), referent)
    }

    /// The same number counted in a different note value, so the tempo
    /// itself changes: music21's `getMaintainedNumberWithReferent`.
    pub fn maintained_number_with_referent(&self, referent: Duration) -> MetronomeMark {
        Self::build(self.number, self.text.clone(), referent)
    }

    /// The beats per minute, if known.
    pub fn number(&self) -> Option<FloatType> {
        self.number
    }

    /// Sets the beats per minute, which is then no longer implied. A mark
    /// with no word of its own picks one up, as music21 does.
    pub fn set_number(&mut self, number: Option<FloatType>) {
        let number = number.map(whole_where_nearly);
        self.number = number;
        self.number_implicit = false;
        if self.text.is_none()
            && let Some(number) = number
            && let Some(text) = default_text_for_number(number)
        {
            self.text = Some(text.to_string());
            self.text_implicit = true;
        }
    }

    /// Sets the note value the number counts, leaving the number alone — so
    /// the tempo itself changes.
    pub fn set_referent(&mut self, referent: Duration) {
        self.referent = referent;
    }

    /// The note value the number counts.
    pub fn referent(&self) -> &Duration {
        &self.referent
    }

    /// A mark built to be played at this speed.
    ///
    /// It does not become the mark's number: a mark that says nothing and
    /// sounds at a hundred and sixty-eight still says nothing, which is how
    /// music21 carries a tempo that is played and never written.
    pub fn with_number_sounding(mut self, number: FloatType) -> Self {
        self.number_sounding = Some(number);
        self
    }
}

/// A change of tempo written as an equation between two metronome marks:
/// music21's `MetricModulation`.
///
/// The usual one keeps a number and moves it to another note value --
/// quarter = 60 becoming dotted quarter = 60 -- so the old mark and the new
/// are what the equation is written with. Either side may be given by its
/// note value alone and take its number from the other, and the old side may
/// take it from the mark in force before the modulation.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct MetricModulation {
    old: Option<MetronomeMark>,
    new: Option<MetronomeMark>,
    classical_style: bool,
    maintain_beat: bool,
    transition_symbol: String,
    arrow_direction: Option<String>,
    parentheses: bool,
    placement: Drawn<Option<Placement>>,
}

impl Default for MetricModulation {
    fn default() -> Self {
        Self::new()
    }
}

impl MetricModulation {
    /// A modulation between two marks not yet given, written with `=`.
    pub fn new() -> Self {
        Self {
            old: None,
            new: None,
            classical_style: false,
            maintain_beat: false,
            transition_symbol: "=".to_string(),
            arrow_direction: None,
            parentheses: false,
            placement: Drawn(None),
        }
    }

    /// Says which side of the staff the modulation is written on.
    pub fn set_placement(&mut self, placement: Option<Placement>) {
        self.placement.0 = placement;
    }

    /// Counts the old side in `referent`: the old mark's own tempo counted
    /// that way, or where there is none the tempo of `previous` -- the mark
    /// in force before the modulation -- counted that way, or failing both a
    /// mark with no number yet. music21's `oldReferent` setter.
    pub fn set_old_referent(&mut self, referent: Duration, previous: Option<&MetronomeMark>) {
        self.old = Some(match (&self.old, previous) {
            (Some(old), _) => old.equivalent_by_referent(referent),
            (None, Some(previous)) => previous.equivalent_by_referent(referent),
            (None, None) => MetronomeMark::default().with_referent(referent),
        });
    }

    /// Counts the new side in `referent`: the new mark's own tempo counted
    /// that way, or where there is none the old mark's *number* moved to
    /// that note value -- the modulation proper -- or failing both a mark
    /// with no number yet. music21's `newReferent` setter.
    pub fn set_new_referent(&mut self, referent: Duration) {
        self.new = Some(match (&self.new, &self.old) {
            (Some(new), _) => new.equivalent_by_referent(referent),
            (None, Some(old)) => old.maintained_number_with_referent(referent),
            (None, None) => MetronomeMark::default().with_referent(referent),
        });
    }

    /// Sets whether the equation is written in parentheses.
    pub fn set_parentheses(&mut self, parentheses: bool) {
        self.parentheses = parentheses;
    }
}

#[cfg(test)]
#[path = "../tests/tempo.rs"]
mod tests;
