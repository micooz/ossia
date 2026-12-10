//! Metronome marks, a port of the stream-free part of music21's `tempo`.

use crate::{
    defaults::FloatType,
    display::Drawn,
    duration::Duration,
    error::{Error, Result},
    notation::Placement,
};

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
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[must_use]
pub struct MetronomeMark {
    number: Option<FloatType>,
    text: Option<String>,
    referent: Duration,
    number_implicit: bool,
    text_implicit: bool,
    /// What the mark is played at, where that is not what it says.
    #[cfg_attr(feature = "serde", serde(default))]
    number_sounding: Option<FloatType>,
    #[cfg_attr(feature = "serde", serde(default))]
    parentheses: Drawn<bool>,
    #[cfg_attr(feature = "serde", serde(default))]
    placement: Drawn<Option<Placement>>,
    /// Whether it is left off the page: music21's
    /// `style.hideObjectOnPrint`.
    #[cfg_attr(feature = "serde", serde(default))]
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
    /// A mark of `number` beats per minute, counting quarter notes, with the
    /// tempo word implied from the number when one is close enough.
    pub fn new(number: FloatType) -> Self {
        Self::build(Some(number), None, Duration::quarter())
    }

    /// A mark from a tempo word alone, with the number implied from the word
    /// when music21 knows it.
    pub fn from_text(text: impl Into<String>) -> Self {
        Self::build(None, Some(text.into()), Duration::quarter())
    }

    /// A mark carrying both an explicit number and an explicit word.
    pub fn with_number_and_text(number: FloatType, text: impl Into<String>) -> Self {
        Self::build(Some(number), Some(text.into()), Duration::quarter())
    }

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

    /// Whether the mark is left off the page: music21's
    /// `style.hideObjectOnPrint`.
    pub fn hidden(&self) -> bool {
        self.hidden.0
    }

    /// Leaves the mark off the page, or puts it back.
    pub fn set_hidden(&mut self, hidden: bool) {
        self.hidden.0 = hidden;
    }

    /// Whether the mark is written in parentheses: music21's
    /// `parentheses`.
    pub fn parentheses(&self) -> bool {
        self.parentheses.0
    }

    /// Says whether the mark is written in parentheses.
    pub fn set_parentheses(&mut self, parentheses: bool) {
        self.parentheses.0 = parentheses;
    }

