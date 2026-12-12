//! MusicXML ornaments, fermatas and other marks attached to notes or directions.

use crate::error::{Error, Result};
use crate::pitch::Accidental;

/// Ornaments read from a MusicXML notations element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrnamentKind {
    Ornament,
    Schleifer,
    Tremolo,
    Trill,
    Turn,
    InvertedTurn,
    Mordent,
    InvertedMordent,
    Shake,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrnamentDelay {
    NoDelay,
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

impl Ornament {
    pub(crate) fn number_of_marks(&self) -> u8 {
        self.number_of_marks
    }

    /// An ornament as music21's class for `kind` starts out.
    pub fn of_kind(kind: OrnamentKind) -> Self {
        let placement = match kind {
            OrnamentKind::Ornament | OrnamentKind::Schleifer | OrnamentKind::Tremolo => None,
            _ => Some("above".to_string()),
        };
        Self {
            kind,
            placement,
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

    /// Says where the sign sits.
    pub fn set_placement(&mut self, placement: Option<String>) {
        self.placement = placement;
    }

    /// Turns can carry separate upper and lower neighbor accidentals.
    pub fn set_accidental_mark(&mut self, mark: Accidental, below: bool) {
        use OrnamentKind::*;
        match self.kind {
            Turn | InvertedTurn if below => self.lower_accidental = Some(mark),
            Turn | InvertedTurn => self.upper_accidental = Some(mark),
            Trill | Shake | Mordent | InvertedMordent => self.accidental = Some(mark),
            Ornament | Schleifer | Tremolo => {}
        }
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
    pub(crate) fn content(&self) -> &str {
        &self.content
    }

    pub(crate) fn placement(&self) -> Option<crate::notation::Placement> {
        self.placement.0
    }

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
    pub(crate) fn content(&self) -> &str {
        &self.content
    }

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
    /// A dynamic attached to a grace attack before the main beat.
    GraceDynamic(String),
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

/// Fermatas stay on the release. Turns repeat on both tied segments.
/// Other ornaments and arpeggios stay on the attack.
pub(crate) fn split_expressions(expressions: &[Expression]) -> (Vec<Expression>, Vec<Expression>) {
    let mut first = Vec::new();
    let mut second = Vec::new();
    for expression in expressions {
        match expression {
            Expression::Fermata(_) => second.push(expression.clone()),
            Expression::Ornament(ornament)
                if matches!(
                    ornament.kind(),
                    OrnamentKind::Turn | OrnamentKind::InvertedTurn
                ) =>
            {
                first.push(expression.clone());
                second.push(expression.clone());
            }
            _ => first.push(expression.clone()),
        }
    }
    (first, second)
}

#[cfg(test)]
#[path = "../tests/expressions.rs"]
mod tests;
