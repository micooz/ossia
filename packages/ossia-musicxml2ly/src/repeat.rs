//! Words and signs telling a player where to go next: music21's repeat
//! expressions, `Segno`, `Coda`, `Fine`, *Da Capo* and the rest.
//!
//! The barline repeats and the endings are [`crate::bar`]'s; these are the
//! marks written above the staff.

use crate::display::Drawn;
use crate::notation::Placement;

/// Which of music21's repeat expressions a mark is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RepeatExpressionKind {
    /// The place a *to Coda* jumps to: music21's `Coda`.
    Coda,
    /// The sign a *Dal Segno* goes back to: music21's `Segno`.
    Segno,
    /// Where the piece ends after a jump back: music21's `Fine`.
    Fine,
    /// Back to the start: music21's `DaCapo`.
    DaCapo,
    /// Back to the start and on to *Fine*: music21's `DaCapoAlFine`.
    DaCapoAlFine,
    /// Back to the start and on to the coda: music21's `DaCapoAlCoda`.
    DaCapoAlCoda,
    /// On to the sign: music21's `AlSegno`.
    AlSegno,
    /// Back to the sign: music21's `DalSegno`.
    DalSegno,
    /// Back to the sign and on to *Fine*: music21's `DalSegnoAlFine`.
    DalSegnoAlFine,
    /// Back to the sign and on to the coda: music21's `DalSegnoAlCoda`.
    DalSegnoAlCoda,
}

impl RepeatExpressionKind {
    /// Every kind, in the order music21's module defines them.
    pub const ALL: [Self; 10] = [
        Self::Coda,
        Self::Segno,
        Self::Fine,
        Self::DaCapo,
        Self::DaCapoAlFine,
        Self::DaCapoAlCoda,
        Self::AlSegno,
        Self::DalSegno,
        Self::DalSegnoAlFine,
        Self::DalSegnoAlCoda,
    ];

    /// The ways the mark may be written, the first being how it is written
    /// when nothing says otherwise: music21's `_textAlternatives`.
    pub fn text_alternatives(self) -> &'static [&'static str] {
        match self {
            Self::Coda => &["Coda", "to Coda", "al Coda"],
            Self::Segno => &["Segno"],
            Self::Fine => &["fine"],
            Self::DaCapo => &["Da Capo", "D.C."],
            Self::DaCapoAlFine => &["Da Capo al fine", "D.C. al fine"],
            Self::DaCapoAlCoda => &["Da Capo al Coda", "D.C. al Coda"],
            Self::AlSegno => &["al Segno"],
            Self::DalSegno => &["Dal Segno", "D.S."],
            Self::DalSegnoAlFine => &["Dal Segno al fine", "D.S. al fine"],
            Self::DalSegnoAlCoda => &["Dal Segno al Coda", "D.S. al Coda"],
        }
    }

    /// Whether the mark has a sign of its own: only the coda and the segno
    /// do.
    pub fn has_symbol(self) -> bool {
        matches!(self, Self::Coda | Self::Segno)
    }
}

/// A word or sign telling a player where to go next: music21's
/// `RepeatExpression`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[must_use]
pub struct RepeatExpression {
    kind: RepeatExpressionKind,
    text: String,
    use_symbol: bool,
    placement: Drawn<Option<Placement>>,
}

impl RepeatExpression {
    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    pub(crate) fn kind(&self) -> RepeatExpressionKind {
        self.kind
    }

    /// A mark of a kind, written as music21 writes it when nothing says
    /// otherwise: a coda and a segno as their signs, everything else in
    /// words.
    pub fn new(kind: RepeatExpressionKind) -> Self {
        Self {
            kind,
            text: kind.text_alternatives()[0].to_string(),
            use_symbol: kind.has_symbol(),
            placement: Drawn(None),
        }
    }

    /// Writes the mark in other words, whatever they are: music21's
    /// `setText`.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    /// Whether these words are one of the ways this kind of mark is
    /// written, ignoring case, spaces and full stops: music21's
    /// `isValidText`.
    pub fn is_valid_text(&self, text: &str) -> bool {
        let strip = |text: &str| -> String {
            text.trim()
                .chars()
                .filter(|character| *character != ' ' && *character != '.')
                .flat_map(char::to_lowercase)
                .collect()
        };
        let text = strip(text);
        self.kind
            .text_alternatives()
            .iter()
            .any(|candidate| strip(candidate) == text)
    }

    /// Whether the mark is drawn as its sign rather than in words.
    pub fn use_symbol(&self) -> bool {
        self.use_symbol
    }

    /// Says which side of the staff the words are written on.
    pub fn set_placement(&mut self, placement: Option<Placement>) {
        self.placement.0 = placement;
    }
}

#[cfg(test)]
#[path = "../tests/repeat.rs"]
mod tests;
