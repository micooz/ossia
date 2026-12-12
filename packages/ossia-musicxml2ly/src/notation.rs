//! Notation attached to a note or a chord: ties, noteheads, stem direction,
//! colour and lyrics.
//!
//! These are the parts of music21's `note.NotRest` and `note.GeneralNote`
//! that carry musical intent rather than layout. A tie says two written notes
//! sound as one; a diamond notehead says a string harmonic; a lyric is the
//! text sung on the note. None of them need a stream to mean something, which
//! is why they live in the data model here alongside pitch and duration.

use std::fmt;
use std::str::FromStr;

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
    /// Every tie type, in music21's order.
    pub const ALL: [TieType; 5] = [
        TieType::Start,
        TieType::Stop,
        TieType::Continue,
        TieType::LetRing,
        TieType::ContinueLetRing,
    ];

    /// music21's name for the type.
    pub fn as_str(self) -> &'static str {
        match self {
            TieType::Start => "start",
            TieType::Stop => "stop",
            TieType::Continue => "continue",
            TieType::LetRing => "let-ring",
            TieType::ContinueLetRing => "continue-let-ring",
        }
    }

    /// Reads music21's name for the type.
    pub fn from_name(name: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|candidate| candidate.as_str() == name)
            .ok_or_else(|| {
                let valid = Self::ALL
                    .iter()
                    .map(|candidate| format!("'{}'", candidate.as_str()))
                    .collect::<Vec<_>>()
                    .join(", ");
                Error::Notation(format!("Type must be one of ({valid}), not {name}"))
            })
    }
}

impl fmt::Display for TieType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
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
    /// Every tie style.
    pub const ALL: [TieStyle; 4] = [
        TieStyle::Normal,
        TieStyle::Dotted,
        TieStyle::Dashed,
        TieStyle::Hidden,
    ];

    /// music21's name for the style.
    pub fn as_str(self) -> &'static str {
        match self {
            TieStyle::Normal => "normal",
            TieStyle::Dotted => "dotted",
            TieStyle::Dashed => "dashed",
            TieStyle::Hidden => "hidden",
        }
    }

    /// Reads music21's name for the style.
    pub fn from_name(name: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|candidate| candidate.as_str() == name)
            .ok_or_else(|| Error::Notation(format!("not a valid tie style: {name}")))
    }
}

impl fmt::Display for TieStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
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
    /// music21's name for the placement.
    pub fn as_str(self) -> &'static str {
        match self {
            Placement::Above => "above",
            Placement::Below => "below",
        }
    }

    /// Reads music21's name for the placement.
    pub fn from_name(name: &str) -> Result<Self> {
        match name {
            "above" => Ok(Placement::Above),
            "below" => Ok(Placement::Below),
            other => Err(Error::Notation(format!("not a valid placement: {other}"))),
        }
    }
}

impl fmt::Display for Placement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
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

    /// Reads a tie from music21's type name, `"start"` through
    /// `"continue-let-ring"`.
    pub fn from_name(name: &str) -> Result<Self> {
        Ok(Self::new(TieType::from_name(name)?))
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

impl Default for Tie {
    /// A starting tie, as music21's `Tie()` is.
    fn default() -> Self {
        Self::new(TieType::Start)
    }
}

impl fmt::Display for Tie {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Tie {}", self.tie_type)
    }
}

impl FromStr for Tie {
    type Err = Error;

