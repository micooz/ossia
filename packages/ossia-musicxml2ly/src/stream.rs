//! Ordered events and nested parts, measures and voices of a MusicXML score.

use crate::{
    bar::{Barline, Ending},
    chord::Chord,
    chordsymbol::ChordSymbol,
    clef::Clef,
    defaults::{FloatType, IntegerType},
    duration::Duration,
    dynamics::Dynamic,
    error::Result,
    expressions::{RehearsalMark, TextExpression},
    instrument::Instrument,
    key::{Key, KeySignature},
    metadata::Metadata,
    meter::TimeSignature,
    note::Note,
    percussion::{PercussionChord, Unpitched},
    repeat::RepeatExpression,
    rest::Rest,
    spanner::{PedalObject, Spanner},
    tempo::{MetricModulation, MetronomeMark},
};

/// Which of music21's `Stream` subclasses a stream stands for.
///
/// music21 makes each of these a class of its own; they carry no behaviour
/// that a tag does not, and a tag is what the filters here need.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum StreamKind {
    /// A stream with no particular role: music21's `Stream`.
    #[default]
    Stream,
    /// One independent line inside a measure.
    Voice,
    /// One bar.
    Measure,
    /// One instrument's line through the piece.
    Part,
    /// One staff of a part written on several.
    PartStaff,

    /// A whole piece, holding parts.
    Score,
}

impl StreamKind {
    /// music21's class name for this kind.
    pub fn as_str(self) -> &'static str {
        match self {
            StreamKind::Stream => "Stream",
            StreamKind::Voice => "Voice",
            StreamKind::Measure => "Measure",
            StreamKind::Part => "Part",
            StreamKind::PartStaff => "PartStaff",
            StreamKind::Score => "Score",
        }
    }
}

impl std::fmt::Display for StreamKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A musical object that can live on a timeline.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum StreamElement {
    /// A single pitched note.
    Note(Note),
    /// A chord containing one or more notes.
    Chord(Chord),
    /// A silent rest.
    Rest(Rest),
    /// A stream nested inside this one: a part in a score, a measure in a
    /// part. Boxed, since a stream holds these by value.
    Stream(Box<Stream>),
    /// The clef in force from here on.
    Clef(Clef),
    /// The instrument playing from here on. Boxed: an instrument is large.
    Instrument(Box<Instrument>),
    /// The key signature in force from here on.
    KeySignature(KeySignature),
    /// The key in force from here on: a key signature that also says its
    /// tonic and mode, as music21's `Key` is a `KeySignature`.
    Key(Key),
    /// The metre in force from here on.
    TimeSignature(TimeSignature),
    /// The tempo in force from here on.
    MetronomeMark(MetronomeMark),
    /// Words written over or under the staff.
    TextExpression(TextExpression),
    /// A sign or words saying where to go next, *Fine* or *D.C.*
    RepeatExpression(RepeatExpression),
    /// The dynamic in force from here on.
    Dynamic(Dynamic),
    /// A chord named over the music. It holds for the time it has been
    /// given and takes none until then.
    ChordSymbol(Box<ChordSymbol>),
    /// A stroke with no pitch.
    Unpitched(Unpitched),
    /// Several strokes at once.
    PercussionChord(PercussionChord),
    /// A barline standing inside a measure rather than at either end of it,
    /// where a measure's own barlines are kept.
    Barline(Barline),
    /// A bounce or a gap in the line of a held pedal, joined by the pedal
    /// mark it belongs to.
    PedalObject(PedalObject),
    /// A sustain-pedal boundary at its exact position in the score.
    PedalBoundary(PedalBoundary),
    /// A letter or number marking a place to rehearse from.
    RehearsalMark(RehearsalMark),
    /// A change of tempo written as one note value becoming another. Boxed:
    /// it holds two tempo marks.
    MetricModulation(Box<MetricModulation>),

