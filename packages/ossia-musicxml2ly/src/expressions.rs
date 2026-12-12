//! MusicXML ornaments, fermatas and other marks attached to notes or directions.

use crate::error::{Error, Result};
use crate::pitch::Accidental;

/// One of music21's ornament classes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OrnamentKind {
    /// The base class, which plays the note as written.
    Ornament,
    /// An appoggiatura that has not said which way it resolves.
    GeneralAppoggiatura,
    /// A mordent that has not said which way it goes.
    GeneralMordent,
    /// A slide of two notes into the main one.
    Schleifer,
    /// Rapid repetitions of the note.
    Tremolo,
    /// A trill to the note above.
    Trill,
    /// The note above, the note, the note below, the note.
    Turn,
    /// A note a step above, resolving down.
    Appoggiatura,
    /// A trill a half step up.
    HalfStepTrill,
    /// A note a step below, resolving up.
    InvertedAppoggiatura,
    /// The note and the note above.
    InvertedMordent,
    /// A trill to the note below.
    InvertedTrill,
    /// The note below, the note, the note above, the note.
    InvertedTurn,
    /// The note and the note below.
    Mordent,
    /// A trill in shorter notes.
    Shake,
    /// A trill a whole step up.
    WholeStepTrill,
    /// An appoggiatura a half step above.
    HalfStepAppoggiatura,
    /// An appoggiatura a half step below.
    HalfStepInvertedAppoggiatura,
    /// An inverted mordent a half step up.
    HalfStepInvertedMordent,
    /// A mordent a half step down.
    HalfStepMordent,
    /// An appoggiatura a whole step above.
    WholeStepAppoggiatura,
    /// An appoggiatura a whole step below.
    WholeStepInvertedAppoggiatura,
    /// An inverted mordent a whole step up.
    WholeStepInvertedMordent,
    /// A mordent a whole step down.
    WholeStepMordent,
}

/// What an ornament of one kind starts out as.
struct KindRow {
    kind: OrnamentKind,
    class: &'static str,
    /// Its ancestors up to `Ornament`, nearest first.
    parents: &'static [&'static str],
    fixed_size: bool,
    placement: Option<&'static str>,
    tie_attach: &'static str,
}

