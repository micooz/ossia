//! Notation attached to a note or a chord: ties, noteheads, stem direction,
//! colour and lyrics.
//!
//! These are the parts of music21's `note.NotRest` and `note.GeneralNote`
//! that carry musical intent rather than layout. A tie says two written notes
//! sound as one; a diamond notehead says a string harmonic; a lyric is the
//! text sung on the note. None of them need a stream to mean something, which
//! is why they live in the data model here alongside pitch and duration.

use crate::{
    defaults::IntegerType,
    error::{Error, Result},
};

/// How a tie joins this note to its neighbours: music21's `tie.Tie.type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TieType {
    /// The note begins a tie.
    Start,
    /// The note ends a tie.
    Stop,
    /// The note is tied both from the one before and to the one after.
    Continue,
    /// The note rings on with no written end, as a piano pedal note does.
    LetRing,
    /// A `continue` that also lets the sound ring on.
    ContinueLetRing,
}

impl TieType {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "start" => Some(Self::Start),
            "stop" => Some(Self::Stop),
            "continue" => Some(Self::Continue),
            "let-ring" => Some(Self::LetRing),
            "continue-let-ring" => Some(Self::ContinueLetRing),
            _ => None,
        }
    }
}

/// How the tie is drawn: music21's `tie.Tie.style`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TieStyle {
    /// A solid tie.
    #[default]
    Normal,
    /// A dotted tie.
    Dotted,
    /// A dashed tie.
    Dashed,
    /// A tie that sounds but is not drawn.
    Hidden,
}

impl TieStyle {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "normal" => Some(Self::Normal),
            "dotted" => Some(Self::Dotted),
            "dashed" => Some(Self::Dashed),
            "hidden" => Some(Self::Hidden),
            _ => None,
        }
    }
}

/// Which side of the note a mark sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Placement {
    /// Above the note.
    Above,
    /// Below the note.
    Below,
}

impl Placement {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "above" => Some(Self::Above),
            "below" => Some(Self::Below),
            _ => None,
        }
    }
}

/// A tie joining a note to its neighbours: music21's `tie.Tie`.
///
/// A tie on the first of two notes is enough to say they sound as one; the
/// matching `Stop` on the second is what a MusicXML writer needs, not what
/// the music needs.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[must_use]
pub struct Tie {
    tie_type: TieType,
    style: TieStyle,
    placement: Option<Placement>,
}

impl Tie {
    /// A tie of the given type, drawn normally, with no placement of its own.
    pub fn new(tie_type: TieType) -> Self {
        Self {
            tie_type,
            style: TieStyle::default(),
            placement: None,
        }
    }

    /// The tie type.
    pub fn tie_type(&self) -> TieType {
        self.tie_type
    }

    /// Replaces the tie type.
    pub fn set_tie_type(&mut self, tie_type: TieType) {
        self.tie_type = tie_type;
    }

    /// Sets how the tie is drawn.
    pub fn set_style(&mut self, style: TieStyle) {
        self.style = style;
    }

    /// Sets which side of the note the tie sits on.
    pub fn set_placement(&mut self, placement: Option<Placement>) {
        self.placement = placement;
    }
}

/// The shape drawn for a note head: music21's `noteheadTypeNames`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[must_use]
pub enum Notehead {
    /// `arrow down`
    ArrowDown,
    /// `arrow up`
    ArrowUp,
    /// `back slashed`
    BackSlashed,
    /// `circle dot`
    CircleDot,
    /// `circle-x`
    CircleX,
    /// `circled`
    Circled,
    /// `cluster`
    Cluster,
    /// `cross`
    Cross,
    /// `diamond`, which is how a string harmonic is written.
    Diamond,
    /// `do`
    Do,
    /// `fa`
    Fa,
    /// `fa up`
    FaUp,
    /// `inverted triangle`
    InvertedTriangle,
    /// `la`
    La,
    /// `left triangle`
    LeftTriangle,
    /// `mi`
    Mi,
    /// `none`
    NoneShape,
    /// `normal`, the default.
    #[default]
    Normal,
    /// `other`
    Other,
    /// `re`
    Re,
    /// `rectangle`
    Rectangle,
    /// `slash`
    Slash,
    /// `slashed`
    Slashed,
    /// `so`
    So,
    /// `square`
    Square,
    /// `ti`
    Ti,
    /// `triangle`
    Triangle,
    /// `x`
    X,
}