    /// How the page, a system or a staff is laid out from here on.
    Layout(crate::layout::Layout),
    /// Text standing anywhere on a page. Boxed: it carries its style.
    TextBox(Box<crate::text::TextBox>),
}

/// A sustain pedal pressed or released at a particular position.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PedalBoundary {
    /// Press the sustain pedal.
    Start,
    /// Release the sustain pedal.
    Stop,
}

impl StreamElement {
    /// Returns the assigned duration, if present.
    ///
    /// The marks that only say what is in force from a point — a key, a
    /// metre, a tempo, a dynamic — have none, as they take no time in
    /// music21 either. A chord symbol has one, of no length until it is
    /// given the time it holds.
    pub fn duration(&self) -> Option<&Duration> {
        match self {
            Self::Note(note) => note.duration(),
            Self::Chord(chord) => chord.duration(),
            Self::Unpitched(stroke) => stroke.duration(),
            Self::PercussionChord(chord) => chord.duration(),
            Self::Rest(rest) => Some(rest.duration()),
            Self::ChordSymbol(symbol) => Some(symbol.duration()),
            Self::Stream(_)
            | Self::Clef(_)
            | Self::Instrument(_)
            | Self::KeySignature(_)
            | Self::Key(_)
            | Self::TimeSignature(_)
            | Self::MetronomeMark(_)
            | Self::TextExpression(_)
            | Self::RepeatExpression(_)
            | Self::Dynamic(_)
            | Self::Barline(_)
            | Self::PedalObject(_)
            | Self::PedalBoundary(_)
            | Self::RehearsalMark(_)
            | Self::MetricModulation(_)
            | Self::Layout(_)
            | Self::TextBox(_) => None,
        }
    }

    /// Returns the duration in quarter lengths.
    ///
    /// A nested stream is as long as its own contents; a mark takes no time;
    /// anything else with no duration of its own defaults to a quarter, as
    /// music21's does.
    pub fn quarter_length(&self) -> FloatType {
        match self {
            Self::Stream(stream) => stream.end_offset(),
            Self::Clef(_)
            | Self::Instrument(_)
            | Self::KeySignature(_)
            | Self::Key(_)
            | Self::TimeSignature(_)
            | Self::MetronomeMark(_)
            | Self::TextExpression(_)
            | Self::RepeatExpression(_)
            | Self::Dynamic(_)
            | Self::Barline(_)
            | Self::PedalObject(_)
            | Self::PedalBoundary(_)
            | Self::RehearsalMark(_)
            | Self::MetricModulation(_)
            | Self::Layout(_)
            | Self::TextBox(_) => 0.0,
            _ => self
                .duration()
                .map(Duration::quarter_length)
                .unwrap_or_else(|| Duration::default().quarter_length()),
        }
    }

    /// music21's `classSortOrder`: what comes first among the things standing
    /// at one offset.
    pub(crate) fn class_sort_order(&self) -> i32 {
        match self {
            // music21's `BrailleTranscriptionHelper`.
            Self::TextBox(_) => -31,
            Self::TextExpression(_) | Self::RehearsalMark(_) => -30,
            Self::Instrument(_) => -25,
            Self::Layout(_) => -10,
            Self::Stream(stream) if stream.kind() == StreamKind::Voice => 5,
            Self::Stream(_) => -20,

            Self::Barline(_) => -5,
            Self::Clef(_) => 0,
            Self::MetronomeMark(_) | Self::MetricModulation(_) => 1,
            Self::KeySignature(_) | Self::Key(_) => 2,
            Self::TimeSignature(_) => 4,
            Self::Dynamic(_) => 10,
            // music21's `RomanNumeral` is a `Harmony`, which sorts before
            // the notes standing at the same offset as a chord symbol
            // does; a chord carrying a numeral is one of those.
            Self::ChordSymbol(_) => 19,
            _ => 20,
        }
    }
}