    /// Which side of the staff it is written on, where the score says.
    pub fn placement(&self) -> Option<Placement> {
        self.placement.0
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

    /// Sets the tempo word, which is then no longer implied. A mark with no
    /// number of its own picks one up.
    pub fn set_text(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.text_implicit = false;
        if self.number.is_none()
            && let Some(number) = default_number_for_text(&text)
        {
            self.number = Some(number);
            self.number_implicit = true;
        }
        self.text = Some(text);
    }

    /// Sets the note value the number counts, leaving the number alone — so
    /// the tempo itself changes.
    pub fn set_referent(&mut self, referent: Duration) {
        self.referent = referent;
    }

    /// The tempo word, if any.
    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    /// The mark as music21's `repr` writes it: the word, the referent and
    /// the number, or the sounding number marked as playback only where
    /// none is written.
    ///
    /// ```
    /// use music21::tempo::MetronomeMark;
    ///
    /// let mut mark = MetronomeMark::new(40.0);
    /// mark.set_text("slow");
    /// assert_eq!(mark.music21_repr(), "<music21.tempo.MetronomeMark slow Quarter=40>");
    /// ```
    pub fn music21_repr(&self) -> String {
        let mut sounding = "";
        let mut number = self.number();
        if number.is_none() && self.number_sounding().is_some() {
            sounding = " (playback only)";
            number = self.number_sounding();
        }
        let number = number.map_or_else(|| "None".to_string(), python_number);
        let referent = self.referent().full_name();
        match self.text() {
            Some(text) => {
                format!("<music21.tempo.MetronomeMark {text} {referent}={number}{sounding}>")
            }
            None => format!("<music21.tempo.MetronomeMark {referent}={number}{sounding}>"),
        }
    }

    /// The tempo word as something a score would carry: music21's
    /// `getTextExpression`. A word only implied from the number is not
    /// answered unless `return_implicit` asks for it.
    pub fn text_expression(&self, return_implicit: bool) -> Option<&str> {
        if self.text_implicit && !return_implicit {
            return None;
        }
        self.text.as_deref()
    }

    /// The note value the number counts.
    pub fn referent(&self) -> &Duration {
        &self.referent
    }

    /// Whether the number was implied from the tempo word.
    pub fn number_implicit(&self) -> bool {
        self.number_implicit
    }

    /// Says so, or unsays it. music21 lets a caller write this: its MIDI
    /// reader copies a mark onto every staff and marks the copies implicit,
    /// which is how the parts after the first hide the number.
    pub fn set_number_implicit(&mut self, implicit: bool) {
        self.number_implicit = implicit;
    }

    /// Whether the tempo word was implied from the number.
    pub fn text_implicit(&self) -> bool {
        self.text_implicit
    }

    /// music21's `numberSounding`: how fast the mark is actually played,
    /// where that is not the number written over the staff.
    ///
    /// A score may say *Allegro* and be played at a hundred and forty-four,
    /// and a MusicXML `<sound tempo=...>` with no metronome mark beside it
    /// is a tempo that sounds and is never written. Nothing here is
    /// answered from it unless it is asked for: [`Self::quarter_bpm`] reads
    /// the written number, and [`Self::sounding_quarter_bpm`] reads this.
    pub fn number_sounding(&self) -> Option<FloatType> {
        self.number_sounding
    }

    /// Sets how fast the mark is played, apart from what it says.
    pub fn set_number_sounding(&mut self, number: Option<FloatType>) {
        self.number_sounding = number;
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

    /// The tempo as quarter notes per minute, whatever the referent.
    pub fn quarter_bpm(&self) -> Option<FloatType> {
        self.number
            .map(|number| convert_tempo_by_referent(number, self.referent.quarter_length(), 1.0))
    }

    /// The same, at the speed the mark is played rather than the one it
    /// says: music21's `getQuarterBPM(useNumberSounding=True)`.
    pub fn sounding_quarter_bpm(&self) -> Option<FloatType> {
        match self.number_sounding {
            Some(number) => Some(convert_tempo_by_referent(
                number,
                self.referent.quarter_length(),
                1.0,
            )),
            None => self.quarter_bpm(),
        }
    }

    /// Seconds each quarter note lasts.
    ///
    /// A mark of nought beats a minute is refused rather than answered with
    /// an infinity, which is what dividing by it gives and what every
    /// arithmetic downstream of it would then carry.
    pub fn seconds_per_quarter(&self) -> Result<FloatType> {
        // music21 reads the speed the mark is played at, its
        // getQuarterBPM() taking useNumberSounding=True by default, so a
        // mark that says no number but carries a sounding one -- what a
        // MusicXML <sound tempo="..."> reads as -- still answers.
        let quarter_bpm = self.sounding_quarter_bpm().ok_or_else(|| {
            Error::Tempo("cannot derive seconds as getQuarterBPM() returns None".to_string())
        })?;
        if quarter_bpm == 0.0 {
            return Err(Error::Tempo(
                "a tempo of no beats a minute lasts no seconds a beat".to_string(),
            ));
        }
        Ok(60.0 / quarter_bpm)
    }

    /// Seconds a span of the given quarter length lasts at this tempo.
    pub fn quarter_length_to_seconds(&self, quarter_length: FloatType) -> Result<FloatType> {
        Ok(self.seconds_per_quarter()? * quarter_length)
    }

    /// Seconds a duration lasts at this tempo.
    pub fn duration_to_seconds(&self, duration: &Duration) -> Result<FloatType> {
        self.quarter_length_to_seconds(duration.quarter_length())
    }

    /// The duration that lasts the given number of seconds at this tempo.
    pub fn seconds_to_duration(&self, seconds: FloatType) -> Result<Duration> {
        if seconds.is_nan() || seconds <= 0.0 {
            return Err(Error::Tempo(
                "seconds must be a number greater than zero".to_string(),
            ));
        }
        Duration::new(seconds / self.seconds_per_quarter()?)
    }
}

/// Which side of a [`MetricModulation`] something is on: the mark in force
/// before it, or the mark after. music21 calls them `'left'` and `'right'`.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ModulationSide {
    /// The mark in force before the modulation: music21's `'left'`.
    Old,
    /// The mark in force after it: music21's `'right'`.
    New,
}

/// A tempo said in words and not in numbers: music21's `TempoText`.
///
/// ```
/// use music21::tempo::TempoText;
///
/// let slow = TempoText::new("slow");
/// assert_eq!(slow.metronome_mark().number(), Some(56.0));
/// assert!(TempoText::new("Largo e piano").is_common_tempo_text());
/// assert!(!TempoText::new("undulating").is_common_tempo_text());
/// ```
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[must_use]
pub struct TempoText {
    text: String,
    #[cfg_attr(feature = "serde", serde(default))]
    placement: Drawn<Option<Placement>>,
}

impl TempoText {
    /// A tempo said as `text`.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            placement: Drawn(None),
        }
    }

    /// Which side of the staff it is written on, where the score says.
    pub fn placement(&self) -> Option<Placement> {
        self.placement.0
    }

    /// Says which side of the staff it is written on.
    pub fn set_placement(&mut self, placement: Option<Placement>) {
        self.placement.0 = placement;
    }

    /// The text as music21's `repr` writes it.
    ///
    /// ```
    /// use music21::tempo::TempoText;
    ///
    /// assert_eq!(TempoText::new("Allegro").music21_repr(), "<music21.tempo.TempoText 'Allegro'>");
    /// ```
    pub fn music21_repr(&self) -> String {
        format!(
            "<music21.tempo.TempoText {}>",
            crate::common::stringtools::python_str_repr(self.text())
        )
    }

    /// The words the tempo is said in.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Says the tempo in other words.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    /// The metronome mark the words imply: music21's `getMetronomeMark`.
    pub fn metronome_mark(&self) -> MetronomeMark {
        MetronomeMark::from_text(self.text.clone())
    }

    /// Whether the words read as a tempo: music21's `isCommonTempoText`,
    /// which looks for one of its tempo words inside them, or them inside
    /// one, ignoring case, spaces and full stops.
    pub fn is_common_tempo_text(&self) -> bool {
        is_common_tempo_text(&self.text)
    }
}

