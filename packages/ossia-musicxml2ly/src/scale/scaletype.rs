//! The named scales music21 exposes as `ConcreteScale` subclasses.
//!
//! Each scale is a sequence of step intervals walked from the tonic (upward,
//! except for the one descending step Rag Marwa's network contains),
//! matching the edges of music21's `IntervalNetwork`, plus the pitch
//! simplification that network applies. Both together are needed: the steps
//! alone give the right pitch classes but the wrong spelling for scales that
//! run out of reasonable accidentals, which is why a C whole-tone scale ends
//! `A#` rather than `B-` but a B whole-tone scale does not end `A##`.

use crate::error::Result;
use crate::interval::Interval;
use crate::pitch::Pitch;

use std::collections::HashMap;
use std::sync::LazyLock;

pub(crate) use super::realized::Scale;

/// How a scale respells pitches that would otherwise pile up accidentals:
/// music21's `IntervalNetwork.pitchSimplification`.
///
/// Every named scale says which it uses. A scale given by its steps spells
/// with at most one accidental unless it is told otherwise, which is what
/// music21's interval network does; a Scala scale is told to take the most
/// common spelling of each note.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum Simplification {
    /// Spell literally, however many accidentals that takes.
    Exact,
    /// Cap at one accidental, respelling anything beyond it.
    MaxAccidental,
    /// Respell to the most common spelling of the pitch class.
    MostCommon,
    /// Respell any double accidental, and `E#`, `B#`, `C-` and `F-`, to a
    /// simpler name for the same note.
    SimplifyEnharmonic,
}

impl Simplification {
    /// The name music21 gives this rule on a network, or `None` for spelling
    /// exactly, which music21 writes as `None`.
    #[must_use]
    pub fn music21_name(self) -> Option<&'static str> {
        match self {
            Self::Exact => None,
            Self::MaxAccidental => Some("maxAccidental"),
            Self::MostCommon => Some("mostCommon"),
            Self::SimplifyEnharmonic => Some("simplifyEnharmonic"),
        }
    }

    /// The rule music21 names, `None` and `"none"` being [`Self::Exact`].
    #[must_use]
    pub fn from_music21_name(name: Option<&str>) -> Option<Self> {
        match name {
            None | Some("none") => Some(Self::Exact),
            Some("maxAccidental") => Some(Self::MaxAccidental),
            Some("mostCommon") => Some(Self::MostCommon),
            Some("simplifyEnharmonic") => Some(Self::SimplifyEnharmonic),
            Some(_) => None,
        }
    }
}

/// The step intervals the scale tables use, parsed once.
///
/// A scale given by its notes rather than by a name can step by anything, so
/// this is a fast path and not the whole world: a step it does not hold is
/// parsed on the spot.
static STEP_INTERVALS: LazyLock<HashMap<&'static str, Interval>> = LazyLock::new(|| {
    ["m2", "M2", "a2", "m3", "M3", "-M2"]
        .into_iter()
        .map(|name| {
            let interval =
                Interval::from_name(name).expect("scale step intervals are valid interval names");
            (name, interval)
        })
        .collect()
});

pub(super) fn step_interval(name: &str) -> Result<Interval> {
    match STEP_INTERVALS.get(name) {
        Some(interval) => Ok(interval.clone()),
        None => Interval::from_name(name),
    }
}

/// Steps spanning twelve semitones with the last one spelled so that they
/// add up to a perfect octave: music21's `_closeOnTonic`.
///
/// The steps before the last are walked from C4 spelling with at most one
/// accidental, and the last step is the interval from there to C5. Steps
/// that already land on C5 are returned unchanged.
pub(super) fn close_on_tonic(steps: &[Interval]) -> Result<Vec<Interval>> {
    let Some((last, leading)) = steps.split_last() else {
        return Ok(Vec::new());
    };
    let octave = Pitch::from_name("C5")?;
    let mut before_last = Pitch::from_name("C4")?;
    for step in leading {
        before_last = step.transpose_pitch_with_options(&before_last, false, Some(1))?;
    }
    let landed = last.transpose_pitch_with_options(&before_last, false, Some(4))?;
    if landed.name_with_octave() == octave.name_with_octave() {
        return Ok(steps.to_vec());
    }
    let mut closed = leading.to_vec();
    closed.push(Interval::between_pitches(&before_last, &octave)?);
    Ok(closed)
}