    fn from_str(name: &str) -> Result<Self> {
        Self::from_name(name)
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
    /// Every notehead shape, in music21's order.
    pub const ALL: [Notehead; 28] = [
        Notehead::ArrowDown,
        Notehead::ArrowUp,
        Notehead::BackSlashed,
        Notehead::CircleDot,
        Notehead::CircleX,
        Notehead::Circled,
        Notehead::Cluster,
        Notehead::Cross,
        Notehead::Diamond,
        Notehead::Do,
        Notehead::Fa,
        Notehead::FaUp,
        Notehead::InvertedTriangle,
        Notehead::La,
        Notehead::LeftTriangle,
        Notehead::Mi,
        Notehead::NoneShape,
        Notehead::Normal,
        Notehead::Other,
        Notehead::Re,
        Notehead::Rectangle,
        Notehead::Slash,
        Notehead::Slashed,
        Notehead::So,
        Notehead::Square,
        Notehead::Ti,
        Notehead::Triangle,
        Notehead::X,
    ];

    /// music21's name for the shape.
    pub fn as_str(self) -> &'static str {
        match self {
            Notehead::ArrowDown => "arrow down",
            Notehead::ArrowUp => "arrow up",
            Notehead::BackSlashed => "back slashed",
            Notehead::CircleDot => "circle dot",
            Notehead::CircleX => "circle-x",
            Notehead::Circled => "circled",
            Notehead::Cluster => "cluster",
            Notehead::Cross => "cross",
            Notehead::Diamond => "diamond",
            Notehead::Do => "do",
            Notehead::Fa => "fa",
            Notehead::FaUp => "fa up",
            Notehead::InvertedTriangle => "inverted triangle",
            Notehead::La => "la",
            Notehead::LeftTriangle => "left triangle",
            Notehead::Mi => "mi",
            Notehead::NoneShape => "none",
            Notehead::Normal => "normal",
            Notehead::Other => "other",
            Notehead::Re => "re",
            Notehead::Rectangle => "rectangle",
            Notehead::Slash => "slash",
            Notehead::Slashed => "slashed",
            Notehead::So => "so",
            Notehead::Square => "square",
            Notehead::Ti => "ti",
            Notehead::Triangle => "triangle",
            Notehead::X => "x",
        }
    }

    /// Reads music21's name for the shape.
    pub fn from_name(name: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|candidate| candidate.as_str() == name)
            .ok_or_else(|| Error::Notation(format!("not a valid notehead type name: '{name}'")))
    }
}

impl fmt::Display for Notehead {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// How one beam of a note joins its neighbours: music21's `beam.Beam`.
///
/// A beam is a horizontal line joining the flags of consecutive short notes,
/// and each note carries one for every level it is beamed at — an eighth has
/// one, a sixteenth two. Whether the line starts here, carries through, ends
/// here, or is only a stub is rhythmic grouping written down, which is why
/// this lives here beside the ties and the noteheads and not among the
/// things that need a page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BeamType {
    /// The beam begins on this note.
    #[default]
    Start,
    /// The beam carries through this note.
    Continue,
    /// The beam ends on this note.
    Stop,
    /// A stub reaching only part of the way, pointing left or right.
    PartialBeam,
}

impl BeamType {
    /// music21's name for the type.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Continue => "continue",
            Self::Stop => "stop",
            Self::PartialBeam => "partial",
        }
    }
}

impl fmt::Display for BeamType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Which way a partial beam points: music21's `direction`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BeamDirection {
    /// Back towards the note before.
    Left,
    /// On towards the note after.
    Right,
}

impl BeamDirection {
    /// music21's name for the direction.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

impl fmt::Display for BeamDirection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One beam at one level: music21's `beam.Beam`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[must_use]
pub struct Beam {
    /// What the beam does at this note. music21 leaves it unsaid on a beam
    /// that has been counted but not yet decided — which is what `fill`
    /// makes, and what a beam built with no arguments is.
    beam_type: Option<BeamType>,
    direction: Option<BeamDirection>,
    number: Option<u32>,
}

impl Beam {
    /// A beam of the given type, with a direction only a partial one needs.
    pub fn new(beam_type: impl Into<Option<BeamType>>, direction: Option<BeamDirection>) -> Self {
        Self {
            beam_type: beam_type.into(),
            direction,
            number: None,
        }
    }

    /// Whether the beam starts, carries on, ends, or is a stub — and nothing
    /// at all where that has not been decided.
    pub fn beam_type(&self) -> Option<BeamType> {
        self.beam_type
    }

    /// Says what the beam does at this note.
    pub fn set_beam_type(&mut self, beam_type: Option<BeamType>) {
        self.beam_type = beam_type;
    }

    /// Which way a stub points, and nothing for a beam that is not one.
    pub fn direction(&self) -> Option<BeamDirection> {
        self.direction
    }

    /// Puts the beam at a level.
    pub fn set_number(&mut self, number: Option<u32>) {
        self.number = number;
    }
}

impl fmt::Display for Beam {
    /// music21's `_reprInternal`: the level, the type, and the direction of
    /// a stub.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let number = match self.number {
            Some(number) => number.to_string(),
            None => "None".to_string(),
        };
        let beam_type = match self.beam_type {
            Some(beam_type) => beam_type.to_string(),
            None => "None".to_string(),
        };
        match self.direction {
            Some(direction) => write!(f, "{number}/{beam_type}/{direction}"),
            None => write!(f, "{number}/{beam_type}"),
        }
    }
}