impl From<Barline> for StreamElement {
    fn from(value: Barline) -> Self {
        Self::Barline(value)
    }
}

impl From<PedalObject> for StreamElement {
    fn from(value: PedalObject) -> Self {
        Self::PedalObject(value)
    }
}

impl From<RehearsalMark> for StreamElement {
    fn from(value: RehearsalMark) -> Self {
        Self::RehearsalMark(value)
    }
}

impl From<MetricModulation> for StreamElement {
    fn from(value: MetricModulation) -> Self {
        Self::MetricModulation(Box::new(value))
    }
}

impl From<Note> for StreamElement {
    fn from(value: Note) -> Self {
        Self::Note(value)
    }
}

impl From<Chord> for StreamElement {
    fn from(value: Chord) -> Self {
        Self::Chord(value)
    }
}

impl From<Rest> for StreamElement {
    fn from(value: Rest) -> Self {
        Self::Rest(value)
    }
}

impl From<Stream> for StreamElement {
    fn from(value: Stream) -> Self {
        Self::Stream(Box::new(value))
    }
}

impl From<Clef> for StreamElement {
    fn from(value: Clef) -> Self {
        Self::Clef(value)
    }
}

impl From<Instrument> for StreamElement {
    fn from(value: Instrument) -> Self {
        Self::Instrument(Box::new(value))
    }
}

impl From<Key> for StreamElement {
    fn from(value: Key) -> Self {
        Self::Key(value)
    }
}

impl From<KeySignature> for StreamElement {
    fn from(value: KeySignature) -> Self {
        Self::KeySignature(value)
    }
}

impl From<TimeSignature> for StreamElement {
    fn from(value: TimeSignature) -> Self {
        Self::TimeSignature(value)
    }
}

impl From<Dynamic> for StreamElement {
    fn from(value: Dynamic) -> Self {
        Self::Dynamic(value)
    }
}

impl From<ChordSymbol> for StreamElement {
    fn from(value: ChordSymbol) -> Self {
        Self::ChordSymbol(Box::new(value))
    }
}

impl From<TextExpression> for StreamElement {
    fn from(value: TextExpression) -> Self {
        Self::TextExpression(value)
    }
}

impl From<Unpitched> for StreamElement {
    fn from(value: Unpitched) -> Self {
        Self::Unpitched(value)
    }
}

impl From<PercussionChord> for StreamElement {
    fn from(value: PercussionChord) -> Self {
        Self::PercussionChord(value)
    }
}

impl From<RepeatExpression> for StreamElement {
    fn from(value: RepeatExpression) -> Self {
        Self::RepeatExpression(value)
    }
}

impl From<MetronomeMark> for StreamElement {
    fn from(value: MetronomeMark) -> Self {
        Self::MetronomeMark(value)
    }
}

/// A timestamped stream item.
#[derive(Clone, Debug)]
pub struct StreamEvent {
    offset: FloatType,
    element: StreamElement,
}

impl StreamEvent {
    /// Creates an event at an offset measured in quarter lengths.
    pub fn new(offset: FloatType, element: impl Into<StreamElement>) -> Self {
        Self {
            offset,
            element: element.into(),
        }
    }

    /// Returns the offset in quarter lengths.
    pub fn offset(&self) -> FloatType {
        self.offset
    }

    /// The element itself.
    pub fn element(&self) -> &StreamElement {
        &self.element
    }

    /// The offset just past this element.
    pub fn end_offset(&self) -> FloatType {
        self.offset + self.element.quarter_length()
    }
}

/// An ordered stream of music, which may hold other streams.
#[derive(Clone, Debug, Default)]
#[must_use]
pub struct Stream {
    kind: StreamKind,
    events: Vec<StreamEvent>,
    labels: Labels,
}

/// How a staff group's barlines are drawn: music21's `barTogether`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BarTogether {
    /// Barlines run through every staff of the group.
    Yes,
    /// Each staff is barred on its own.
    No,
    /// Barlines run between the staves but not through them.
    Mensurstrich,
}

