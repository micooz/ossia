use std::convert::Infallible;

use thiserror::Error as ThisError;

/// Result type returned by fallible `music21-rs` operations.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Error variants produced by the crate's theory helpers.
#[derive(Clone, Debug, Eq, PartialEq, ThisError)]
#[non_exhaustive]
pub enum Error {
    /// Error associated with chord construction or analysis.
    #[error("Chord error: {0}")]
    Chord(String),
    /// Error associated with pitch construction, spelling or conversion.
    #[error("Pitch error: {0}")]
    Pitch(String),
    /// Error associated with accidental parsing or conversion.
    #[error("Accidental error: {0}")]
    Accidental(String),

    /// Error associated with interval construction or conversion.
    #[error("Interval error: {0}")]
    Interval(String),
    /// Error associated with step-name parsing or conversion.
    #[error("StepName error: {0}")]
    StepName(String),
    /// Error associated with analysis helpers.
    #[error("Analysis error: {0}")]
    Analysis(String),
    /// Error associated with time-signature parsing or beat lookup.
    #[error("Meter error: {0}")]
    Meter(String),

    /// Error associated with duration values.
    #[error("Duration error: {0}")]
    Duration(String),
    /// Error associated with keys and key signatures.
    #[error("Key error: {0}")]
    Key(String),

    /// Error associated with instruments and the names scores give them.
    #[error("Instrument error: {0}")]
    Instrument(String),

    /// A document that is not well-formed XML.
    #[error("XML error: {0}")]
    Xml(Box<FormatError>),

    /// Error associated with ornaments and other expressions.
    #[error("Expression error: {0}")]
    Expression(String),
    /// Error associated with clefs.
    #[error("Clef error: {0}")]
    Clef(String),

    /// Error associated with ties, noteheads, stems and lyrics.
    #[error("Notation error: {0}")]
    Notation(String),
    /// Error associated with note volumes.
    #[error("Volume error: {0}")]
    Volume(String),

    /// Text that cannot be worked on as asked: an article looked for in a
    /// language music21 knows none of.
    #[error("Text error: {0}")]
    Text(String),

    /// A MusicXML document that cannot be read, or a score that cannot be
    /// written as one.
    #[error("MusicXML export error: {0}")]
    MusicXml(Box<FormatError>),
    /// A value the caller gave that nothing musical could be read from.
    ///
    /// music21 keeps this apart from its own exceptions — an octave written
    /// before a pitch name, or a name that is not a string at all, is a
    /// `ValueError` there and not a `PitchException` — and callers catch the
    /// two separately, so the crate keeps them apart too.
    #[error("Value error: {0}")]
    Value(String),
    /// An error with the part and measure where it occurred.
    #[error("{0}")]
    Placed(Box<PlacedError>),
}

/// An error that is no format's own, and where in its document a reader
/// met it.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct PlacedError {
    /// What went wrong.
    pub error: Error,
    /// Where.
    pub position: Position,
}

impl std::fmt::Display for PlacedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.error.fmt(f)
    }
}

/// A document of one format that cannot be read or written: what kind of
/// trouble it is, where the reader stood, and the reader's own words.
///
/// Its `Display` is the message alone; the [`Error`] variant holding it
/// names the format, and holds it boxed, so that the crate's every
/// `Result` is no wider for it.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct FormatError {
    /// What kind of trouble it is.
    pub kind: FormatErrorKind,
    /// Where in the document the reader was, where it knows.
    pub position: Option<Position>,
    /// What the reader or writer says went wrong.
    pub message: String,
}