/// Whether `text` reads as a tempo, as [`TempoText::is_common_tempo_text`]
/// asks it.
pub fn is_common_tempo_text(text: &str) -> bool {
    let stripped = |value: &str| {
        value
            .trim()
            .chars()
            .filter(|character| *character != ' ' && *character != '.')
            .collect::<String>()
            .to_lowercase()
    };
    let text = stripped(text);
    DEFAULT_TEMPO_VALUES.iter().any(|(candidate, _)| {
        let candidate = stripped(candidate);
        text.contains(&candidate) || candidate.contains(&text)
    })
}

/// A change of tempo written as an equation between two metronome marks:
/// music21's `MetricModulation`.
///
/// The usual one keeps a number and moves it to another note value --
/// quarter = 60 becoming dotted quarter = 60 -- so the old mark and the new
/// are what the equation is written with. Either side may be given by its
/// note value alone and take its number from the other, and the old side may
/// take it from the mark in force before the modulation, which a score knows
/// and this type is handed ([`MetricModulation::update_from`]).
///
/// ```
/// use music21::{tempo::{MetricModulation, MetronomeMark}, Duration};
///
/// let mut modulation = MetricModulation::new();
/// modulation.set_old_metronome(Some(MetronomeMark::new(60.0)));
/// modulation.set_new_referent(Duration::half());
/// assert_eq!(modulation.number(), Some(60.0));
/// assert_eq!(modulation.new_metronome().unwrap().quarter_bpm(), Some(120.0));
/// ```
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[must_use]
pub struct MetricModulation {
    old: Option<MetronomeMark>,
    new: Option<MetronomeMark>,
    classical_style: bool,
    maintain_beat: bool,
    transition_symbol: String,
    arrow_direction: Option<String>,
    parentheses: bool,
    #[cfg_attr(feature = "serde", serde(default))]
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

    /// Which side of the staff the modulation is written on, where the
    /// score says.
    pub fn placement(&self) -> Option<Placement> {
        self.placement.0
    }

    /// Says which side of the staff the modulation is written on.
    pub fn set_placement(&mut self, placement: Option<Placement>) {
        self.placement.0 = placement;
    }

    /// The mark in force before the modulation, if one is given.
    pub fn old_metronome(&self) -> Option<&MetronomeMark> {
        self.old.as_ref()
    }

    /// The mark in force after it, if one is given.
    pub fn new_metronome(&self) -> Option<&MetronomeMark> {
        self.new.as_ref()
    }

    /// Sets the mark in force before the modulation, or takes it away.
    pub fn set_old_metronome(&mut self, mark: Option<MetronomeMark>) {
        self.old = mark;
    }

    /// Sets the mark in force after the modulation, or takes it away.
    pub fn set_new_metronome(&mut self, mark: Option<MetronomeMark>) {
        self.new = mark;
    }

    /// The note value the old mark counts.
    pub fn old_referent(&self) -> Option<&Duration> {
        self.old.as_ref().map(MetronomeMark::referent)
    }