/// Parts of a score bracketed together: music21's `layout.StaffGroup`,
/// which holds the parts it spans.
///
/// The parts are named by where they stand among the score's parts, first
/// to last, in the order the group was given them.
#[derive(Clone, Debug, PartialEq)]
pub struct StaffGroup {
    parts: Vec<usize>,
    name: Option<String>,
    abbreviation: Option<String>,
    symbol: Option<String>,
    bar_together: Option<BarTogether>,
    name_hidden: bool,
    /// Where the symbol is drawn and in what colour: music21's `style`.
    pub style: crate::style::TextStyle,
}

impl StaffGroup {
    /// A group of the parts at these positions, barred together and drawn
    /// with no symbol, as music21's starts out.
    pub fn new(parts: Vec<usize>) -> Self {
        Self {
            parts,
            name: None,
            abbreviation: None,
            symbol: None,
            bar_together: Some(BarTogether::Yes),
            name_hidden: false,
            style: crate::style::TextStyle::default(),
        }
    }

    /// The positions of the parts the group spans.
    pub fn parts(&self) -> &[usize] {
        &self.parts
    }

    /// Names the group, or clears the name.
    pub fn set_name(&mut self, name: Option<String>) {
        self.name = name;
    }

    /// Sets the short name, or clears it.
    pub fn set_abbreviation(&mut self, abbreviation: Option<String>) {
        self.abbreviation = abbreviation;
    }

    /// What the group is drawn with: `bracket`, `brace`, `line` or `square`.
    pub fn symbol(&self) -> Option<&str> {
        self.symbol.as_deref()
    }

    /// Sets what the group is drawn with. As in music21, `none` in any case
    /// clears it, and anything but the four symbols is refused.
    pub fn set_symbol(&mut self, symbol: Option<&str>) -> Result<()> {
        self.symbol = match symbol.map(str::to_lowercase) {
            None => None,
            Some(symbol) if symbol == "none" => None,
            Some(symbol) if ["brace", "line", "bracket", "square"].contains(&symbol.as_str()) => {
                Some(symbol)
            }
            Some(symbol) => {
                return Err(crate::error::Error::Value(format!(
                    "the symbol value {symbol} is not acceptable"
                )));
            }
        };
        Ok(())
    }

    /// How the group's barlines are drawn, where that has been said.
    pub fn bar_together(&self) -> Option<BarTogether> {
        self.bar_together
    }

    /// Says how the group's barlines are drawn.
    pub fn set_bar_together(&mut self, bar_together: Option<BarTogether>) {
        self.bar_together = bar_together;
    }

    /// Says whether the name is left unprinted.
    pub fn set_name_hidden(&mut self, hidden: bool) {
        self.name_hidden = hidden;
    }
}

/// What a stream is called and numbered, as distinct from what it holds.
///
/// music21 spreads these over its subclasses: a measure has a number, a part
/// a name. They are kept together here, and a stream of a kind that has no
/// use for one simply leaves it unset.
#[derive(Clone, Debug, Default, PartialEq)]
struct Labels {
    number: IntegerType,
    number_suffix: Option<String>,
    number_hidden: bool,
    id: Option<String>,
    name: Option<String>,
    abbreviation: Option<String>,
    name_hidden: bool,
    abbreviation_hidden: bool,
    /// Boxed: most streams carry none.
    metadata: Option<Box<Metadata>>,
    staff_groups: Vec<StaffGroup>,
    left_barline: Option<Barline>,
    right_barline: Option<Barline>,
    spanners: Vec<Spanner>,
    ending: Option<Ending>,
    padding_left: FloatType,
    padding_right: FloatType,
    /// How wide a measure is drawn: music21's `layoutWidth`.
    layout_width: Option<crate::style::StyleValue>,
    /// music21's `atSoundingPitch`, `None` for its `'unknown'`.
    measure_numbering: Option<String>,
    /// How the stream is drawn as a whole. Boxed: most streams carry none.
    style: Option<Box<crate::style::StreamStyle>>,
}