/// The steps of a cycle that comes back to its tonic within an octave,
/// repeated to fill the octave and closed on the tonic, or `None` for a
/// cycle that does not: music21's `AbstractCyclicalScale`, which makes such
/// a cycle octave-duplicating.
///
/// A cycle comes back within an octave when every step is a whole number of
/// semitones and together they come to 1, 2, 3, 4, 6 or 12.
pub(super) fn cycle_within_octave(steps: &[Interval]) -> Result<Option<Vec<Interval>>> {
    if steps.is_empty() || steps.iter().any(|step| step.semitones().fract() != 0.0) {
        return Ok(None);
    }
    let span: crate::defaults::FloatType = steps.iter().map(Interval::semitones).sum();
    if ![1.0, 2.0, 3.0, 4.0, 6.0, 12.0].contains(&span) {
        return Ok(None);
    }
    let repeats = (12.0 / span) as usize;
    let filled: Vec<Interval> = steps
        .iter()
        .cycle()
        .take(steps.len() * repeats)
        .cloned()
        .collect();
    close_on_tonic(&filled).map(Some)
}

/// Which set of solfège syllables [`Scale::solfeg`] uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum SolfegVariant {
    /// music21's own table.
    Music21,
    /// The Humdrum spellings, which differ in `my`, `so` and `ty`.
    Humdrum,
}

/// music21's `_solfegSyllables`: for each of the seven degrees, the syllable
/// at alterations of -2, -1, 0, +1 and +2.
pub const SOLFEG_SYLLABLES: [[&str; 5]; 7] = [
    ["def", "de", "do", "di", "dis"],
    ["raf", "ra", "re", "ri", "ris"],
    ["mef", "me", "mi", "mis", "mish"],
    ["fef", "fe", "fa", "fi", "fis"],
    ["sef", "se", "sol", "si", "sis"],
    ["lef", "le", "la", "li", "lis"],
    ["tef", "te", "ti", "tis", "tish"],
];

/// music21's `_humdrumSolfegSyllables`, laid out like [`SOLFEG_SYLLABLES`].
pub const HUMDRUM_SOLFEG_SYLLABLES: [[&str; 5]; 7] = [
    ["def", "de", "do", "di", "dis"],
    ["raf", "ra", "re", "ri", "ris"],
    ["mef", "me", "mi", "my", "mish"],
    ["fef", "fe", "fa", "fi", "fis"],
    ["sef", "se", "so", "si", "sis"],
    ["lef", "le", "la", "li", "lis"],
    ["tef", "te", "ti", "ty", "tish"],
];

/// A named scale from music21's scale module.
///
/// Ordered as music21 defines them: the seven church modes, their plagal
/// counterparts, the altered minors, then the symmetrical and non-Western
/// scales.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[must_use]
#[non_exhaustive]
pub enum ScaleType {
    /// Major (Ionian).
    Major,
    /// Natural minor (Aeolian).
    Minor,
    /// Dorian mode.
    Dorian,
    /// Phrygian mode.
    Phrygian,
    /// Lydian mode.
    Lydian,
    /// Mixolydian mode.
    Mixolydian,
    /// Locrian mode.
    Locrian,
    /// Hypodorian mode. Shares Dorian's pitches; the ambitus differs.
    Hypodorian,
    /// Hypophrygian mode. Shares Phrygian's pitches.
    Hypophrygian,
    /// Hypolydian mode. Shares Lydian's pitches.
    Hypolydian,
    /// Hypomixolydian mode. Shares Mixolydian's pitches.
    Hypomixolydian,
    /// Hypolocrian mode. Shares Locrian's pitches.
    Hypolocrian,
    /// Hypoaeolian mode. Shares natural minor's pitches.
    Hypoaeolian,
    /// Harmonic minor, with a raised seventh.
    HarmonicMinor,
    /// Ascending melodic minor.
    MelodicMinor,
    /// Twelve-tone chromatic scale.
    Chromatic,
    /// Six-tone whole-tone scale.
    WholeTone,
    /// Eight-tone octatonic scale, alternating tone and semitone.
    Octatonic,
    /// Rag Asawari, as a five-tone ascending scale.
    RagAsawari,
    /// Rag Marwa, as a seven-step ascending scale.
    ///
    /// Not monotonic: music21's ascending network dips back down a major
    /// second from the sixth degree before rising a minor third to the octave,
    /// so the realized pitches repeat a note and briefly descend.
    RagMarwa,
}