const KINDS: [KindRow; 24] = [
    row(
        OrnamentKind::Ornament,
        "Ornament",
        &[],
        false,
        None,
        "first",
    ),
    row(
        OrnamentKind::GeneralAppoggiatura,
        "GeneralAppoggiatura",
        &["Ornament"],
        false,
        None,
        "first",
    ),
    row(
        OrnamentKind::GeneralMordent,
        "GeneralMordent",
        &["Ornament"],
        false,
        Some("above"),
        "first",
    ),
    row(
        OrnamentKind::Schleifer,
        "Schleifer",
        &["Ornament"],
        false,
        None,
        "first",
    ),
    row(
        OrnamentKind::Tremolo,
        "Tremolo",
        &["Ornament"],
        false,
        None,
        "first",
    ),
    row(
        OrnamentKind::Trill,
        "Trill",
        &["Ornament"],
        false,
        Some("above"),
        "all",
    ),
    row(
        OrnamentKind::Turn,
        "Turn",
        &["Ornament"],
        false,
        Some("above"),
        "all",
    ),
    row(
        OrnamentKind::Appoggiatura,
        "Appoggiatura",
        &["GeneralAppoggiatura", "Ornament"],
        false,
        None,
        "first",
    ),
    row(
        OrnamentKind::HalfStepTrill,
        "HalfStepTrill",
        &["Trill", "Ornament"],
        true,
        Some("above"),
        "all",
    ),
    row(
        OrnamentKind::InvertedAppoggiatura,
        "InvertedAppoggiatura",
        &["GeneralAppoggiatura", "Ornament"],
        false,
        None,
        "first",
    ),
    row(
        OrnamentKind::InvertedMordent,
        "InvertedMordent",
        &["GeneralMordent", "Ornament"],
        false,
        Some("above"),
        "first",
    ),
    row(
        OrnamentKind::InvertedTrill,
        "InvertedTrill",
        &["Trill", "Ornament"],
        false,
        Some("above"),
        "all",
    ),
    row(
        OrnamentKind::InvertedTurn,
        "InvertedTurn",
        &["Turn", "Ornament"],
        false,
        Some("above"),
        "all",
    ),
    row(
        OrnamentKind::Mordent,
        "Mordent",
        &["GeneralMordent", "Ornament"],
        false,
        Some("above"),
        "first",
    ),
    row(
        OrnamentKind::Shake,
        "Shake",
        &["Trill", "Ornament"],
        false,
        Some("above"),
        "all",
    ),
    row(
        OrnamentKind::WholeStepTrill,
        "WholeStepTrill",
        &["Trill", "Ornament"],
        true,
        Some("above"),
        "all",
    ),
    row(
        OrnamentKind::HalfStepAppoggiatura,
        "HalfStepAppoggiatura",
        &["Appoggiatura", "GeneralAppoggiatura", "Ornament"],
        false,
        None,
        "first",
    ),
    row(
        OrnamentKind::HalfStepInvertedAppoggiatura,
        "HalfStepInvertedAppoggiatura",
        &["InvertedAppoggiatura", "GeneralAppoggiatura", "Ornament"],
        false,
        None,
        "first",
    ),
    row(
        OrnamentKind::HalfStepInvertedMordent,
        "HalfStepInvertedMordent",
        &["InvertedMordent", "GeneralMordent", "Ornament"],
        true,
        Some("above"),
        "first",
    ),
    row(
        OrnamentKind::HalfStepMordent,
        "HalfStepMordent",
        &["Mordent", "GeneralMordent", "Ornament"],
        true,
        Some("above"),
        "first",
    ),
    row(
        OrnamentKind::WholeStepAppoggiatura,
        "WholeStepAppoggiatura",
        &["Appoggiatura", "GeneralAppoggiatura", "Ornament"],
        false,
        None,
        "first",
    ),
    row(
        OrnamentKind::WholeStepInvertedAppoggiatura,
        "WholeStepInvertedAppoggiatura",
        &["InvertedAppoggiatura", "GeneralAppoggiatura", "Ornament"],
        false,
        None,
        "first",
    ),
    row(
        OrnamentKind::WholeStepInvertedMordent,
        "WholeStepInvertedMordent",
        &["InvertedMordent", "GeneralMordent", "Ornament"],
        true,
        Some("above"),
        "first",
    ),
    row(
        OrnamentKind::WholeStepMordent,
        "WholeStepMordent",
        &["Mordent", "GeneralMordent", "Ornament"],
        true,
        Some("above"),
        "first",
    ),
];

const fn row(
    kind: OrnamentKind,
    class: &'static str,
    parents: &'static [&'static str],
    fixed_size: bool,
    placement: Option<&'static str>,
    tie_attach: &'static str,
) -> KindRow {
    KindRow {
        kind,
        class,
        parents,
        fixed_size,
        placement,
        tie_attach,
    }
}

impl OrnamentKind {
    fn row(self) -> &'static KindRow {
        KINDS
            .iter()
            .find(|row| row.kind == self)
            .expect("every kind has a row")
    }

    /// music21's class name for the kind: `"InvertedMordent"`.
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

    /// The classes above this one, nearest first, up to `Ornament`.
    pub fn parents(self) -> &'static [&'static str] {
        self.row().parents
    }

    /// Whether the kind always uses one interval, as the half-step and
    /// whole-step mordents and trills do, and so takes no accidental.
    pub fn has_fixed_size(self) -> bool {
        self.row().fixed_size
    }
}

/// When a turn starts: music21's `OrnamentDelay`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OrnamentDelay {
    /// At once, on the beat.
    NoDelay,
    /// Halfway through the note.
    Default,
}

/// An ornament.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct Ornament {
    kind: OrnamentKind,
    placement: Option<String>,
    accidental: Option<Accidental>,
    upper_accidental: Option<Accidental>,
    lower_accidental: Option<Accidental>,
    delay: OrnamentDelay,
    number_of_marks: u8,
}