/// The beams of one note, one for each level it is beamed at: music21's
/// `beam.Beams`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[must_use]
pub struct Beams {
    beams: Vec<Beam>,
    /// Whether the beam group is drawn fanned out, for an accelerando.
    feathered: bool,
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

impl fmt::Display for Beams {
    /// music21's `_reprInternal`: every beam, slash-separated.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let written: Vec<String> = self
            .beams
            .iter()
            .map(|beam| format!("<music21.beam.Beam {beam}>"))
            .collect();
        f.write_str(&written.join("/"))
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
    /// MusicXML's name for the size: `full`, `cue`, `grace`, `grace-cue` or
    /// `large`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Cue => "cue",
            Self::Grace => "grace",
            Self::GraceCue => "grace-cue",
            Self::Large => "large",
        }
    }

    /// Reads MusicXML's name for a size.
    pub fn from_name(name: &str) -> Option<Self> {
        [
            Self::Full,
            Self::Cue,
            Self::Grace,
            Self::GraceCue,
            Self::Large,
        ]
        .into_iter()
        .find(|size| size.as_str() == name)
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
    /// Every stem direction a note can hold.
    ///
    /// `"none"` is an
    /// input spelling of `"noStem"` that music21's setter rewrites, so no
    /// note ever reads back as `"none"`.
    pub const ALL: [StemDirection; 5] = [
        StemDirection::Double,
        StemDirection::Down,
        StemDirection::NoStem,
        StemDirection::Unspecified,
        StemDirection::Up,
    ];

    /// music21's name for the direction.
    pub fn as_str(self) -> &'static str {
        match self {
            StemDirection::Double => "double",
            StemDirection::Down => "down",
            StemDirection::NoStem => "noStem",
            StemDirection::Unspecified => "unspecified",
            StemDirection::Up => "up",
        }
    }

    /// Reads music21's name for the direction.
    ///
    /// `"none"` reads as [`StemDirection::NoStem`], which is what music21's
    /// setter stores for it.
    pub fn from_name(name: &str) -> Result<Self> {
        if name == "none" {
            return Ok(StemDirection::NoStem);
        }
        Self::ALL
            .into_iter()
            .find(|candidate| candidate.as_str() == name)
            .ok_or_else(|| Error::Notation(format!("not a valid stem direction name: {name}")))
    }
}

impl fmt::Display for StemDirection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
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
    /// Every syllabic position.
    pub const ALL: [Syllabic; 5] = [
        Syllabic::Single,
        Syllabic::Begin,
        Syllabic::Middle,
        Syllabic::End,
        Syllabic::Composite,
    ];

    /// music21's name for the position.
    pub fn as_str(self) -> &'static str {
        match self {
            Syllabic::Single => "single",
            Syllabic::Begin => "begin",
            Syllabic::Middle => "middle",
            Syllabic::End => "end",
            Syllabic::Composite => "composite",
        }
    }

    /// Reads music21's name for the position.
    pub fn from_name(name: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|candidate| candidate.as_str() == name)
            .ok_or_else(|| {
                // music21 quotes the value and lists what it would have
                // taken, `None` included even though it is not a position.
                Error::Notation(format!(
                    "Syllabic value '{name}' is not in note.SYLLABIC_CHOICES, namely: [None, 'begin', 'single', 'end', 'middle', 'composite']"
                ))
            })
    }
}

impl fmt::Display for Syllabic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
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
    /// Whether anything has said where this syllable falls in its word.
    ///
    /// music21 leaves `syllabic` unset on a lyric with nothing sung yet, and
    /// a lyric that says nothing about its place in a word is not the same
    /// as one that says it is a whole word.
    said_syllabic: bool,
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
    /// music21's name for it: `left`, `center`, `right` or `full`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Center => "center",
            Self::Right => "right",
            Self::Full => "full",
        }
    }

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

impl fmt::Display for Justification {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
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
            said_syllabic: false,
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

    /// Sets the verse number, which must be positive as music21 requires.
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
        self.said_syllabic = true;
    }

    /// Names this verse, or clears the name so the number stands in.
    pub fn set_identifier(&mut self, identifier: Option<String>) {
        self.identifier = identifier;
    }
}

impl fmt::Display for Lyric {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text())
    }
}

/// The verses sung on anything that can be sung to — a note, a chord, a
/// rest — and the rules music21 writes once on `GeneralNote` for editing them.
pub(crate) mod verses {}

#[cfg(test)]
#[path = "../tests/notation.rs"]
mod tests;