impl ScaleType {
    /// Every scale type, in declaration order.
    pub const ALL: [ScaleType; 20] = [
        Self::Major,
        Self::Minor,
        Self::Dorian,
        Self::Phrygian,
        Self::Lydian,
        Self::Mixolydian,
        Self::Locrian,
        Self::Hypodorian,
        Self::Hypophrygian,
        Self::Hypolydian,
        Self::Hypomixolydian,
        Self::Hypolocrian,
        Self::Hypoaeolian,
        Self::HarmonicMinor,
        Self::MelodicMinor,
        Self::Chromatic,
        Self::WholeTone,
        Self::Octatonic,
        Self::RagAsawari,
        Self::RagMarwa,
    ];

    /// Returns the music21 class name for this scale.
    pub fn music21_name(self) -> &'static str {
        match self {
            Self::Major => "MajorScale",
            Self::Minor => "MinorScale",
            Self::Dorian => "DorianScale",
            Self::Phrygian => "PhrygianScale",
            Self::Lydian => "LydianScale",
            Self::Mixolydian => "MixolydianScale",
            Self::Locrian => "LocrianScale",
            Self::Hypodorian => "HypodorianScale",
            Self::Hypophrygian => "HypophrygianScale",
            Self::Hypolydian => "HypolydianScale",
            Self::Hypomixolydian => "HypomixolydianScale",
            Self::Hypolocrian => "HypolocrianScale",
            Self::Hypoaeolian => "HypoaeolianScale",
            Self::HarmonicMinor => "HarmonicMinorScale",
            Self::MelodicMinor => "MelodicMinorScale",
            Self::Chromatic => "ChromaticScale",
            Self::WholeTone => "WholeToneScale",
            Self::Octatonic => "OctatonicScale",
            Self::RagAsawari => "RagAsawari",
            Self::RagMarwa => "RagMarwa",
        }
    }

    /// The words music21 puts after the tonic when it names a scale:
    /// `"C major"`, `"C harmonic minor"`, `"C Rag Asawari"`.
    ///
    /// The capitalisation is upstream's and is not consistent — the modes are
    /// lower case, the others are not — which is why this is a table rather
    /// than something derived from the class name.
    pub fn music21_descriptive_name(self) -> &'static str {
        match self {
            Self::Major => "major",
            Self::Minor => "minor",
            Self::Dorian => "dorian",
            Self::Phrygian => "phrygian",
            Self::Lydian => "lydian",
            Self::Mixolydian => "mixolydian",
            Self::Locrian => "locrian",
            Self::Hypodorian => "hypodorian",
            Self::Hypophrygian => "hypophrygian",
            Self::Hypolydian => "hypolydian",
            Self::Hypomixolydian => "hypomixolydian",
            Self::Hypolocrian => "hypolocrian",
            Self::Hypoaeolian => "hypoaeolian",
            Self::HarmonicMinor => "harmonic minor",
            Self::MelodicMinor => "melodic minor",
            Self::Chromatic => "Chromatic",
            Self::WholeTone => "Whole tone",
            Self::Octatonic => "Octatonic",
            Self::RagAsawari => "Rag Asawari",
            Self::RagMarwa => "Rag Marwa",
        }
    }

    /// The scale type music21 calls by this class name, such as
    /// `"MajorScale"`.
    pub fn from_music21_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|scale_type| scale_type.music21_name() == name)
    }

    /// Which degree of the realized scale is its final: music21's
    /// `tonicDegree`.
    ///
    /// A plagal mode — the six that music21 prefixes `Hypo` — runs from a
    /// fourth below its final to a fifth above it, so the note the music
    /// comes to rest on is its fourth degree and not its first. Every other
    /// scale here starts on its own tonic.
    pub fn tonic_degree(self) -> usize {
        if self.is_plagal() { 4 } else { 1 }
    }

    /// Which degree is the reciting tone: music21's `dominantDegree`.
    ///
    /// A fifth above the final in the authentic modes. The plagal ones took
    /// theirs a third above the authentic dominant and then moved it off any
    /// B, which is why hypophrygian and hypomixolydian differ from the rest.
    pub fn dominant_degree(self) -> usize {
        match self {
            Self::Hypophrygian | Self::Hypomixolydian => 7,
            _ if self.is_plagal() => 6,
            _ => 5,
        }
    }

    /// The steps walked from the pitch the scale is *realized* from, which
    /// for a plagal mode is not its final.
    ///
    /// `steps` is the collection written from the final, which is
    /// how every one of these scales is named. A plagal mode is realized
    /// from a fourth below that, so its walk starts three steps earlier in
    /// the same cycle — the rotation that puts the final at the degree
    /// [`Self::tonic_degree`] names.
    pub fn realization_steps(self) -> Vec<&'static str> {
        let steps = self.steps();
        let count = steps.len();
        let start = (count + 1 - self.tonic_degree()) % count;
        steps[start..]
            .iter()
            .chain(&steps[..start])
            .copied()
            .collect()
    }

    /// The step a scale carries on past its own octave, where it has one.
    ///
    /// Rag Marwa is the only one here: its network keeps going a semitone
    /// above the terminus, so the collection realized from `C` closes on the
    /// octave and then sounds the `D-` above it. music21 calls it "a pitch
    /// beyond the terminus" and gives it whenever the realization is not
    /// bounded by a range.
    pub fn beyond_terminus(self) -> Option<&'static str> {
        match self {
            Self::RagMarwa => Some("m2"),
            _ => None,
        }
    }

    /// The collection this scale uses coming down, where that is not the
    /// one it uses going up.
    ///
    /// The melodic minor is the familiar case — it raises its sixth and
    /// seventh degrees ascending and lets them fall descending, which is the
    /// natural minor — and Rag Asawari's avaroha is that same collection.
    /// Every other scale here descends through the notes it ascends
    /// through, and answers `None`.
    pub fn descending_form(self) -> Option<Self> {
        match self {
            Self::MelodicMinor | Self::RagAsawari => Some(Self::Minor),
            _ => None,
        }
    }

    /// The degrees the notes of this scale's ascent stand on, where they are
    /// not simply counted off one to a note.
    ///
    /// Rag Asawari's aroha leaves out the third and the seventh, so its five
    /// notes stand on the first, second, fourth, fifth and sixth degrees. It
    /// has no third going up at all — which is what music21 answers when
    /// asked for one — and its fourth degree is its third note.
    pub fn ascending_degrees(self) -> Option<&'static [u8]> {
        match self {
            Self::RagAsawari => Some(&[1, 2, 4, 5, 6]),
            _ => None,
        }
    }

    /// The steps this scale is walked by coming down, where coming down is
    /// not simply the ascending pattern read backwards and no other named
    /// scale is that pattern.
    ///
    /// Rag Marwa's avarohana is the one: from its tonic it rises a semitone
    /// to the flat second *above* the octave and falls from there, which is
    /// music21's network edge from the high terminus upward before anything
    /// descends. Written as a rising list from the tonic it closes by falling
    /// back onto it, so the flat second is both the second degree and the
    /// seventh — which is what music21 answers when asked which degree a
    /// `D-` is coming down.
    pub fn descending_steps(self) -> Option<&'static [&'static str]> {
        match self {
            Self::RagMarwa => Some(&["m2", "A2", "M2", "m3", "M2", "d3", "-m2"]),
            _ => None,
        }
    }

    /// Whether this is a plagal mode, whose range sits below its final.
    pub fn is_plagal(self) -> bool {
        matches!(
            self,
            Self::Hypodorian
                | Self::Hypophrygian
                | Self::Hypolydian
                | Self::Hypomixolydian
                | Self::Hypolocrian
                | Self::Hypoaeolian
        )
    }

    /// Returns the step intervals walked from the tonic.
    ///
    /// Almost every scale ascends throughout; Rag Marwa is the exception, and
    /// carries one descending step (`-M2`), matching its network edge.
    ///
    /// These are music21's `IntervalNetwork` edges, not the intervals between
    /// the pitches it finally reports — the two differ wherever simplification
    /// respells a degree.
    pub(super) fn steps(self) -> &'static [&'static str] {
        match self {
            Self::Major => &["M2", "M2", "m2", "M2", "M2", "M2", "m2"],
            Self::Minor | Self::Hypoaeolian => &["M2", "m2", "M2", "M2", "m2", "M2", "M2"],
            Self::Dorian => &["M2", "m2", "M2", "M2", "M2", "m2", "M2"],
            Self::Phrygian => &["m2", "M2", "M2", "M2", "m2", "M2", "M2"],
            Self::Lydian => &["M2", "M2", "M2", "m2", "M2", "M2", "m2"],
            Self::Mixolydian => &["M2", "M2", "m2", "M2", "M2", "m2", "M2"],
            Self::Locrian => &["m2", "M2", "M2", "m2", "M2", "M2", "M2"],
            Self::Hypodorian => &["M2", "m2", "M2", "M2", "M2", "m2", "M2"],
            Self::Hypophrygian => &["m2", "M2", "M2", "M2", "m2", "M2", "M2"],
            Self::Hypolydian => &["M2", "M2", "M2", "m2", "M2", "M2", "m2"],
            Self::Hypomixolydian => &["M2", "M2", "m2", "M2", "M2", "m2", "M2"],
            Self::Hypolocrian => &["m2", "M2", "M2", "m2", "M2", "M2", "M2"],
            Self::HarmonicMinor => &["M2", "m2", "M2", "M2", "m2", "a2", "m2"],
            Self::MelodicMinor => &["M2", "m2", "M2", "M2", "M2", "M2", "m2"],
            // The last step lands on the tonic's octave by name, as music21's
            // `_closeOnTonic` spells it: eleven minor seconds spelled with one
            // accidental reach C- from C, and C- to C is an augmented unison.
            Self::Chromatic => &[
                "m2", "m2", "m2", "m2", "m2", "m2", "m2", "m2", "m2", "m2", "m2", "a1",
            ],
            Self::WholeTone => &["M2", "M2", "M2", "M2", "M2", "d3"],
            Self::Octatonic => &["M2", "m2", "M2", "m2", "M2", "m2", "M2", "m2"],
            Self::RagAsawari => &["M2", "m3", "M2", "m2", "M3"],
            // The sixth step is music21's `M-2` edge: a descending major
            // second inside an otherwise ascending network.
            Self::RagMarwa => &["m2", "a2", "M2", "m3", "M2", "-M2", "m3"],
        }
    }

    /// Returns how this scale respells pitches, matching music21's network.
    pub(super) fn simplification(self) -> Simplification {
        match self {
            Self::WholeTone | Self::Octatonic | Self::RagMarwa => Simplification::MaxAccidental,
            Self::Chromatic | Self::RagAsawari => Simplification::MostCommon,
            _ => Simplification::Exact,
        }
    }

    /// Returns the number of distinct degrees in one octave.
    pub fn degree_count(self) -> usize {
        self.steps().len()
    }
}