    /// The note value the new mark counts.
    pub fn new_referent(&self) -> Option<&Duration> {
        self.new.as_ref().map(MetronomeMark::referent)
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

    /// The number of the new mark, which is what the modulation sets.
    pub fn number(&self) -> Option<FloatType> {
        self.new.as_ref().and_then(MetronomeMark::number)
    }

    /// Fills in what the marks leave unsaid from `previous`, the mark in
    /// force before the modulation: music21's `updateByContext`, with the
    /// context search done by whoever knows the score.
    ///
    /// The old side becomes `previous` counted in the old side's note value,
    /// or `previous` itself where there is no old side; and a new side with
    /// a note value takes the old side's number, since the number is what a
    /// modulation keeps.
    pub fn update_from(&mut self, previous: Option<&MetronomeMark>) {
        if let Some(previous) = previous {
            self.old = Some(match &self.old {
                Some(old) => previous.equivalent_by_referent(old.referent().clone()),
                None => previous.maintained_number_with_referent(previous.referent().clone()),
            });
        }
        let number = self.old.as_ref().and_then(MetronomeMark::number);
        if let (Some(new), Some(number)) = (self.new.as_mut(), number) {
            new.set_number(Some(number));
        }
    }

    /// Sets one side to the same tempo as the other counted in `referent`:
    /// music21's `setEqualityByReferent`. With no side named, the side not
    /// yet given is the one set; it is an error when both are given or when
    /// the other side is missing.
    pub fn set_equality_by_referent(
        &mut self,
        side: Option<ModulationSide>,
        referent: Duration,
    ) -> Result<()> {
        self.set_from_other(side, |other| other.equivalent_by_referent(referent))
    }

    /// Sets one side to the other's number counted in `referent`, which is a
    /// different tempo: music21's `setOtherByReferent`. The side is chosen
    /// as [`MetricModulation::set_equality_by_referent`] chooses it.
    pub fn set_other_by_referent(
        &mut self,
        side: Option<ModulationSide>,
        referent: Duration,
    ) -> Result<()> {
        self.set_from_other(side, |other| {
            other.maintained_number_with_referent(referent)
        })
    }

    fn side_to_set(&self, side: Option<ModulationSide>) -> Result<ModulationSide> {
        side.or(match (&self.old, &self.new) {
            (None, _) => Some(ModulationSide::Old),
            (_, None) => Some(ModulationSide::New),
            _ => None,
        })
        .ok_or_else(|| Error::Tempo("cannot set equality for a side of None".to_string()))
    }

    fn no_other_side() -> Error {
        Error::Tempo("there is no mark on the other side to take the tempo from".to_string())
    }

    /// Sets the side `side_to_set` chooses to a mark derived from the other.
    fn set_from_other(
        &mut self,
        side: Option<ModulationSide>,
        derive: impl FnOnce(&MetronomeMark) -> MetronomeMark,
    ) -> Result<()> {
        let (target, other) = match self.side_to_set(side)? {
            ModulationSide::New => (&mut self.new, &self.old),
            ModulationSide::Old => (&mut self.old, &self.new),
        };
        let other = other.as_ref().ok_or_else(Self::no_other_side)?;
        *target = Some(derive(other));
        Ok(())
    }

    /// Whether the first mark written is the new tempo rather than the old,
    /// the reverse of the usual order: music21's `classicalStyle`.
    pub fn classical_style(&self) -> bool {
        self.classical_style
    }

    /// Sets whether the first mark written is the new tempo.
    pub fn set_classical_style(&mut self, classical: bool) {
        self.classical_style = classical;
    }

    /// Whether the beat is kept after the equation, as it is going from 3/4
    /// to 6/8: music21's `maintainBeat`.
    pub fn maintain_beat(&self) -> bool {
        self.maintain_beat
    }

    /// Sets whether the beat is kept after the equation.
    pub fn set_maintain_beat(&mut self, maintain: bool) {
        self.maintain_beat = maintain;
    }

    /// What the equation is written with, `=` unless an edition says
    /// otherwise.
    pub fn transition_symbol(&self) -> &str {
        &self.transition_symbol
    }

    /// Sets what the equation is written with.
    pub fn set_transition_symbol(&mut self, symbol: impl Into<String>) {
        self.transition_symbol = symbol.into();
    }

    /// Which way an arrow drawn for the equation points, where older
    /// editions draw one: `"left"`, `"right"`, or none.
    pub fn arrow_direction(&self) -> Option<&str> {
        self.arrow_direction.as_deref()
    }

    /// Sets which way the arrow points, or takes it away.
    pub fn set_arrow_direction(&mut self, direction: Option<String>) {
        self.arrow_direction = direction;
    }

    /// Whether the equation is written in parentheses.
    pub fn parentheses(&self) -> bool {
        self.parentheses
    }

    /// Sets whether the equation is written in parentheses.
    pub fn set_parentheses(&mut self, parentheses: bool) {
        self.parentheses = parentheses;
    }
}

/// A number as music21 keeps it, a whole one as an integer.
fn python_number(number: FloatType) -> String {
    if number.fract() == 0.0 {
        format!("{}", number as i64)
    } else {
        crate::statistics::python_repr(number)
    }
}
