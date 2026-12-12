//! Spanners: marks that join several notes, music21's `spanner` module.
//!
//! music21 keeps a spanner as an object holding the very notes it joins. A
//! stream here owns what it holds, so a spanner names its notes by where they
//! stand instead: by their positions in [`Stream::leaves`] of the stream the
//! spanner belongs to, first to last.
//!
//! [`Stream::leaves`]: crate::stream::Stream::leaves

use crate::defaults::FloatType;
use crate::display::Drawn;
use crate::notation::Placement;

/// Which of music21's spanner classes a spanner is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SpannerKind {
    /// A curve joining notes played in one breath or bow: music21's `Slur`.
    Slur,
    /// A hairpin opening out, growing louder: music21's `Crescendo`.
    Crescendo,
    /// A hairpin closing, growing softer: music21's `Diminuendo`.
    Diminuendo,
    /// An octave line, `8va` or `15mb`: music21's `Ottava`.
    Ottava,
    /// A bracket or line over notes, as a *ligatura* or a passage to be
    /// played together: music21's `Line`.
    Line,
    /// How long a pedal is held: music21's `PedalMark`.
    PedalMark,
    /// The wavy line carrying a trill on past its note: music21's
    /// `TrillExtension`.
    TrillExtension,
    /// One arpeggio across several chords, as across both hands' staves:
    /// music21's `ArpeggioMarkSpanner`.
    ArpeggioMark,
    /// A glissando or a slide from one note to the next: music21's
    /// `Glissando`.
    Glissando,
    /// A tremolo alternating between two notes: music21's `TremoloSpanner`.
    TremoloSpanner,

    /// Rests of several measures drawn as one: music21's
    /// `MultiMeasureRest`.
    MultiMeasureRest,
}

impl SpannerKind {
    /// Whether this is a hairpin: music21's `DynamicWedge`.
    pub fn is_wedge(self) -> bool {
        matches!(self, Self::Crescendo | Self::Diminuendo)
    }
}

/// A mark joining several notes: music21's `Spanner`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use]
pub struct Spanner {
    kind: SpannerKind,
    /// Each element joined, by position, or nothing for one that stands in
    /// no stream at all -- which music21 allows, and still counts.
    spanned: Vec<Option<usize>>,
    slur_pitches: Option<(crate::pitch::Pitch, crate::pitch::Pitch)>,
    placement: Drawn<Option<Placement>>,
    line_type: Drawn<Option<String>>,
    spread: Drawn<Option<FloatType>>,
    shift: Option<OctaveShift>,
    ends: Drawn<LineEnds>,
    pedal: Option<Pedal>,
    arpeggio: crate::expressions::ArpeggioType,
    glissando: Option<Glissando>,
    marks: Option<u8>,
    offset: Drawn<FloatType>,
    multi_rest: Option<MultiRest>,
    /// The number a score tells it from others of its kind by: music21's
    /// `idLocal`, MusicXML's `number`.
    id_local: Drawn<Option<String>>,
    /// Whether the reader that made it saw it to its end: music21's
    /// `completeStatus`, which only some of its readers set.
    complete: Drawn<bool>,
    /// Whether the reader put it in the score itself rather than in the
    /// part holding what it joins, as music21's MEI reader does.
    in_score: Drawn<bool>,
    /// What it joins that no stream holds, each by its place among what it
    /// joins: an ABC slur over a grace note holds the note music21 made
    /// before copying it as a grace.
    unplaced: Drawn<Vec<(usize, crate::stream::StreamElement)>>,
}

/// How a rest of several measures is drawn and counted: music21's
/// `MultiMeasureRest.useSymbols`, `maxSymbols` and `numRests`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MultiRest {
    /// Whether it is drawn with rest symbols, a breve or a long, rather
    /// than a bar with a number over it.
    pub use_symbols: bool,
    /// How many measures at most are drawn with symbols.
    pub max_symbols: u32,
    /// How many measures it is said to last where that is not how many
    /// rests it joins.
    pub count: Option<usize>,
}

impl Default for MultiRest {
    /// music21's defaults: symbols, up to eleven of them.
    fn default() -> Self {
        Self {
            use_symbols: true,
            max_symbols: 11,
            count: None,
        }
    }
}

/// How a glissando is played: music21's `Glissando.slideType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SlideType {
    /// Through every semitone between, which is how music21's starts out.
    #[default]
    Chromatic,
    /// With no steps at all, a slide or a smear.
    Continuous,
}

/// What a glissando says beside the notes it joins: how it is played and
/// the words written along it, music21's `slideType` and `label`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Glissando {
    /// How it is played.
    pub slide_type: SlideType,
    /// The words along the line, *gliss.*, where it has any.
    pub label: Option<String>,
}

/// Which of music21's pedal objects a [`PedalObject`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PedalObjectKind {
    /// The pedal let up and put down again at once: music21's
    /// `PedalBounce`.
    Bounce,
    /// Where the pedal line stops being drawn while the pedalling goes on,
    /// usually beside *simile*: music21's `PedalGapStart`.
    GapStart,
    /// Where the pedal line is drawn again: music21's `PedalGapEnd`.
    GapEnd,
}