impl FormatError {
    /// An error of `kind` saying `message`, at no position yet.
    pub fn new(kind: FormatErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            position: None,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for FormatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

/// What kind of trouble a [`FormatError`] is.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[non_exhaustive]
pub enum FormatErrorKind {
    /// The document breaks its format's syntax: XML that is not
    /// well-formed, a token or a number that cannot be read, a file that
    /// ends early.
    Malformed,
    /// The document reads, but says something that cannot be: a value out
    /// of range, a reference to nothing, two things that contradict.
    Invalid,
    /// Something the reader or the writer does not handle, or that the
    /// format has no way to say.
    Unsupported,
    /// Past a limit the crate sets on what it reads, so that a hostile
    /// file cannot exhaust memory or time: elements nested past
    /// `MAX_DEPTH`, more than `MAX_MEASURES` measures, more than sixteen
    /// dots.
    TooLarge,
}

/// Where in a document a reader was when it stopped: whichever of these
/// the reader knows. Lines and columns count from one, a column in
/// characters.
#[derive(Clone, Debug, Default, Eq, PartialEq, Hash)]
#[non_exhaustive]
pub struct Position {
    /// The line of the document.
    pub line: Option<usize>,
    /// The column of that line.
    pub column: Option<usize>,
    /// The measure, by the number the document gives it: MusicXML's are
    /// text, `"12"` or `"X1"`.
    pub measure: Option<String>,
    /// The part, by the id the document gives it.
    pub part: Option<String>,
}

impl Position {
    /// A line of the document.
    pub fn line(line: usize) -> Self {
        Self {
            line: Some(line),
            ..Self::default()
        }
    }

    /// A measure, by the number the document gives it.
    pub fn measure(number: impl Into<String>) -> Self {
        Self {
            measure: Some(number.into()),
            ..Self::default()
        }
    }

    /// The same position, at a column of its line.
    #[must_use]
    pub fn with_column(mut self, column: usize) -> Self {
        self.column = Some(column);
        self
    }

    /// The same position, in a part.
    #[must_use]
    pub fn in_part(mut self, part: impl Into<String>) -> Self {
        self.part = Some(part.into());
        self
    }

    /// Fills what this position does not say from `outer`, which a reader
    /// knew further out: a part around a measure.
    fn fill_from(&mut self, outer: Position) {
        self.line = self.line.or(outer.line);
        self.column = self.column.or(outer.column);
        self.measure = self.measure.take().or(outer.measure);
        self.part = self.part.take().or(outer.part);
    }
}

impl std::fmt::Display for Position {
    /// `line 3, column 7`, `part P1, measure 12`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut said = Vec::new();
        if let Some(part) = &self.part {
            said.push(format!("part {part}"));
        }
        if let Some(measure) = &self.measure {
            said.push(format!("measure {measure}"));
        }
        if let Some(line) = self.line {
            said.push(format!("line {line}"));
        }
        if let Some(column) = self.column {
            said.push(format!("column {column}"));
        }
        f.write_str(&said.join(", "))
    }
}

impl Error {
    pub fn xml(message: impl Into<String>) -> Self {
        Self::Xml(Box::new(FormatError::new(
            FormatErrorKind::Invalid,
            message,
        )))
    }
    pub fn music_xml(message: impl Into<String>) -> Self {
        Self::MusicXml(Box::new(FormatError::new(
            FormatErrorKind::Invalid,
            message,
        )))
    }
    fn format_error_mut(&mut self) -> Option<&mut FormatError> {
        match self {
            Self::Xml(error) | Self::MusicXml(error) => Some(error.as_mut()),
            _ => None,
        }
    }

    /// Where this error says it is, to change.
    fn position_mut(&mut self) -> Option<&mut Position> {
        if let Self::Placed(placed) = self {
            return Some(&mut placed.position);
        }
        self.format_error_mut()?.position.as_mut()
    }

    /// The same error, of `kind` where it is a format's.
    #[must_use]
    pub(crate) fn of_kind(mut self, kind: FormatErrorKind) -> Self {
        if let Some(error) = self.format_error_mut() {
            error.kind = kind;
        }
        self
    }

    /// The same error, placed at what `position` says where it does not
    /// already say it: a reader's loop over measures places what
    /// went wrong inside one. An error that is no format's own is held in
    /// [`Error::Placed`].
    #[must_use]
    pub(crate) fn placed(mut self, position: impl FnOnce() -> Position) -> Self {
        if let Some(known) = self.position_mut() {
            known.fill_from(position());
            return self;
        }
        if let Some(error) = self.format_error_mut() {
            error.position = Some(position());
            return self;
        }
        Self::Placed(Box::new(PlacedError {
            error: self,
            position: position(),
        }))
    }
}

impl From<Infallible> for Error {
    fn from(value: Infallible) -> Self {
        match value {}
    }
}