impl Stream {
    /// Creates an empty stream standing for one of music21's subclasses.
    pub fn with_kind(kind: StreamKind) -> Self {
        Self {
            kind,
            ..Self::default()
        }
    }

    /// A measure's number: music21's `Measure.number`, which is nought until
    /// something numbers it.
    pub fn number(&self) -> IntegerType {
        self.labels.number
    }

    /// Numbers the measure.
    pub fn set_number(&mut self, number: IntegerType) {
        self.labels.number = number;
    }

    /// Sets what follows the number, or clears it.
    pub fn set_number_suffix(&mut self, suffix: Option<String>) {
        self.labels.number_suffix = suffix;
    }

    /// Says whether the measure's number is left unshown.
    pub fn set_number_hidden(&mut self, hidden: bool) {
        self.labels.number_hidden = hidden;
    }

    /// Says how wide the measure is drawn.
    pub fn set_layout_width(&mut self, width: Option<crate::style::StyleValue>) {
        self.labels.layout_width = width;
    }

    /// Says which measures' numbers are shown from this measure on.
    pub fn set_measure_numbering(&mut self, numbering: Option<String>) {
        self.labels.measure_numbering = numbering;
    }

    /// The name the stream is known by, as a part's `P1`: music21's `id`
    /// where one was given rather than taken from a memory address.
    pub fn id(&self) -> Option<&str> {
        self.labels.id.as_deref()
    }

    /// Sets the stream's id, or clears it.
    pub fn set_id(&mut self, id: Option<String>) {
        self.labels.id = id;
    }

    /// A part's name, as printed beside its first system: music21's
    /// `partName`.
    pub fn name(&self) -> Option<&str> {
        self.labels.name.as_deref()
    }

    /// Names the part, or clears the name.
    pub fn set_name(&mut self, name: Option<String>) {
        self.labels.name = name;
    }

    /// Sets the part's short name, or clears it.
    pub fn set_abbreviation(&mut self, abbreviation: Option<String>) {
        self.labels.abbreviation = abbreviation;
    }

    /// Says whether the part's name is left unprinted.
    pub fn set_name_hidden(&mut self, hidden: bool) {
        self.labels.name_hidden = hidden;
    }

    /// Says whether the part's short name is left unprinted.
    pub fn set_abbreviation_hidden(&mut self, hidden: bool) {
        self.labels.abbreviation_hidden = hidden;
    }

    /// The title, composer and the rest a score carries: music21's
    /// `metadata`.
    pub fn metadata(&self) -> Option<&Metadata> {
        self.labels.metadata.as_deref()
    }

    /// Sets the metadata, or clears it.
    pub fn set_metadata(&mut self, metadata: Option<Metadata>) {
        self.labels.metadata = metadata.map(Box::new);
    }

    /// Sets how the stream is drawn as a whole, or clears it.
    pub fn set_stream_style(&mut self, style: Option<crate::style::StreamStyle>) {
        self.labels.style = style.map(Box::new);
    }

    /// The groups a score brackets its parts in, in the order they were
    /// added.
    pub fn staff_groups(&self) -> &[StaffGroup] {
        &self.labels.staff_groups
    }

    /// Brackets some of the score's parts together.
    pub fn add_staff_group(&mut self, group: StaffGroup) {
        self.labels.staff_groups.push(group);
    }

    /// The barline a measure starts with, where it is not an ordinary one:
    /// music21's `leftBarline`.
    pub fn left_barline(&self) -> Option<&Barline> {
        self.labels.left_barline.as_ref()
    }

    /// Sets the barline a measure starts with, or clears it.
    pub fn set_left_barline(&mut self, barline: Option<Barline>) {
        self.labels.left_barline = barline;
    }