impl Default for Ornament {
    /// music21's bare `Ornament`.
    fn default() -> Self {
        Self::of_kind(OrnamentKind::Ornament)
    }
}

impl Ornament {
    /// An ornament as music21's class for `kind` starts out.
    pub fn of_kind(kind: OrnamentKind) -> Self {
        let row = kind.row();
        Self {
            kind,
            placement: row.placement.map(str::to_string),
            accidental: None,
            upper_accidental: None,
            lower_accidental: None,
            delay: OrnamentDelay::NoDelay,
            number_of_marks: 3,
        }
    }

    /// The kind of ornament this started as.
    pub fn kind(&self) -> OrnamentKind {
        self.kind
    }

    /// Whether this is an ornament of that music21 class or one below it.
    pub fn is_a(&self, class: &str) -> bool {
        self.kind.class_name() == class || self.kind.parents().contains(&class)
    }

    /// Says where the sign sits.
    pub fn set_placement(&mut self, placement: Option<String>) {
        self.placement = placement;
    }

    /// Which part of a note split across a tie keeps the ornament.
    pub fn tie_attach(&self) -> &str {
        self.kind.row().tie_attach
    }

    /// Changes the accidental.
    ///
    /// # Errors
    ///
    /// A half-step or whole-step ornament, whose interval is fixed.
    pub fn set_accidental(&mut self, accidental: Option<Accidental>) -> Result<()> {
        if self.kind.has_fixed_size() {
            return Err(Error::Expression(format!(
                "Cannot set accidental of {}",
                self.kind.class_name()
            )));
        }
        self.accidental = accidental;
        Ok(())
    }

    /// Changes a turn's upper accidental.
    pub fn set_upper_accidental(&mut self, accidental: Option<Accidental>) {
        self.upper_accidental = accidental;
    }

    /// Changes a turn's lower accidental.
    pub fn set_lower_accidental(&mut self, accidental: Option<Accidental>) {
        self.lower_accidental = accidental;
    }

    /// Changes when a turn starts.
    pub fn set_delay(&mut self, delay: OrnamentDelay) {
        self.delay = delay;
    }

    /// Changes how many strokes cross the stem.
    ///
    /// # Errors
    ///
    /// More than eight.
    pub fn set_number_of_marks(&mut self, marks: u8) -> Result<()> {
        if marks > 8 {
            return Err(Error::Expression(
                "Number of marks must be a number from 0 to 8".to_string(),
            ));
        }
        self.number_of_marks = marks;
        Ok(())
    }
}

/// Which way up a fermata is drawn: music21's `Fermata.type`, which
/// MusicXML says is `upright` or `inverted` and music21 lets be any text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FermataType {
    /// The arc opening downward, above the staff: MusicXML's `upright`.
    Upright,
    /// The arc opening upward: MusicXML's `inverted`, and music21's default.
    #[default]
    Inverted,
}

/// A pause of unmeasured length over a note: music21's `Fermata`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[must_use]
pub struct Fermata {
    fermata_type: FermataType,
    shape: Option<String>,
}

impl Fermata {
    /// A normal fermata, drawn inverted as music21's starts out.
    pub fn new() -> Self {
        Self::default()
    }

    /// Says which way up it is drawn.
    pub fn set_fermata_type(&mut self, fermata_type: FermataType) {
        self.fermata_type = fermata_type;
    }

    /// Sets its shape; `normal` is the arc and is kept as nothing.
    pub fn set_shape(&mut self, shape: Option<String>) {
        self.shape = shape.filter(|shape| shape != "normal");
    }
}

/// How a chord's notes are spread: music21's `ArpeggioMark.type`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ArpeggioType {
    /// A wavy line, bottom to top.
    #[default]
    Normal,
    /// A wavy line with an arrow pointing up.
    Up,
    /// A wavy line with an arrow pointing down.
    Down,
    /// A bracket: this chord is not spread, among ones that are.
    NonArpeggio,
}