/// The tonics music21's `IntervalNetwork.find` tries, in its order. Ties in
/// the ranking fall back to this order reversed.
pub(super) const SCALE_STARTS: [&str; 15] = [
    "C", "C#", "Db", "D", "D#", "Eb", "E", "F", "F#", "G", "G#", "A", "Bb", "B", "Cb",
];

impl ScaleType {
    /// Ranks every candidate tonic by how many of `pitches` fall in this
    /// scale type built on it, best first, as music21's `deriveRanked` does.
    /// Pitches are compared by pitch class and duplicates count separately.
    ///
    /// Each candidate is realized between the lowest and the highest of
    /// `pitches`, so what is compared is the scale where the pitches are: a
    /// scale that comes down differently from how it goes up, or changes from
    /// one octave to the next, is compared as it stands there.
    pub fn derive_ranked(
        self,
        pitches: &[Pitch],
        limit: Option<usize>,
    ) -> Result<Vec<(usize, Scale)>> {
        self.derive_ranked_by(pitches, limit, DegreeComparison::PitchClass)
    }

    /// The same, saying how a pitch is matched against a scale degree.
    ///
    /// By pitch class an `E#` is in C major, since the scale has an `F`; by
    /// name it is not. music21 offers both, and its `deriveRanked` defaults
    /// to the first.
    pub fn derive_ranked_by(
        self,
        pitches: &[Pitch],
        limit: Option<usize>,
        comparison: DegreeComparison,
    ) -> Result<Vec<(usize, Scale)>> {
        rank_on_every_start(pitches, limit, comparison, |tonic| Scale::new(self, tonic))
    }