    /// The barline a measure ends with, where it is not an ordinary one:
    /// music21's `rightBarline`.
    pub fn right_barline(&self) -> Option<&Barline> {
        self.labels.right_barline.as_ref()
    }

    /// Sets the barline a measure ends with, or clears it.
    pub fn set_right_barline(&mut self, barline: Option<Barline>) {
        self.labels.right_barline = barline;
    }

    /// How much of a measure's bar goes unfilled before its first note, as
    /// a pickup leaves the start of its bar: music21's `paddingLeft`.
    pub fn padding_left(&self) -> FloatType {
        self.labels.padding_left
    }

    /// Says how much of the bar goes unfilled before the first note.
    pub fn set_padding_left(&mut self, padding: FloatType) {
        self.labels.padding_left = padding;
    }

    /// Says how much of the bar goes unfilled after the last note.
    pub fn set_padding_right(&mut self, padding: FloatType) {
        self.labels.padding_right = padding;
    }

    /// The alternative ending a measure is part of, where it is in one.
    pub fn ending(&self) -> Option<&Ending> {
        self.labels.ending.as_ref()
    }

    /// Puts the measure in an alternative ending, or takes it out.
    pub fn set_ending(&mut self, ending: Option<Ending>) {
        self.labels.ending = ending;
    }

    /// The slurs and other spanners this stream holds, each naming what it
    /// joins by position in this stream's [`Stream::leaves`].
    pub fn spanners(&self) -> &[Spanner] {
        &self.labels.spanners
    }

    /// Adds a spanner, naming what it joins by position in this stream's
    /// [`Stream::leaves`].
    pub fn add_spanner(&mut self, spanner: Spanner) {
        self.labels.spanners.push(spanner);
    }

    /// Which of music21's `Stream` subclasses this stands for.
    pub fn kind(&self) -> StreamKind {
        self.kind
    }

    /// Sets which subclass this stands for.
    pub fn set_kind(&mut self, kind: StreamKind) {
        self.kind = kind;
    }

    /// Creates a stream from events, sorted by offset, those at one offset
    /// kept in the order given: a caller that knows music21's order, its
    /// priorities among it, hands it in here, where [`Stream::insert`]
    /// sorts them by class.
    pub fn from_events(events: impl IntoIterator<Item = StreamEvent>) -> Self {
        let mut stream = Self {
            events: events.into_iter().collect(),
            ..Self::default()
        };
        stream.sort_events();
        stream
    }

    /// Inserts an element at a quarter-length offset.
    pub fn insert(&mut self, offset: FloatType, element: impl Into<StreamElement>) {
        self.insert_sorted(vec![StreamEvent::new(offset, element)]);
    }

    /// The events in offset order.
    pub fn events(&self) -> &[StreamEvent] {
        &self.events
    }

    /// Every element at its offset from this stream's start, nested streams
    /// themselves included: music21's `recurse`.
    pub fn recurse(&self) -> Vec<(FloatType, &StreamElement)> {
        let mut out = Vec::new();
        self.recurse_into(0.0, &mut out);
        out
    }

    fn recurse_into<'a>(&'a self, base: FloatType, out: &mut Vec<(FloatType, &'a StreamElement)>) {
        for event in &self.events {
            // Summed as music21 sums them, snapped by `opFrac`, so three
            // triplets end on the beat however deep they sit.
            let offset = crate::makenotation::op_frac(base + event.offset);
            out.push((offset, &event.element));
            if let StreamElement::Stream(stream) = &event.element {
                stream.recurse_into(offset, out);
            }
        }
    }

    /// Flatten nested streams in event order, with offsets relative to this stream.
    /// Spanner endpoints refer to indices in this list.
    pub fn leaves(&self) -> Vec<(FloatType, &StreamElement)> {
        self.leaves_under_top()
            .into_iter()
            .map(|(_, offset, element)| (offset, element))
            .collect()
    }

