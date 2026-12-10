//! Metadata with what was found in the score it heads: music21's
//! `RichMetadata`, which its corpus cache keeps for every work.
//!
//! Beside a score's own metadata it holds thirteen values read off the
//! score itself -- the meters, keys and tempos in it, how many notes and
//! parts, its range, how long it is and where it lives in the corpus -- so
//! the corpus can be searched by them without reading any score.

use std::borrow::Cow;

use super::{
    Metadata, contributor_answers_to, is_contributor_unique_name, namespace_name, old_work_id,
    unique_name_of_field,
};
use crate::common::numbertools::OffsetQL;
use crate::defaults::IntegerType;

/// The names of the values read off the score: music21's
/// `additionalRichMetadataAttributes`, sorted.
pub const RICH_ATTRIBUTES: [&str; 13] = [
    "ambitus",
    "keySignatureFirst",
    "keySignatures",
    "noteCount",
    "numberOfParts",
    "pitchHighest",
    "pitchLowest",
    "scoreQuarterLength",
    "sourcePath",
    "tempoFirst",
    "tempos",
    "timeSignatureFirst",
    "timeSignatures",
];

/// A score's range as a few plain values: music21's `AmbitusShort`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct AmbitusShort {
    /// The span in semitones.
    pub semitones: IntegerType,
    /// The span's simple diatonic name, `P5`.
    pub diatonic: String,
    /// The lowest pitch, by name with octave.
    pub pitch_lowest: Option<String>,
    /// The highest pitch, by name with octave.
    pub pitch_highest: Option<String>,
}

/// One of the values read off a score, as a search compares it.
#[derive(Clone, Debug, PartialEq)]
pub enum RichValue<'a> {
    /// Nothing was found.
    None,
    /// A text: a meter, a tempo, a pitch, a path.
    Text(Cow<'a, str>),
    /// A count, or a key signature's sharps.
    Integer(IntegerType),
    /// A length in quarter notes.
    Length(OffsetQL),
    /// Every meter or tempo, in order.
    Texts(&'a [String]),
    /// Every key signature, as sharps, in order.
    Integers(&'a [IntegerType]),
    /// The range.
    Ambitus(&'a AmbitusShort),
}

/// What a [`RichMetadata::search`] asks of a value: music21's query, which
/// may be a string, a pattern, a function or a number.
pub enum RichQuery<'a> {
    /// Text held in a value's text, either case ignored.
    Text(&'a str),
    /// A pattern, answered for a value's text: music21's regular
    /// expression, which never matches what is not text.
    Pattern(&'a dyn Fn(&str) -> bool),
    /// A function of any value: music21's callable query.
    Function(&'a dyn Fn(&RichValue<'_>) -> bool),
    /// A number: held in a text as written, or equal to a count.
    Integer(IntegerType),
    /// A key signature: equal to a count of sharps.
    Sharps(IntegerType),
}

impl std::fmt::Debug for RichQuery<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Text(query) => formatter.debug_tuple("Text").field(query).finish(),
            Self::Pattern(_) => formatter.write_str("Pattern(..)"),
            Self::Function(_) => formatter.write_str("Function(..)"),
            Self::Integer(query) => formatter.debug_tuple("Integer").field(query).finish(),
            Self::Sharps(query) => formatter.debug_tuple("Sharps").field(query).finish(),
        }
    }
}

impl RichQuery<'_> {}

/// A score's metadata and what was read off the score: music21's
/// `RichMetadata`.
///
/// ```
/// use music21::metadata::rich::{RichMetadata, RichQuery};
/// use music21::tinynotation::from_tiny_notation;
///
/// let line = from_tiny_notation("3/4 c4 d e g a b")?;
/// let mut rich = RichMetadata::default();
/// rich.update(&line, None)?;
/// assert_eq!(rich.time_signatures, ["3/4"]);
/// assert_eq!(rich.note_count, Some(6));
/// assert_eq!(rich.search(&RichQuery::Text("3/4"), None), Some(Some("timeSignatureFirst")));
/// # Ok::<(), music21::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct RichMetadata {
    /// The score's own metadata.
    pub metadata: Metadata,
    /// The range of its pitches.
    pub ambitus: Option<AmbitusShort>,
    /// The sharps of its first key signature.
    pub key_signature_first: Option<IntegerType>,
    /// The sharps of every key signature, each once, in order.
    pub key_signatures: Vec<IntegerType>,
    /// How many notes, chords and rests it has.
    pub note_count: Option<IntegerType>,
    /// How many parts it has.
    pub number_of_parts: Option<IntegerType>,
    /// Its highest pitch, by name with octave.
    pub pitch_highest: Option<String>,
    /// Its lowest pitch, by name with octave.
    pub pitch_lowest: Option<String>,
    /// How long it is, in quarter notes.
    pub score_quarter_length: OffsetQL,
    /// Where it lives in the corpus, a POSIX path.
    pub source_path: String,
    /// Its first tempo, as music21 writes it.
    pub tempo_first: Option<String>,
    /// Every tempo, each once, in order.
    pub tempos: Vec<String>,
    /// Its first meter, `3/4`.
    pub time_signature_first: Option<String>,
    /// Every meter, each once, in order.
    pub time_signatures: Vec<String>,
}

impl Default for RichMetadata {
    fn default() -> Self {
        Self {
            metadata: Metadata::new(),
            ambitus: None,
            key_signature_first: None,
            key_signatures: Vec::new(),
            note_count: None,
            number_of_parts: None,
            pitch_highest: None,
            pitch_lowest: None,
            score_quarter_length: OffsetQL::Float(0.0),
            source_path: String::new(),
            tempo_first: None,
            tempos: Vec::new(),
            time_signature_first: None,
            time_signatures: Vec::new(),
        }
    }
}

impl RichMetadata {}