    /// Returns this scale type on the tonic that fits `pitches` best.
    pub fn derive(self, pitches: &[Pitch]) -> Result<Scale> {
        self.derive_ranked(pitches, Some(1))?
            .pop()
            .map(|(_, scale)| scale)
            .ok_or_else(|| crate::error::Error::Scale("no candidate tonics".to_string()))
    }

    /// Returns every tonic on which this scale type contains all of `pitches`,
    /// best-ranked first.
    pub fn derive_all(self, pitches: &[Pitch]) -> Result<Vec<Scale>> {
        Ok(self
            .derive_ranked(pitches, None)?
            .into_iter()
            .filter(|(matched, _)| *matched == pitches.len())
            .map(|(_, scale)| scale)
            .collect())
    }
}

/// `place` put on every tonic `SCALE_STARTS` names, each counted by how many
/// of `pitches` it holds between their lowest and highest, best first:
/// music21's `deriveRanked`, ties going to the higher tonic.
pub(super) fn rank_on_every_start(
    pitches: &[Pitch],
    limit: Option<usize>,
    comparison: DegreeComparison,
    place: impl Fn(Pitch) -> Scale,
) -> Result<Vec<(usize, Scale)>> {
    let targets = pitches
        .iter()
        .map(|pitch| comparison.key(pitch))
        .collect::<Vec<_>>();
    let Some((lowest, highest)) = target_range(pitches) else {
        return Ok(Vec::new());
    };
    let mut ranked = Vec::with_capacity(SCALE_STARTS.len());
    for start in SCALE_STARTS {
        let scale = place(Pitch::from_name(start)?);
        let degrees = scale
            .pitches_between(lowest, highest)?
            .iter()
            .map(|pitch| comparison.key(pitch))
            .collect::<Vec<_>>();
        let matched = targets
            .iter()
            .filter(|target| degrees.contains(target))
            .count();
        ranked.push((matched, scale));
    }
    ranked.sort_by(|left, right| {
        left.0
            .cmp(&right.0)
            .then_with(|| left.1.tonic().ps().total_cmp(&right.1.tonic().ps()))
    });
    ranked.reverse();
    if let Some(limit) = limit {
        ranked.truncate(limit);
    }
    Ok(ranked)
}