impl Notehead {
    pub fn from_name(name: &str) -> Result<Self> {
        match name {
            "arrow down" => Ok(Self::ArrowDown),
            "arrow up" => Ok(Self::ArrowUp),
            "back slashed" => Ok(Self::BackSlashed),
            "circle dot" => Ok(Self::CircleDot),
            "circle-x" => Ok(Self::CircleX),
            "circled" => Ok(Self::Circled),
            "cluster" => Ok(Self::Cluster),
            "cross" => Ok(Self::Cross),
            "diamond" => Ok(Self::Diamond),
            "do" => Ok(Self::Do),
            "fa" => Ok(Self::Fa),
            "fa up" => Ok(Self::FaUp),
            "inverted triangle" => Ok(Self::InvertedTriangle),
            "la" => Ok(Self::La),
            "left triangle" => Ok(Self::LeftTriangle),
            "mi" => Ok(Self::Mi),
            "none" => Ok(Self::NoneShape),
            "normal" => Ok(Self::Normal),
            "other" => Ok(Self::Other),
            "re" => Ok(Self::Re),
            "rectangle" => Ok(Self::Rectangle),
            "slash" => Ok(Self::Slash),
            "slashed" => Ok(Self::Slashed),
            "so" => Ok(Self::So),
            "square" => Ok(Self::Square),
            "ti" => Ok(Self::Ti),
            "triangle" => Ok(Self::Triangle),
            "x" => Ok(Self::X),
            _ => Err(Error::Notation(format!(
                "not a valid notehead type name: '{name}'"
            ))),
        }
    }
}

/// A MusicXML beam at one level. Hooks extend only to the adjacent side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Beam {
    Start,
    Continue,
    Stop,
    ForwardHook,
    BackwardHook,
}

/// The beams of one note, one for each level it is beamed at: music21's
/// `beam.Beams`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[must_use]
pub struct Beams {
    beams: Vec<Beam>,
}

impl Beams {
    /// No beams at all.
    pub fn new() -> Self {
        Self::default()
    }

    /// The beams, in level order.
    pub fn beams(&self) -> &[Beam] {
        &self.beams
    }

    /// Whether the note carries no beam at all.
    pub fn is_empty(&self) -> bool {
        self.beams.is_empty()
    }

    /// The beams, to be edited in place.
    pub fn beams_mut(&mut self) -> &mut Vec<Beam> {
        &mut self.beams
    }
}

/// How large a note is drawn beside the notes around it: MusicXML's
/// symbol size, which music21 keeps as the style's `noteSize`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NoteSize {
    /// The ordinary size.
    Full,
    /// A cue note, drawn small: another part's line, shown to help an entry.
    Cue,
    /// A grace note's size.
    Grace,
    /// A cue note's grace note.
    GraceCue,
    /// Drawn larger than the rest.
    Large,
}

impl NoteSize {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "full" => Some(Self::Full),
            "cue" => Some(Self::Cue),
            "grace" => Some(Self::Grace),
            "grace-cue" => Some(Self::GraceCue),
            "large" => Some(Self::Large),
            _ => None,
        }
    }
}

/// Which way the stem points: music21's `stemDirectionNames`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StemDirection {
    /// Stems both up and down, for a divided part.
    Double,
    /// Stem down.
    Down,
    /// Written with no stem at all, as a harmonic sounding pitch is.
    NoStem,
    /// Not said, the default.
    #[default]
    Unspecified,
    /// Stem up.
    Up,
}

impl StemDirection {
    pub fn from_name(name: &str) -> Result<Self> {
        match name {
            "double" => Ok(Self::Double),
            "down" => Ok(Self::Down),
            "none" | "noStem" => Ok(Self::NoStem),
            "unspecified" => Ok(Self::Unspecified),
            "up" => Ok(Self::Up),
            _ => Err(Error::Notation(format!(
                "not a valid stem direction name: {name}"
            ))),
        }
    }
}

/// Where a lyric sits in a word: music21's `Lyric.syllabic`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Syllabic {
    /// The whole word.
    Single,
    /// The first syllable of a word, hyphenated to what follows.
    Begin,
    /// A middle syllable, hyphenated on both sides.
    Middle,
    /// The last syllable of a word.
    End,
    /// A syllable that carries no hyphens, written as `text` in MusicXML.
    Composite,
}

impl Syllabic {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "single" => Some(Self::Single),
            "begin" => Some(Self::Begin),
            "middle" => Some(Self::Middle),
            "end" => Some(Self::End),
            "composite" => Some(Self::Composite),
            _ => None,
        }
    }
}

/// A syllable of text sung on a note: music21's `note.Lyric`.
///
/// The syllabic value records the position of this syllable in its word.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[must_use]
pub struct Lyric {
    /// The syllable, or nothing at all: music21 leaves the text of a bare
    /// `Lyric()` unset, and a lyric nobody has sung anything to is not the
    /// same as one sung to silence.
    text: Option<String>,
    number: IntegerType,
    syllabic: Syllabic,
    pub(crate) extend: bool,
    identifier: Option<String>,
    components: Vec<Lyric>,
    elision_before: String,
    color: crate::display::Color,
    justify: crate::display::Drawn<Option<Justification>>,
    placement: crate::display::Drawn<Option<Placement>>,
    hidden: crate::display::Drawn<bool>,
}

