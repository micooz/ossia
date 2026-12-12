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

/// What an articulation of one kind starts out as.
struct KindRow {
    kind: ArticulationKind,
    class: &'static str,
    /// Its ancestors up to `Articulation`, in music21's method resolution
    /// order.
    parents: &'static [&'static str],
    tie_attach: &'static str,
    /// The fields past the base ones music21's class carries, by music21's
    /// name for them.
    fields: &'static [&'static str],
}

/// One of music21's articulation classes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArticulationKind {
    /// music21's `articulations.Articulation`.
    Articulation,
    /// music21's `articulations.Caesura`.
    Caesura,
    /// music21's `articulations.DynamicArticulation`.
    DynamicArticulation,
    /// music21's `articulations.LengthArticulation`.
    LengthArticulation,
    /// music21's `articulations.PitchArticulation`.
    PitchArticulation,
    /// music21's `articulations.TechnicalIndication`.
    TechnicalIndication,
    /// music21's `articulations.TimbreArticulation`.
    TimbreArticulation,
    /// music21's `articulations.Accent`.
    Accent,
    /// music21's `articulations.Bowing`.
    Bowing,
    /// music21's `articulations.BreathMark`.
    BreathMark,
    /// music21's `articulations.DetachedLegato`.
    DetachedLegato,
    /// music21's `articulations.Fingering`.
    Fingering,
    /// music21's `articulations.FretIndication`.
    FretIndication,
    /// music21's `articulations.HandbellIndication`.
    HandbellIndication,
    /// music21's `articulations.Harmonic`.
    Harmonic,
    /// music21's `articulations.HarpIndication`.
    HarpIndication,
    /// music21's `articulations.IndeterminateSlide`.
    IndeterminateSlide,
    /// music21's `articulations.OrganIndication`.
    OrganIndication,
    /// music21's `articulations.Staccato`.
    Staccato,
    /// music21's `articulations.Tenuto`.
    Tenuto,
    /// music21's `articulations.Unstress`.
    Unstress,
    /// music21's `articulations.WindIndication`.
    WindIndication,
    /// music21's `articulations.BrassIndication`.
    BrassIndication,
    /// music21's `articulations.Doit`.
    Doit,
    /// music21's `articulations.DownBow`.
    DownBow,
    /// music21's `articulations.Falloff`.
    Falloff,
    /// music21's `articulations.FretBend`.
    FretBend,
    /// music21's `articulations.FretTap`.
    FretTap,
    /// music21's `articulations.HarpFingerNails`.
    HarpFingerNails,
    /// music21's `articulations.OpenString`.
    OpenString,
    /// music21's `articulations.OrganHeel`.
    OrganHeel,
    /// music21's `articulations.OrganToe`.
    OrganToe,
    /// music21's `articulations.Pizzicato`.
    Pizzicato,
    /// music21's `articulations.Plop`.
    Plop,
    /// music21's `articulations.Scoop`.
    Scoop,
    /// music21's `articulations.Staccatissimo`.
    Staccatissimo,
    /// music21's `articulations.Stopped`.
    Stopped,
    /// music21's `articulations.Stress`.
    Stress,
    /// music21's `articulations.StringIndication`.
    StringIndication,
    /// music21's `articulations.StringThumbPosition`.
    StringThumbPosition,
    /// music21's `articulations.StrongAccent`.
    StrongAccent,
    /// music21's `articulations.TonguingIndication`.
    TonguingIndication,
    /// music21's `articulations.UpBow`.
    UpBow,
    /// music21's `articulations.WoodwindIndication`.
    WoodwindIndication,
    /// music21's `articulations.DoubleTongue`.
    DoubleTongue,
    /// music21's `articulations.FrettedPluck`.
    FrettedPluck,
    /// music21's `articulations.NailPizzicato`.
    NailPizzicato,
    /// music21's `articulations.SnapPizzicato`.
    SnapPizzicato,
    /// music21's `articulations.StringHarmonic`.
    StringHarmonic,
    /// music21's `articulations.TripleTongue`.
    TripleTongue,
    /// music21's `articulations.Spiccato`.
    Spiccato,
    /// music21's `articulations.StringFingering`.
    StringFingering,
}