/// The lowest and the highest of some pitches, which is the range music21's
/// `filterPitchList` realizes a candidate scale over; `None` for no pitches.
pub(super) fn target_range(pitches: &[Pitch]) -> Option<(&Pitch, &Pitch)> {
    let lowest = pitches.iter().min_by(|a, b| a.ps().total_cmp(&b.ps()))?;
    let highest = pitches.iter().max_by(|a, b| a.ps().total_cmp(&b.ps()))?;
    Some((lowest, highest))
}

/// How many octaves of a scale [`Scale::pitches_between`] will walk, which
/// is the whole of music21's pitch space and then some.
pub(super) const MAX_RANGE_OCTAVES: usize = 12;

/// How a pitch is matched against a scale degree: music21's
/// `comparisonAttribute`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum DegreeComparison {
    /// By sounding note, so `E#` matches the `F` of C major.
    PitchClass,
    /// By written note, so it does not.
    Name,
    /// By letter alone, so an `E-` matches the `E` of C major.
    Step,
    /// By sounding pitch, octave included: music21's `ps`.
    Ps,
    /// By written note and octave.
    NameWithOctave,
}

impl DegreeComparison {
    /// What two pitches have to share to count as the same degree.
    #[must_use]
    pub fn key(self, pitch: &Pitch) -> String {
        match self {
            Self::PitchClass => pitch.pitch_class().number().to_string(),
            Self::Name => pitch.name(),
            Self::Step => pitch.name().chars().take(1).collect(),
            Self::Ps => pitch.ps().to_string(),
            Self::NameWithOctave => pitch.name_with_octave(),
        }
    }

    /// The comparison music21 names by attribute, such as `"pitchClass"`.
    #[must_use]
    pub fn from_music21_name(name: &str) -> Option<Self> {
        match name {
            "pitchClass" => Some(Self::PitchClass),
            "name" => Some(Self::Name),
            "step" => Some(Self::Step),
            "ps" => Some(Self::Ps),
            "nameWithOctave" => Some(Self::NameWithOctave),
            _ => None,
        }
    }
}

/// Transposes one scale step, applying the scale's simplification.
pub(super) fn advance(
    pitch: &Pitch,
    interval: &Interval,
    simplification: Simplification,
) -> Result<Pitch> {
    match simplification {
        Simplification::MaxAccidental => {
            interval.transpose_pitch_with_options(pitch, false, Some(1))
        }
        // music21 transposes with its default cap of four accidentals when it
        // is not told to spell with one, and respells past that.
        Simplification::Exact => interval.transpose_pitch_with_options(pitch, false, Some(4)),
        Simplification::MostCommon | Simplification::SimplifyEnharmonic => {
            let mut transposed = interval.transpose_pitch_with_options(pitch, false, Some(4))?;
            if transposed.accidental().alter() != 0.0 {
                let most_common = simplification == Simplification::MostCommon;
                transposed.simplify_enharmonic_in_place(most_common)?;
            }
            Ok(transposed)
        }
    }
}