/// How a line of text lines up with where it is placed: music21's
/// `TextStyle.justify`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Justification {
    /// Starting there.
    Left,
    /// Centred on it.
    Center,
    /// Ending there.
    Right,
    /// Spread to fill the line, which MusicXML cannot say.
    Full,
}

impl Justification {
    /// Reads music21's name for a justification, whatever its case.
    ///
    /// # Errors
    ///
    /// Anything else, as music21's `TextFormatException`.
    pub fn from_name(name: &str) -> Result<Self> {
        match name.to_lowercase().as_str() {
            "left" => Ok(Self::Left),
            "center" => Ok(Self::Center),
            "right" => Ok(Self::Right),
            "full" => Ok(Self::Full),
            _ => Err(Error::Notation(format!(
                "Not a supported justification: '{name}'"
            ))),
        }
    }
}

/// What music21's `Lyric.elisionBefore` starts as: a space between this
/// syllable and the one before it inside a composite lyric.
const DEFAULT_ELISION: &str = " ";

impl Lyric {
    /// A lyric with nothing sung to it yet, which is music21's bare
    /// `Lyric()`: it says nothing about where it falls in a word, and
    /// writing its text does not make it say so.
    pub fn unsung() -> Self {
        Self {
            text: Some(String::new()),
            number: 1,
            syllabic: Syllabic::Single,
            extend: false,
            identifier: None,
            components: Vec::new(),
            elision_before: DEFAULT_ELISION.to_string(),
            color: crate::display::Drawn(None),
            justify: crate::display::Drawn(None),
            placement: crate::display::Drawn(None),
            hidden: crate::display::Drawn(false),
        }
    }

    /// Says what colour the syllable is written in.
    pub fn set_color(&mut self, color: Option<String>) {
        self.color.0 = color;
    }

    /// Says how the syllable lines up under its note.
    pub fn set_justify(&mut self, justify: Option<Justification>) {
        self.justify.0 = justify;
    }

    /// Says which side of the staff the syllable is written on.
    pub fn set_placement(&mut self, placement: Option<Placement>) {
        self.placement.0 = placement;
    }

    /// Says whether the syllable is left off the page.
    pub fn set_hidden(&mut self, hidden: bool) {
        self.hidden.0 = hidden;
    }

    /// The syllable without its hyphens.
    ///
    /// A composite lyric has no text of its own: it reads as its components
    /// run together, each joined on by its own [`Self::elision_before`].
    pub fn text(&self) -> String {
        let Some((first, rest)) = self.components.split_first() else {
            return self.text.clone().unwrap_or_default();
        };
        let mut text = first.text();
        for component in rest {
            text.push_str(&component.elision_before);
            text.push_str(&component.text());
        }
        text
    }

    /// Replaces the syllable text, leaving its position in the word alone.
    ///
    /// Setting the text of a composite lyric drops its components, which is
    /// what music21 does: the text you gave it is now the whole of it.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.components.clear();
        self.text = Some(text.into());
    }

    /// Whether this lyric is several lyrics sung together rather than one
    /// syllable: music21's `isComposite`.
    pub fn is_composite(&self) -> bool {
        !self.components.is_empty()
    }

    /// Makes this lyric the several lyrics given, run together. An empty
    /// list makes it an ordinary one again, keeping the text it had.
    pub fn set_components(&mut self, components: Vec<Lyric>) {
        self.components = components;
    }

    /// Sets what joins this syllable to the one before it.
    pub fn set_elision_before(&mut self, elision: impl Into<String>) {
        self.elision_before = elision.into();
    }

    /// The verse number, counting from one.
    pub fn number(&self) -> IntegerType {
        self.number
    }

    /// Sets which verse this lyric belongs to.
    ///
    /// Any whole number will do, as music21's own setter allows: its
    /// MusicXML reader numbers a verse `0` when the score named it with
    /// something that is not a number at all, and keeps the name as the
    /// identifier.
    pub fn set_number(&mut self, number: IntegerType) {
        self.number = number;
    }

    /// Where the syllable falls in its word. A composite lyric reads as
    /// [`Syllabic::Composite`] whatever it was set to.
    pub fn syllabic(&self) -> Syllabic {
        if self.is_composite() {
            return Syllabic::Composite;
        }
        self.syllabic
    }

    /// Sets where the syllable falls in its word.
    pub fn set_syllabic(&mut self, syllabic: Syllabic) {
        self.syllabic = syllabic;
    }

    /// Names this verse, or clears the name so the number stands in.
    pub fn set_identifier(&mut self, identifier: Option<String>) {
        self.identifier = identifier;
    }
}

#[cfg(test)]
#[path = "../tests/notation.rs"]
mod tests;
