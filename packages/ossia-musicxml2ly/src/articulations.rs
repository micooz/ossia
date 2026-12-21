//! Articulations and technical marks attached to MusicXML notes.

use crate::defaults::{FloatType, IntegerType};
use crate::interval::ChromaticInterval;

/// The finger a fingering names: a number, or the letter a guitarist's right
/// hand is written with (`p`, `i`, `m`, `a`) or anything else a score writes.
/// music21 keeps whichever the score gave, as a number where it reads as one.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Finger {
    /// A finger by number.
    Number(IntegerType),
    /// A finger written some other way.
    Written(String),
}

impl Finger {
    /// A finger as a score writes it: a number where the text reads as one,
    /// as music21's MusicXML reader has it.
    pub fn from_written(text: &str) -> Self {
        text.trim()
            .parse()
            .map_or_else(|_| Self::Written(text.to_string()), Self::Number)
    }
}

/// Articulations and technical indications recognized by the importer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArticulationKind {
    Accent,
    StrongAccent,
    Staccato,
    Staccatissimo,
    Spiccato,
    Tenuto,
    DetachedLegato,
    Scoop,
    Plop,
    Doit,
    Falloff,
    BreathMark,
    Caesura,
    Stress,
    Unstress,
    Articulation,
    UpBow,
    DownBow,
    StringHarmonic,
    OpenString,
    StringThumbPosition,
    Fingering,
    FrettedPluck,
    DoubleTongue,
    TripleTongue,
    Stopped,
    SnapPizzicato,
    StringIndication,
    FretBend,
    FretTap,
    FretIndication,
    OrganHeel,
    OrganToe,
    HarpFingerNails,
    HandbellIndication,
    TechnicalIndication,
    Pizzicato,
}

impl ArticulationKind {
    /// A chord can carry a separate fingering or fret technique on each pitch.
    pub fn per_pitch(self) -> bool {
        matches!(
            self,
            Self::Fingering
                | Self::StringIndication
                | Self::FretIndication
                | Self::FretBend
                | Self::FretTap
                | Self::FrettedPluck
        )
    }

    pub fn is_staccato(self) -> bool {
        matches!(self, Self::Staccato | Self::Staccatissimo | Self::Spiccato)
    }

    /// Spiccato prints a staccato dot but stays on the attack of a tied note.
    pub fn on_release(self) -> bool {
        matches!(
            self,
            Self::BreathMark
                | Self::DetachedLegato
                | Self::Staccato
                | Self::Staccatissimo
                | Self::Tenuto
                | Self::Doit
                | Self::Falloff
                | Self::Stress
        )
    }
}

/// An articulation: how a note is played, and the numbers that say it.
///
/// Two articulations are equal when they are of one kind, as music21's are;
/// where they sit and what else they say does not count.
#[derive(Clone, Debug)]
#[must_use]
pub struct Articulation {
    kind: ArticulationKind,
    placement: Option<String>,
    display_text: Option<String>,
    finger: Option<Finger>,
    substitution: bool,
    alternate: bool,
    number: IntegerType,
    point_direction: Option<String>,
    symbol: Option<String>,
    harmonic_type: Option<String>,
    pitch_type: Option<String>,
    bend_alter: Option<ChromaticInterval>,
    pre_bend: bool,
    release: Option<FloatType>,
    with_bar: Option<String>,
}

impl PartialEq for Articulation {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
    }
}

impl Articulation {
    pub(crate) fn number(&self) -> IntegerType {
        self.number
    }

    pub(crate) fn finger(&self) -> Option<&Finger> {
        self.finger.as_ref()
    }

    /// An articulation as music21's class for `kind` starts out.
    pub fn of_kind(kind: ArticulationKind) -> Self {
        Self {
            kind,
            placement: None,
            display_text: None,
            finger: None,
            substitution: false,
            alternate: false,
            number: 0,
            point_direction: (kind == ArticulationKind::StrongAccent).then(|| "up".to_string()),
            symbol: None,
            harmonic_type: (kind == ArticulationKind::StringHarmonic)
                .then(|| "natural".to_string()),
            pitch_type: None,
            bend_alter: None,
            pre_bend: false,
            release: None,
            with_bar: None,
        }
    }

    /// The kind of articulation this started as.
    pub fn kind(&self) -> ArticulationKind {
        self.kind
    }

    /// Explicit vertical placement from the written articulation.
    pub(crate) fn placement(&self) -> Option<&str> {
        self.placement.as_deref()
    }

    /// Says where the mark sits.
    pub fn set_placement(&mut self, placement: Option<String>) {
        self.placement = placement;
    }

    /// Changes the text written for the mark.
    pub fn set_display_text(&mut self, text: Option<String>) {
        self.display_text = text;
    }

    /// Changes the finger.
    pub fn set_finger(&mut self, finger: Option<Finger>) {
        self.finger = finger;
    }

    /// Says whether it is a substitution.
    pub fn set_substitution(&mut self, substitution: bool) {
        self.substitution = substitution;
    }

    /// Says whether it is an alternate.
    pub fn set_alternate(&mut self, alternate: bool) {
        self.alternate = alternate;
    }

    /// Changes the string or fret number.
    pub fn set_number(&mut self, number: IntegerType) {
        self.number = number;
    }

    /// Changes which way it points.
    pub fn set_point_direction(&mut self, direction: Option<String>) {
        self.point_direction = direction;
    }

    /// Changes the breath mark's symbol.
    pub fn set_symbol(&mut self, symbol: Option<String>) {
        self.symbol = symbol;
    }

    /// Changes the harmonic's type.
    pub fn set_harmonic_type(&mut self, harmonic_type: Option<String>) {
        self.harmonic_type = harmonic_type;
    }

    /// Changes which pitch the written note stands for.
    pub fn set_pitch_type(&mut self, pitch_type: Option<String>) {
        self.pitch_type = pitch_type;
    }

    /// Changes how far the string is bent.
    pub fn set_bend_alter(&mut self, alter: Option<ChromaticInterval>) {
        self.bend_alter = alter;
    }

    /// Says whether the string is bent beforehand.
    pub fn set_pre_bend(&mut self, pre_bend: bool) {
        self.pre_bend = pre_bend;
    }

    /// Changes when the bend is released.
    pub fn set_release(&mut self, release: Option<FloatType>) {
        self.release = release;
    }

    /// Changes the whammy-bar movement.
    pub fn set_with_bar(&mut self, with_bar: Option<String>) {
        self.with_bar = with_bar;
    }
}

#[cfg(test)]
#[path = "../tests/articulations.rs"]
mod tests;