/// A moment inside a held pedal -- a bounce, or a gap in its line -- which
/// stands in the stream at its own offset and is joined by the pedal mark
/// it belongs to: music21's `PedalObject`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[must_use]
pub struct PedalObject {
    kind: PedalObjectKind,
    placement: Drawn<Option<Placement>>,
}

impl PedalObject {
    /// A pedal object of a kind.
    pub fn new(kind: PedalObjectKind) -> Self {
        Self {
            kind,
            placement: Drawn(None),
        }
    }

    /// Which kind it is.
    pub fn kind(&self) -> PedalObjectKind {
        self.kind
    }
}

/// How a line's ends are drawn: music21's `startTick`, `endTick`,
/// `startHeight` and `endHeight`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct LineEnds {
    /// The tick at the start.
    pub start: LineEnd,
    /// The tick at the end.
    pub end: LineEnd,
    /// How long the tick at the start is, in tenths of a staff space.
    pub start_height: Option<FloatType>,
    /// How long the tick at the end is, in tenths of a staff space.
    pub end_height: Option<FloatType>,
}

/// The tick at one end of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum LineEnd {
    /// A tick up.
    Up,
    /// A tick down, which is how music21's lines start out.
    #[default]
    Down,
    /// An arrowhead.
    Arrow,
    /// A tick both ways.
    Both,
    /// No tick at all.
    None,
}

impl LineEnd {
    /// Reads music21's name for a tick, whatever its case.
    pub fn from_name(name: &str) -> crate::error::Result<Self> {
        Ok(match name.to_lowercase().as_str() {
            "up" => Self::Up,
            "down" => Self::Down,
            "arrow" => Self::Arrow,
            "both" => Self::Both,
            "none" => Self::None,
            other => {
                return Err(crate::error::Error::Value(format!(
                    "not a valid value: {other}"
                )));
            }
        })
    }
}

/// Which pedal a pedal mark holds down: music21's `PedalType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PedalType {
    /// The sustaining pedal.
    Sustain,
    /// The sostenuto pedal, which holds only the notes already down.
    Sostenuto,
}

/// How a pedal mark is drawn: music21's `PedalForm`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PedalForm {
    /// A bracket under the notes held.
    Line,
    /// *Ped.* where it goes down and a star where it comes up.
    Symbol,

    /// *Ped.* where it goes down and a line from there.
    SymbolLine,
}

/// A pedal mark's pedal and how it is drawn: music21's `pedalType`,
/// `pedalForm` and `abbreviated`, the first two of which a score need not
/// say.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Pedal {
    /// Which pedal is held.
    pub pedal_type: Option<PedalType>,
    /// How the mark is drawn.
    pub form: Option<PedalForm>,
    /// Whether the symbol is shortened, *P.* for *Ped.*
    pub abbreviated: bool,
}

/// How far and which way an octave line moves the notes under it:
/// music21's `Ottava.type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct OctaveShift {
    size: u8,
    up: bool,
    transposing: bool,
}

impl OctaveShift {
    /// A shift by music21's name for it: `8va`, `8vb`, `15ma`, `15mb`,
    /// `22da` or `22db`. `transposing` says whether the notes under it are
    /// written where they sound, as music21's `transposing` says.
    pub fn from_name(name: &str, transposing: bool) -> crate::error::Result<Self> {
        let (size, up) = match name.to_lowercase().as_str() {
            "8va" => (8, true),
            "8vb" => (8, false),
            "15ma" => (15, true),
            "15mb" => (15, false),
            "22da" => (22, true),
            "22db" => (22, false),
            other => {
                return Err(crate::error::Error::Value(format!(
                    "cannot create Ottava of type: {other}"
                )));
            }
        };
        Ok(Self {
            size,
            up,
            transposing,
        })
    }
}

impl Spanner {
    /// A spanner of a kind joining the elements at these positions.
    pub fn new(kind: SpannerKind, spanned: Vec<usize>) -> Self {
        Self::with_unplaced(kind, spanned.into_iter().map(Some).collect())
    }

    /// A spanner of a kind joining elements some of which stand nowhere: a
    /// score read from a file may leave a spanner holding a note no stream
    /// holds. It still counts that note among its own, so the ends and the
    /// length are those of the whole list.
    pub fn with_unplaced(kind: SpannerKind, spanned: Vec<Option<usize>>) -> Self {
        Self {
            kind,
            spanned,
            slur_pitches: None,
            placement: Drawn(None),
            line_type: Drawn(None),
            spread: Drawn(None),
            shift: None,
            ends: Drawn(LineEnds::default()),
            pedal: None,
            arpeggio: crate::expressions::ArpeggioType::Normal,
            glissando: None,
            marks: None,
            offset: Drawn(0.0),
            multi_rest: None,
            id_local: Drawn(None),
            complete: Drawn(false),
            in_score: Drawn(false),
            unplaced: Drawn(Vec::new()),
        }
    }