impl ArpeggioType {
    /// Reads music21's name for it.
    pub fn from_name(name: &str) -> Result<Self> {
        match name {
            "normal" => Ok(Self::Normal),
            "up" => Ok(Self::Up),
            "down" => Ok(Self::Down),
            "non-arpeggio" => Ok(Self::NonArpeggio),
            other => Err(Error::Value(format!(
                "Arpeggio type must be \"normal\", \"up\", \"down\", or \"non-arpeggio\", not '{other}'."
            ))),
        }
    }
}

/// Words written over or under the staff: music21's `TextExpression`, a
/// score's *dolce* or *cresc.* or a movement's *Grave* where it is not read
/// as a tempo.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[must_use]
pub struct TextExpression {
    content: String,
    placement: crate::display::Drawn<Option<crate::notation::Placement>>,
}

impl TextExpression {
    /// Words to write.
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            placement: crate::display::Drawn(None),
        }
    }

    /// Says which side of the staff the words are written on.
    pub fn set_placement(&mut self, placement: Option<crate::notation::Placement>) {
        self.placement.0 = placement;
    }
}

/// A letter or number marking a place to rehearse from: music21's
/// `RehearsalMark`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[must_use]
pub struct RehearsalMark {
    content: String,
    placement: crate::display::Drawn<Option<crate::notation::Placement>>,
    enclosure: crate::display::Drawn<Option<String>>,
}

impl RehearsalMark {
    /// A mark reading as given, `A` or `12`.
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            placement: crate::display::Drawn(None),
            enclosure: crate::display::Drawn(None),
        }
    }

    /// Says which side of the staff the mark is written on.
    pub fn set_placement(&mut self, placement: Option<crate::notation::Placement>) {
        self.placement.0 = placement;
    }

    /// Says what is drawn round the mark.
    pub fn set_enclosure(&mut self, enclosure: Option<String>) {
        self.enclosure.0 = enclosure;
    }
}

/// Something written on a note that is not its pitch or length: an entry
/// of music21's `GeneralNote.expressions`.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Expression {
    /// An ornament: a mordent, a trill, a turn and the rest. Boxed, as an
    /// ornament is large and most expressions are not one.
    Ornament(Box<Ornament>),
    /// A fermata.
    Fermata(Fermata),
    /// A chord spread from one end to the other.
    Arpeggio(ArpeggioType),
}

impl From<Ornament> for Expression {
    fn from(value: Ornament) -> Self {
        Self::Ornament(Box::new(value))
    }
}

impl From<Fermata> for Expression {
    fn from(value: Fermata) -> Self {
        Self::Fermata(value)
    }
}

impl Expression {
    /// Which piece of a note split across a tie keeps this expression:
    /// music21's `tieAttach`, `"first"`, `"last"` or `"all"`. A fermata stays
    /// on the last piece, an arpeggio on the first, and an ornament where it
    /// says.
    pub fn tie_attach(&self) -> &str {
        match self {
            Self::Ornament(ornament) => ornament.tie_attach(),
            Self::Fermata(_) => "last",
            Self::Arpeggio(_) => "first",
        }
    }

    /// Whether this is a trill, the one expression music21 hands the pieces
    /// of a split note to: only its `Trill` has `splitClient`.
    fn is_trill(&self) -> bool {
        matches!(self, Self::Ornament(ornament) if ornament.is_a("Trill"))
    }
}

/// Keep trills on the first tied segment and distribute other expressions
/// according to their attachment rules.
pub(crate) fn split_expressions(expressions: &[Expression]) -> (Vec<Expression>, Vec<Expression>) {
    let mut first = Vec::new();
    let mut second = Vec::new();
    for expression in expressions {
        if expression.is_trill() {
            first.push(expression.clone());
            continue;
        }
        match expression.tie_attach() {
            "first" => first.push(expression.clone()),
            "last" => second.push(expression.clone()),
            _ => {
                first.push(expression.clone());
                second.push(expression.clone());
            }
        }
    }
    (first, second)
}

#[cfg(test)]
#[path = "../tests/expressions.rs"]
mod tests;