/// What an articulation of each kind starts out as, and which of the
/// fields beside the base ones its class carries.
const KINDS: [KindRow; 52] = [
    KindRow {
        kind: ArticulationKind::Articulation,
        class: "Articulation",
        parents: &[],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::Caesura,
        class: "Caesura",
        parents: &["Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::DynamicArticulation,
        class: "DynamicArticulation",
        parents: &["Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::LengthArticulation,
        class: "LengthArticulation",
        parents: &["Articulation"],
        tie_attach: "last",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::PitchArticulation,
        class: "PitchArticulation",
        parents: &["Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::TechnicalIndication,
        class: "TechnicalIndication",
        parents: &["Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::TimbreArticulation,
        class: "TimbreArticulation",
        parents: &["Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::Accent,
        class: "Accent",
        parents: &["DynamicArticulation", "Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::Bowing,
        class: "Bowing",
        parents: &["TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::BreathMark,
        class: "BreathMark",
        parents: &["LengthArticulation", "Articulation"],
        tie_attach: "last",
        fields: &["symbol"],
    },
    KindRow {
        kind: ArticulationKind::DetachedLegato,
        class: "DetachedLegato",
        parents: &["LengthArticulation", "Articulation"],
        tie_attach: "last",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::Fingering,
        class: "Fingering",
        parents: &["TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &["alternate", "fingerNumber", "substitution"],
    },
    KindRow {
        kind: ArticulationKind::FretIndication,
        class: "FretIndication",
        parents: &["TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &["number"],
    },
    KindRow {
        kind: ArticulationKind::HandbellIndication,
        class: "HandbellIndication",
        parents: &["TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::Harmonic,
        class: "Harmonic",
        parents: &["TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::HarpIndication,
        class: "HarpIndication",
        parents: &["TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::IndeterminateSlide,
        class: "IndeterminateSlide",
        parents: &["PitchArticulation", "Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::OrganIndication,
        class: "OrganIndication",
        parents: &["TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &["substitution"],
    },
    KindRow {
        kind: ArticulationKind::Staccato,
        class: "Staccato",
        parents: &["LengthArticulation", "Articulation"],
        tie_attach: "last",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::Tenuto,
        class: "Tenuto",
        parents: &["LengthArticulation", "Articulation"],
        tie_attach: "last",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::Unstress,
        class: "Unstress",
        parents: &["DynamicArticulation", "Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::WindIndication,
        class: "WindIndication",
        parents: &["TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::BrassIndication,
        class: "BrassIndication",
        parents: &["WindIndication", "TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::Doit,
        class: "Doit",
        parents: &["IndeterminateSlide", "PitchArticulation", "Articulation"],
        tie_attach: "last",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::DownBow,
        class: "DownBow",
        parents: &["Bowing", "TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::Falloff,
        class: "Falloff",
        parents: &["IndeterminateSlide", "PitchArticulation", "Articulation"],
        tie_attach: "last",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::FretBend,
        class: "FretBend",
        parents: &["FretIndication", "TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &["bendAlter", "number", "preBend", "release", "withBar"],
    },
    KindRow {
        kind: ArticulationKind::FretTap,
        class: "FretTap",
        parents: &["FretIndication", "TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &["number"],
    },
    KindRow {
        kind: ArticulationKind::HarpFingerNails,
        class: "HarpFingerNails",
        parents: &["HarpIndication", "TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::OpenString,
        class: "OpenString",
        parents: &["Bowing", "TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::OrganHeel,
        class: "OrganHeel",
        parents: &["OrganIndication", "TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &["substitution"],
    },
    KindRow {
        kind: ArticulationKind::OrganToe,
        class: "OrganToe",
        parents: &["OrganIndication", "TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &["substitution"],
    },
    KindRow {
        kind: ArticulationKind::Pizzicato,
        class: "Pizzicato",
        parents: &["Bowing", "TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::Plop,
        class: "Plop",
        parents: &["IndeterminateSlide", "PitchArticulation", "Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::Scoop,
        class: "Scoop",
        parents: &["IndeterminateSlide", "PitchArticulation", "Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::Staccatissimo,
        class: "Staccatissimo",
        parents: &["Staccato", "LengthArticulation", "Articulation"],
        tie_attach: "last",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::Stopped,
        class: "Stopped",
        parents: &["WindIndication", "TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::Stress,
        class: "Stress",
        parents: &["DynamicArticulation", "LengthArticulation", "Articulation"],
        tie_attach: "last",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::StringIndication,
        class: "StringIndication",
        parents: &["Bowing", "TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &["number"],
    },
    KindRow {
        kind: ArticulationKind::StringThumbPosition,
        class: "StringThumbPosition",
        parents: &["Bowing", "TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::StrongAccent,
        class: "StrongAccent",
        parents: &["Accent", "DynamicArticulation", "Articulation"],
        tie_attach: "first",
        fields: &["pointDirection"],
    },
    KindRow {
        kind: ArticulationKind::TonguingIndication,
        class: "TonguingIndication",
        parents: &["WindIndication", "TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::UpBow,
        class: "UpBow",
        parents: &["Bowing", "TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::WoodwindIndication,
        class: "WoodwindIndication",
        parents: &["WindIndication", "TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::DoubleTongue,
        class: "DoubleTongue",
        parents: &[
            "TonguingIndication",
            "WindIndication",
            "TechnicalIndication",
            "Articulation",
        ],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::FrettedPluck,
        class: "FrettedPluck",
        parents: &[
            "FretIndication",
            "Fingering",
            "TechnicalIndication",
            "Articulation",
        ],
        tie_attach: "first",
        fields: &["alternate", "fingerNumber", "number", "substitution"],
    },
    KindRow {
        kind: ArticulationKind::NailPizzicato,
        class: "NailPizzicato",
        parents: &["Pizzicato", "Bowing", "TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::SnapPizzicato,
        class: "SnapPizzicato",
        parents: &["Pizzicato", "Bowing", "TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::StringHarmonic,
        class: "StringHarmonic",
        parents: &["Bowing", "Harmonic", "TechnicalIndication", "Articulation"],
        tie_attach: "first",
        fields: &["harmonicType", "pitchType"],
    },
    KindRow {
        kind: ArticulationKind::TripleTongue,
        class: "TripleTongue",
        parents: &[
            "TonguingIndication",
            "WindIndication",
            "TechnicalIndication",
            "Articulation",
        ],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::Spiccato,
        class: "Spiccato",
        parents: &[
            "Staccato",
            "LengthArticulation",
            "Accent",
            "DynamicArticulation",
            "Articulation",
        ],
        tie_attach: "first",
        fields: &[],
    },
    KindRow {
        kind: ArticulationKind::StringFingering,
        class: "StringFingering",
        parents: &[
            "StringIndication",
            "Bowing",
            "Fingering",
            "TechnicalIndication",
            "Articulation",
        ],
        tie_attach: "first",
        fields: &["alternate", "fingerNumber", "number", "substitution"],
    },
];

impl ArticulationKind {
    fn row(self) -> &'static KindRow {
        KINDS
            .iter()
            .find(|row| row.kind == self)
            .expect("every kind has a row")
    }

    /// music21's class name for the kind: `"StrongAccent"`.
    pub fn class_name(self) -> &'static str {
        self.row().class
    }

    /// The kind music21 names by that class.
    pub fn from_class_name(class: &str) -> Option<Self> {
        KINDS
            .iter()
            .find(|row| row.class == class)
            .map(|row| row.kind)
    }

    /// The classes above this one, in music21's method resolution order, up
    /// to `Articulation`. A spiccato is a staccato and an accent both.
    pub fn parents(self) -> &'static [&'static str] {
        self.row().parents
    }

    /// Whether music21's class for the kind carries the field music21 names
    /// `field`: `"fingerNumber"`, `"number"`, `"bendAlter"` and the rest.
    pub fn has_field(self, field: &str) -> bool {
        self.row().fields.contains(&field)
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
    tie_attach: String,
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

impl Default for Articulation {
    /// music21's bare `Articulation`.
    fn default() -> Self {
        Self::of_kind(ArticulationKind::Articulation)
    }
}

impl Articulation {
    /// An articulation as music21's class for `kind` starts out.
    pub fn of_kind(kind: ArticulationKind) -> Self {
        let row = kind.row();
        Self {
            kind,
            placement: None,
            tie_attach: row.tie_attach.to_string(),
            display_text: None,
            finger: None,
            substitution: false,
            alternate: false,
            number: 0,
            point_direction: kind.has_field("pointDirection").then(|| "up".to_string()),
            symbol: None,
            harmonic_type: kind
                .has_field("harmonicType")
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

    /// Whether this is an articulation of that music21 class or one below
    /// it: `is_a("Staccato")` holds for a spiccato.
    pub fn is_a(&self, class: &str) -> bool {
        self.kind.class_name() == class || self.kind.parents().contains(&class)
    }

    /// Says where the mark sits.
    pub fn set_placement(&mut self, placement: Option<String>) {
        self.placement = placement;
    }

    /// Which part of a note split across a tie keeps the mark: music21's
    /// `tieAttach`, `"first"`, `"last"` or `"all"`.
    pub fn tie_attach(&self) -> &str {
        &self.tie_attach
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