    pub(crate) fn slur_pitches(&self) -> Option<&(crate::pitch::Pitch, crate::pitch::Pitch)> {
        self.slur_pitches.as_ref()
    }

    pub(crate) fn set_slur_pitches(
        &mut self,
        pitches: Option<(crate::pitch::Pitch, crate::pitch::Pitch)>,
    ) {
        self.slur_pitches = pitches;
    }

    /// Says how a rest of several measures is drawn and counted.
    pub fn set_multi_rest(&mut self, multi_rest: Option<MultiRest>) {
        self.multi_rest = multi_rest;
    }

    /// Says how a glissando is played and what is written along it.
    pub fn set_glissando_details(&mut self, glissando: Option<Glissando>) {
        self.glissando = glissando;
    }

    /// Says how many strokes a tremolo between notes is written with.
    ///
    /// # Errors
    ///
    /// More than eight, as music21's `TremoloException`.
    pub fn set_number_of_marks(&mut self, marks: Option<u8>) -> crate::error::Result<()> {
        if marks.is_some_and(|marks| marks > 8) {
            return Err(crate::error::Error::Value(
                "Number of marks must be a number from 0 to 8".to_string(),
            ));
        }
        self.marks = marks;
        Ok(())
    }

    /// Says which way an arpeggio across several chords is spread.
    pub fn set_arpeggio(&mut self, arpeggio: crate::expressions::ArpeggioType) {
        self.arpeggio = arpeggio;
    }

    /// A line over the elements at these positions, solid with a tick down
    /// at each end, as music21's starts out.
    pub fn line(spanned: Vec<usize>) -> Self {
        let mut line = Self::new(SpannerKind::Line, spanned);
        line.line_type = Drawn(Some("solid".to_string()));
        line
    }

    /// Says how a line's ends are drawn.
    pub fn set_ends(&mut self, ends: LineEnds) {
        self.ends.0 = ends;
    }

    /// Which pedal a pedal mark holds and how it is drawn.
    pub fn pedal(&self) -> Option<Pedal> {
        self.pedal
    }

    /// Says which pedal a pedal mark holds and how it is drawn.
    pub fn set_pedal(&mut self, pedal: Option<Pedal>) {
        self.pedal = pedal;
    }

    /// Says how far and which way an octave line moves its notes.
    pub fn set_shift(&mut self, shift: Option<OctaveShift>) {
        self.shift = shift;
    }

    /// A hairpin over the elements at these positions, drawn below them and
    /// opening fifteen tenths wide, as music21's starts out.
    pub fn wedge(kind: SpannerKind, spanned: Vec<usize>) -> Self {
        let mut wedge = Self::new(kind, spanned);
        wedge.placement = Drawn(Some(Placement::Below));
        wedge.spread = Drawn(Some(15.0));
        wedge
    }

    /// How wide a hairpin opens, in tenths of a staff space: music21's
    /// `spread`.
    pub fn spread(&self) -> Option<FloatType> {
        self.spread.0
    }

    /// Says how wide a hairpin opens.
    pub fn set_spread(&mut self, spread: Option<FloatType>) {
        self.spread.0 = spread;
    }

    /// Which kind of spanner this is.
    pub fn kind(&self) -> SpannerKind {
        self.kind
    }

    /// The positions of the elements it joins, first to last, nothing for
    /// one that stands in no stream.
    pub fn spanned(&self) -> &[Option<usize>] {
        &self.spanned
    }

    /// Moves each place it names to where `moved` says that element now
    /// stands, indexed by the old place: nothing for one no longer held.
    pub(crate) fn move_places(&mut self, moved: &[Option<usize>]) {
        for place in &mut self.spanned {
            *place = place.and_then(|old| moved.get(old).copied().flatten());
        }
    }

    /// Which side of the notes it is drawn on, where the score says.
    pub fn placement(&self) -> Option<Placement> {
        self.placement.0
    }

    /// Says which side of the notes it is drawn on.
    pub fn set_placement(&mut self, placement: Option<Placement>) {
        self.placement.0 = placement;
    }

    /// Sets the number it is told apart by, or clears it.
    pub fn set_id_local(&mut self, id_local: Option<String>) {
        self.id_local.0 = id_local;
    }

    /// Says whether it was seen to its end.
    pub fn set_complete(&mut self, complete: bool) {
        self.complete.0 = complete;
    }

    /// How its line is drawn where that is not solid, `dashed` or `dotted`:
    /// music21's `style.lineType`.
    pub fn line_type(&self) -> Option<&str> {
        self.line_type.0.as_deref()
    }

    /// Says how its line is drawn.
    pub fn set_line_type(&mut self, line_type: Option<String>) {
        self.line_type.0 = line_type;
    }
}

#[cfg(test)]
#[path = "../tests/spanner.rs"]
mod tests;