    /// [`Stream::leaves`], each with the index of the event of this stream it
    /// came out of: itself for an element held directly, the nested stream
    /// holding it otherwise.
    pub(crate) fn leaves_under_top(&self) -> Vec<(usize, FloatType, &StreamElement)> {
        let mut out = Vec::new();
        for (top, event) in self.events.iter().enumerate() {
            match &event.element {
                StreamElement::Stream(stream) => {
                    let mut inner = Vec::new();
                    stream.leaves_into(event.offset, &mut inner);
                    out.extend(
                        inner
                            .into_iter()
                            .map(|(offset, element)| (top, offset, element)),
                    );
                }
                element => out.push((top, event.offset, element)),
            }
        }
        out
    }

    fn leaves_into<'a>(&'a self, base: FloatType, out: &mut Vec<(FloatType, &'a StreamElement)>) {
        for event in &self.events {
            // Summed as music21 sums them, snapped by `opFrac`, so three
            // triplets end on the beat however deep they sit.
            let offset = crate::makenotation::op_frac(base + event.offset);
            match &event.element {
                StreamElement::Stream(stream) => stream.leaves_into(offset, out),
                element => out.push((offset, element)),
            }
        }
    }

    /// Adds events to this stream's own and puts them all in the order
    /// music21 sorts a stream in, an added event after one already here that
    /// sorts alike. Every spanner of this stream is moved to where what it
    /// names now stands. The answer is where each leaf went, by old
    /// position.
    pub(crate) fn insert_sorted(&mut self, added: Vec<StreamEvent>) -> Vec<Option<usize>> {
        // Each event held here with where its leaves started; nothing for
        // one added.
        let mut first = 0;
        let mut held: Vec<(StreamEvent, Option<usize>)> = Vec::new();
        for event in std::mem::take(&mut self.events) {
            let count = leaf_count(&event.element);
            held.push((event, Some(first)));
            first += count;
        }
        held.extend(added.into_iter().map(|event| (event, None)));
        held.sort_by(|left, right| crate::makenotation::event_order(&left.0, &right.0));
        let mut moved: Vec<Option<usize>> = vec![None; first];
        let mut placed = 0;
        for (event, start) in &held {
            let count = leaf_count(&event.element);
            if let Some(start) = start {
                for offset in 0..count {
                    moved[start + offset] = Some(placed + offset);
                }
            }
            placed += count;
        }
        self.events = held.into_iter().map(|(event, _)| event).collect();
        for spanner in &mut self.labels.spanners {
            spanner.move_places(&moved);
        }
        moved
    }

    /// Returns the maximum event end offset, a nested stream's own length
    /// included, snapped to the fraction it stands for: music21's
    /// `highestTime`.
    pub fn end_offset(&self) -> FloatType {
        crate::makenotation::op_frac(
            self.events
                .iter()
                .map(StreamEvent::end_offset)
                .fold(0.0, FloatType::max),
        )
    }

    /// Puts the events in offset order, keeping the order they were given
    /// in at one offset: how [`Stream::from_events`] takes an order from a
    /// caller that knows more of it than the crate does, music21's
    /// priorities among them.
    fn sort_events(&mut self) {
        self.events.sort_by(|left, right| {
            left.offset
                .partial_cmp(&right.offset)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }
}

/// How many leaves an element is: those of a nested stream, or itself.
fn leaf_count(element: &StreamElement) -> usize {
    match element {
        StreamElement::Stream(inner) => inner.leaves().len(),
        _ => 1,
    }
}

impl<'a> IntoIterator for &'a Stream {
    type Item = &'a StreamEvent;
    type IntoIter = std::slice::Iter<'a, StreamEvent>;

    fn into_iter(self) -> Self::IntoIter {
        self.events.iter()
    }
}

#[cfg(test)]
#[path = "../tests/stream.rs"]
mod tests;
