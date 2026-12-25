//! Read MusicXML events with their offsets, voices and staff assignments.
//! Preserve their source order while building measures and splitting multi-staff parts.

mod note_lines;
mod ottava;
mod unpitched;
mod voices;
mod wedge;

use crate::articulations::{Articulation, ArticulationKind, Finger};
use crate::bar::{Barline, BarlineType, Ending, RepeatDirection};
use crate::chord::Chord;
use crate::chordsymbol::{ChordStepModification, ChordSymbol};
use crate::clef::Clef;
use crate::common::numbertools::DENOM_LIMIT;
use crate::defaults::{FloatType, IntegerType};
use crate::duration::{
    Duration, DurationType, Grace, Tuplet, TupletBracket, TupletShow, TupletType,
};
use crate::dynamics::Dynamic;
use crate::error::{Error, FormatErrorKind, Position, Result};
use crate::expressions::{
    ArpeggioType, Expression, Fermata, FermataType, Ornament, OrnamentDelay, OrnamentKind,
    RehearsalMark, TextExpression,
};
use crate::instrument::Instrument;
use crate::interval::Interval;
use crate::key::KeySignature;
use crate::layout::{
    Layout, PageLayout, ScoreLayout, StaffLayout, StaffType, SystemLayout, Tenths,
};
use crate::metadata::{Metadata, MetadataValue};
use crate::meter::TimeSignature;
use crate::notation::{
    Beam, Beams, Justification, Lyric, NoteSize, Notehead, Placement, StemDirection, Syllabic, Tie,
    TieStyle, TieType,
};
use crate::note::Note;
use crate::percussion::{PercussionChord, PercussionNote, Unpitched};
use crate::pitch::{Accidental, Pitch};
use crate::repeat::{RepeatExpression, RepeatExpressionKind};
use crate::rest::Rest;
use crate::spanner::{
    Glissando, Hairpin, LineEnd, LineEnds, MultiRest, NoteLine, OctaveShift, Pedal, PedalForm,
    PedalObject, PedalObjectKind, PedalType, SlideType, Spanner, SpannerKind,
};
use crate::stream::{
    BarTogether, PedalBoundary, StaffGroup, Stream, StreamElement, StreamEvent, StreamKind,
};
use crate::style::{StyleValue, TextStyle};
use crate::tempo::{MetricModulation, MetronomeMark};
use crate::text::TextBox;
use crate::volume::Volume;
use crate::xml::Xml;

/// What may be drawn round a mark: music21's `style.Enclosure`.
const ENCLOSURES: [&str; 15] = [
    "rectangle",
    "square",
    "oval",
    "circle",
    "bracket",
    "triangle",
    "diamond",
    "pentagon",
    "hexagon",
    "heptagon",
    "octagon",
    "nonagon",
    "decagon",
    "inverted-bracket",
    "none",
];

/// The staff an element is written on where nothing says: music21's
/// `NO_STAFF_ASSIGNED`.
const NO_STAFF: i32 = 0;

fn import_error(message: impl Into<String>) -> Error {
    Error::music_xml(message.into())
}

/// Reads MusicXML with engraving details retained for LilyPond conversion.
pub fn read_score(document: &str) -> Result<(Stream, Vec<crate::Diagnostic>)> {
    let root = Xml::parse(document)?;
    if root.tag != "score-partwise" {
        return Err(import_error(format!(
            "only a score-partwise document can be read, not <{}>",
            root.tag
        ))
        .of_kind(FormatErrorKind::Unsupported));
    }
    let mut importer = Importer::default();
    let score = importer.score(&root)?;
    Ok((score, importer.diagnostics))
}

// ------------------------------------------------------------------ numbers

/// A number snapped to the nearest fraction music21 would hold it as:
/// `opFrac`, which keeps a float whose denominator is a small power of two
/// and otherwise takes the closest fraction with a denominator up to 65535.
fn op_frac(value: FloatType) -> FloatType {
    if (value * 32768.0).fract() == 0.0 {
        return value;
    }
    let negative = value < 0.0;
    let target = value.abs();
    // Continued fractions, stopping at the last convergent under the limit.
    let (mut p0, mut q0, mut p1, mut q1) = (0i64, 1i64, 1i64, 0i64);
    let mut x = target;
    let (mut best_p, mut best_q) = (target.round() as i64, 1i64);
    for _ in 0..40 {
        let a = x.floor();
        let (p2, q2) = (a as i64 * p1 + p0, a as i64 * q1 + q0);
        if q2 > 65535 {
            // The best semiconvergent under the limit, as Python's
            // `limit_denominator` takes it.
            let k = (65535 - q0) / q1.max(1);
            let (sp, sq) = (p0 + k * p1, q0 + k * q1);
            let semi = (sp as FloatType / sq as FloatType - target).abs();
            let conv = (p1 as FloatType / q1 as FloatType - target).abs();
            (best_p, best_q) = if semi < conv { (sp, sq) } else { (p1, q1) };
            break;
        }
        (p0, q0, p1, q1) = (p1, q1, p2, q2);
        (best_p, best_q) = (p1, q1);
        let rest = x - a;
        if rest.abs() < 1e-12 {
            break;
        }
        x = 1.0 / rest;
    }
    let snapped = best_p as FloatType / best_q as FloatType;
    if negative { -snapped } else { snapped }
}

/// music21's `setSoundTempo`: the quarters a minute a `<sound>`'s `tempo`
/// attribute plays at, or `None` for one that is nought or no number,
/// which sets no tempo.
pub fn sound_tempo(tempo: &str) -> Option<FloatType> {
    parse_float(tempo).filter(|qpm| *qpm != 0.0)
}

fn parse_float(text: &str) -> Option<FloatType> {
    text.trim().parse::<FloatType>().ok()
}

fn parse_int(text: &str) -> Option<IntegerType> {
    let text = text.trim();
    text.parse::<IntegerType>().ok().or_else(|| {
        // Python's `int(float_text)` is not accepted by music21 either, but
        // a whole number written with a point is common in the wild.
        text.parse::<FloatType>()
            .ok()
            .filter(|value| value.fract() == 0.0)
            .map(|value| value as IntegerType)
    })
}

/// How many strokes a `<tremolo>` says, three where it says nothing a
/// number can be read from: music21's `xmlToTremolo`.
fn tremolo_marks(mark: &Xml) -> Result<u8> {
    let marks = parse_int(mark.stripped()).unwrap_or(3);
    u8::try_from(marks)
        .ok()
        .filter(|marks| *marks <= 8)
        .ok_or_else(|| import_error("Number of marks must be a number from 0 to 8"))
}

fn yes(value: Option<&str>) -> bool {
    value == Some("yes")
}

fn rgb(color: &str) -> Option<u32> {
    let digits = color.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(digits, 16).ok()
}

fn placement_of(element: &Xml) -> Option<Placement> {
    element.get("placement").and_then(Placement::from_name)
}

/// music21's `musicXMLTypeToType`.
fn duration_type(name: &str) -> Result<DurationType> {
    let name = match name {
        "long" => "longa",
        "32th" => "32nd",
        other => other,
    };
    DurationType::from_name(name)
        .ok_or_else(|| import_error(format!("found unknown MusicXML type: {name}")))
}

// ------------------------------------------------------------ what is read

/// One element of a measure as it was read.
#[derive(Clone, Debug)]
struct Item {
    offset: FloatType,
    /// The order it was put into its stream, which settles the order of
    /// two elements music21 sorts alike.
    seq: usize,
    staff: i32,
    /// What spanners know it by; nothing for a copy.
    uid: Option<usize>,
    element: StreamElement,
}

impl Item {
    /// music21's `classSortOrder`.
    fn order(&self) -> i32 {
        self.element.class_sort_order()
    }

    fn is_grace(&self) -> bool {
        self.element.duration().is_some_and(Duration::is_grace)
    }

    /// Whether it lasts, as a note, chord or rest does: music21's
    /// `GeneralNote` that is not a chord symbol.
    fn is_note_or_rest(&self) -> bool {
        matches!(
            self.element,
            StreamElement::Note(_)
                | StreamElement::Chord(_)
                | StreamElement::Rest(_)
                | StreamElement::Unpitched(_)
                | StreamElement::PercussionChord(_)
        )
    }
}

/// Elements in the order music21 sorts a stream into: by offset, then by
/// class, grace notes ahead of the note they lean on, then as inserted.
fn sorted(mut items: Vec<Item>) -> Vec<Item> {
    items.sort_by(|left, right| {
        left.offset
            .total_cmp(&right.offset)
            .then(left.order().cmp(&right.order()))
            .then(right.is_grace().cmp(&left.is_grace()))
            .then(left.seq.cmp(&right.seq))
    });
    items
}

#[derive(Clone, Debug, Default)]
struct VoiceIr {
    id: String,
    items: Vec<Item>,
}

#[derive(Clone, Debug, Default)]
struct MeasureIr {
    offset: FloatType,
    number: IntegerType,
    suffix: Option<String>,
    hidden: bool,
    left: Option<Barline>,
    right: Option<Barline>,
    ending: Option<Ending>,
    padding_left: FloatType,
    padding_right: FloatType,
    width: Option<StyleValue>,
    measure_numbering: Option<String>,
    items: Vec<Item>,
    voices: Vec<VoiceIr>,
    staff_duration: FloatType,
    fine_divisions: Option<i64>,
    display_staves: std::collections::HashMap<usize, String>,
    receives_cross_staff_notes: bool,
}

impl MeasureIr {
    // A single rhythmic line can move between staves even in the middle
    // of a beam or tuplet. Keep its events together through staff splitting.
    // Writers also reuse voice IDs for independent simultaneous lines.
    fn route_cross_staff_voices(&mut self, part: &str) {
        for voice in &mut self.voices {
            let Some(first) = voice.items.first() else {
                continue;
            };
            let home = first.staff;
            if voice.items.iter().all(|item| item.staff == home)
                || voice.items.windows(2).any(|pair| {
                    pair[0].offset + pair[0].element.quarter_length() > pair[1].offset + 1e-9
                })
            {
                continue;
            }
            for item in &mut voice.items {
                if item.staff != home
                    && let Some(uid) = item.uid
                {
                    self.display_staves
                        .insert(uid, format!("{part}-Staff{}", item.staff));
                    item.staff = home;
                }
            }
        }
    }

    /// Where the last thing in the measure ends: music21's `highestTime`.
    fn highest_time(&self) -> FloatType {
        let end = |item: &Item| item.offset + item.element.quarter_length();
        self.items
            .iter()
            .chain(self.voices.iter().flat_map(|voice| &voice.items))
            .map(end)
            .fold(0.0, FloatType::max)
    }

    /// Where the last thing standing in the measure itself ends, its voices
    /// counted as empty: what music21's `highestTime` answers while the
    /// measure is still being read, each voice's length having been worked
    /// out before anything was put in it.
    fn highest_time_outside_voices(&self) -> FloatType {
        self.items
            .iter()
            .map(|item| item.offset + item.element.quarter_length())
            .fold(0.0, FloatType::max)
    }
}

/// A spanner while its ends are still being met.
#[derive(Clone, Debug)]
struct Building {
    kind: SpannerKind,
    id_local: Option<String>,
    complete: bool,
    uids: Vec<usize>,
    slur_start_pitch: Option<Pitch>,
    slur_end_pitch: Option<Pitch>,
    placement: Option<Placement>,
    line_type: Option<String>,
    ends: LineEnds,
    shift: Option<OctaveShift>,
    hairpin: Option<Hairpin>,
    note_line: Option<NoteLine>,
    label: Option<String>,
    pedal: Pedal,
    arpeggio: ArpeggioType,
    slide: SlideType,
    marks: u8,
    /// Whether a rest of several measures is drawn with symbols.
    use_symbols: bool,
    /// Whether it has been put into a part already.
    placed: bool,
}

impl Building {
    fn new(kind: SpannerKind, id_local: Option<&str>) -> Self {
        Self {
            kind,
            id_local: id_local.map(str::to_string),
            complete: false,
            uids: Vec::new(),
            slur_start_pitch: None,
            slur_end_pitch: None,
            placement: match kind {
                SpannerKind::Crescendo | SpannerKind::Diminuendo => Some(Placement::Below),
                SpannerKind::Ottava | SpannerKind::Line => Some(Placement::Above),
                _ => None,
            },
            line_type: (kind == SpannerKind::Glissando).then(|| "wavy".to_string()),
            ends: LineEnds::default(),
            shift: None,
            hairpin: None,
            note_line: None,
            label: None,
            pedal: Pedal::default(),
            arpeggio: ArpeggioType::Normal,
            slide: SlideType::Chromatic,
            marks: 3,
            use_symbols: false,
            placed: false,
        }
    }

    fn add(&mut self, uid: usize) {
        if !self.uids.contains(&uid) {
            self.uids.push(uid);
        }
    }

    /// music21's `insertFirstSpannedElement`.
    fn add_first(&mut self, uid: usize) {
        if !self.uids.contains(&uid) {
            self.uids.insert(0, uid);
        }
    }

    /// The finished spanner, its elements named by where they stand.
    fn finish(&self, position_of: &dyn Fn(usize) -> Option<usize>) -> Spanner {
        let positions: Vec<Option<usize>> = self.uids.iter().map(|uid| position_of(*uid)).collect();
        let mut spanner = Spanner::with_unplaced(self.kind, positions);
        spanner.set_hairpin(self.hairpin);
        spanner.note_line.0 = self.note_line;
        spanner.set_slur_pitches(
            self.slur_start_pitch
                .clone()
                .zip(self.slur_end_pitch.clone()),
        );
        spanner.set_placement(self.placement);
        spanner.set_id_local(self.id_local.clone());
        spanner.set_complete(true);
        if self.kind == SpannerKind::Line {
            spanner.set_ends(self.ends);
            spanner.set_line_type(Some(
                self.line_type
                    .clone()
                    .unwrap_or_else(|| "solid".to_string()),
            ));
        } else {
            spanner.set_line_type(self.line_type.clone());
        }
        spanner.set_shift(self.shift);
        if self.kind == SpannerKind::PedalMark {
            spanner.set_pedal(Some(self.pedal));
        }
        if self.kind == SpannerKind::Glissando {
            spanner.set_glissando_details(Some(Glissando {
                slide_type: self.slide,
                label: self.label.clone(),
            }));
        }
        if self.kind == SpannerKind::TremoloSpanner {
            // Read already within the range a tremolo allows.
            let _ = spanner.set_number_of_marks(Some(self.marks));
        }
        if self.kind == SpannerKind::MultiMeasureRest {
            spanner.set_multi_rest(Some(MultiRest {
                use_symbols: self.use_symbols,
                ..MultiRest::default()
            }));
        }
        spanner.set_arpeggio(self.arpeggio);
        spanner
    }
}

/// A first or second ending while its measures are still being met:
/// music21's `RepeatBracket`.
#[derive(Clone, Debug)]
struct Bracket {
    numbers: Vec<u32>,
    measures: Vec<usize>,
    complete: bool,
}

/// music21's `RepeatBracket.number` setter: nothing at all is nought,
/// which is written as no number; otherwise `1`, `1, 2` or `1-3`.
fn bracket_numbers(text: &str) -> Vec<u32> {
    // music21 falls back to a first ending where it cannot read one.
    Ending::numbers_from_text(text).unwrap_or_else(|_| vec![1])
}

// ------------------------------------------------------------- measure fit

/// What is known of a measure as it goes into its part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FitAsked {
    /// Where its contents end, in quarters: music21's `highestTime`.
    pub highest: FloatType,
    /// How long a bar of its meter is.
    pub bar_length: FloatType,
    /// Whether it holds a note or a rest.
    pub has_notes: bool,
    /// Whether it opens the part: nothing before it took any time.
    pub at_start: bool,
    /// Whether the measure before it was cut short.
    pub last_was_short: bool,
}

/// How a measure sits in its part: music21's
/// `adjustTimeAttributesFromMeasure`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MeasureFit {
    /// How far the next measure starts after this one.
    pub shift: FloatType,
    /// The padding of a pickup, where it is one.
    pub padding_left: Option<FloatType>,
    /// What a measure cut short lacks at its end.
    pub padding_right: Option<FloatType>,
    /// Whether an empty measure is filled with a bar's rest.
    pub fill_with_rest: bool,
    /// Whether it is overfull by an amount music21 takes for a mistake,
    /// and so takes the bar's length instead; music21 warns then.
    pub overfull_ignored: bool,
    /// Whether the next measure follows one cut short.
    pub last_was_short: bool,
}

/// Decides how a measure sits in its part, as music21's
/// `adjustTimeAttributesFromMeasure` does.
pub fn measure_fit(asked: &FitAsked) -> MeasureFit {
    let FitAsked {
        highest,
        bar_length,
        has_notes,
        at_start,
        last_was_short,
    } = *asked;
    let mut fit = MeasureFit {
        shift: highest,
        last_was_short,
        ..MeasureFit::default()
    };

    // Full, or overfull by a round amount or by a lot, keeps its length.
    if highest == bar_length {
        return fit;
    }
    if highest > bar_length {
        let difference = highest - bar_length;
        let near = |unit: FloatType| {
            let multiple = (difference / unit).round() * unit;
            (difference - multiple).abs() < 1e-6
        };
        if !(difference > 0.5 || near(0.0625) || near(1.0 / 12.0)) {
            fit.shift = bar_length;
            fit.overfull_ignored = true;
        }
        return fit;
    }

    // An empty measure some writers leave the rest out of.
    if highest == 0.0 && !has_notes {
        fit.shift = bar_length;
        fit.fill_with_rest = true;
        fit.last_was_short = false;
        return fit;
    }

    // A short measure is a pickup where it opens the part or follows
    // another short one, and is cut short at its end otherwise. music21
    // pads a pickup as `padAsAnacrusis` does, by the share of the bar it
    // lacks, and a short measure by what it lacks, unsnapped.
    let anacrusis = op_frac(bar_length * (1.0 - op_frac(highest / bar_length)));
    if at_start {
        fit.padding_left = Some(anacrusis);
    } else if last_was_short {
        fit.padding_left = Some(anacrusis);
        fit.last_was_short = false;
    } else {
        fit.padding_right = Some(bar_length - op_frac(highest));
        fit.last_was_short = true;
    }
    fit
}

// ----------------------------------------------------------------- importer

/// The spanners a reading is building, which outlive one element: the
/// state music21 keeps in its `spannerBundle`. A reading of one element
/// at a time keeps it between elements, as music21's parsers do.
#[derive(Clone, Debug, Default)]
pub struct SpannerState {
    spanners: Vec<Building>,
    /// The spanners waiting for the next note, chord or rest, which becomes
    /// the first thing the one at the front joins.
    pending: std::collections::VecDeque<usize>,
    /// Spanners in the order music21's score holds them once it is read, by
    /// where each stands in `spanners`: one finished in a part may still be
    /// handed the first note of the next by the queue.
    finished: Vec<usize>,
    /// The last uid given to anything read.
    next_uid: usize,
}

impl SpannerState {
    /// A new uid, for something read outside this state -- a note -- that
    /// a spanner may then join.
    pub fn new_uid(&mut self) -> usize {
        self.next_uid += 1;
        self.next_uid
    }
}

#[derive(Default)]
struct Importer {
    state: SpannerState,
    finale: bool,
    /// The tuplets the first part starts inside, for a measure read on its
    /// own after others: music21's `PartParser.activeTuplets`.
    tuplets_before: Option<ActiveTuplets>,
    /// The tuplets the last part read was left inside.
    tuplets_after: ActiveTuplets,
    diagnostics: Vec<crate::Diagnostic>,
}

/// The tuplets a part is inside, by number: music21's `activeTuplets`,
/// nought being the one a note's `<time-modification>` alone implies.
pub type ActiveTuplets = [Option<Tuplet>; 7];

struct PartGroup<'a> {
    element: &'a Xml,
    number: IntegerType,
    part_ids: Vec<String>,
}

/// A part as it goes into the score, with the uid of each leaf in the order
/// the score's leaves run.
struct BuiltPart {
    /// The id the part list knows it by, a staff of a part written on
    /// several being `<part>-Staff<n>`.
    key: String,
    stream: Stream,
    uids: Vec<Option<usize>>,
}

impl Importer {
    fn unclosed_line(&mut self, part: &str, measure: &Xml, feature: &'static str, message: &str) {
        let number = measure.get("number");
        if !self
            .diagnostics
            .iter()
            .any(|d| d.part == part && d.measure.as_deref() == number && d.feature == feature)
        {
            self.diagnostics.push(crate::Diagnostic {
                part: part.to_string(),
                measure: number.map(str::to_string),
                feature,
                message: message.to_string(),
            });
        }
    }

    fn uid(&mut self) -> usize {
        self.state.new_uid()
    }

    /// music21's `xmlRootToScore`.
    fn score(&mut self, root: &Xml) -> Result<Stream> {
        let metadata = self.metadata(root);
        let defaults = root.find("defaults").map(score_layout);
        let credits = root
            .find_all("credit")
            .map(text_box)
            .collect::<Result<Vec<_>>>()?;
        let (score_parts, groups) = part_list(root);

        // Some multi-part exports declare the common time unit only in the
        // first part. Never borrow it when the score uses different units.
        let mut units = root
            .find_all("part")
            .flat_map(|part| part.find_all("measure"))
            .flat_map(|measure| measure.find_all("attributes"))
            .flat_map(|attributes| attributes.find_all("divisions"))
            .filter_map(|value| parse_float(value.stripped()));
        let shared_unit = units
            .next()
            .filter(|unit| *unit > 0.0 && units.all(|other| other == *unit));
        let mut built: Vec<BuiltPart> = Vec::new();
        let mut staff_groups: Vec<StaffGroup> = Vec::new();
        for part in root.find_all("part") {
            let id = match part.get("id") {
                Some(id) => id.to_string(),
                None => match score_parts.first() {
                    Some((id, _)) => id.clone(),
                    None => continue,
                },
            };
            let Some((_, score_part)) = score_parts.iter().find(|(known, _)| *known == id) else {
                continue;
            };
            let first = built.len();
            let mut parser = PartParser::new(self, part, score_part, &id);
            if let Some(unit) = shared_unit {
                parser.last_divisions = unit;
            }
            let staves = parser.parse()?;
            let name = staves
                .first()
                .and_then(|staff| staff.stream.name().map(str::to_string));
            let count = staves.len();
            let split = staves
                .first()
                .is_some_and(|staff| staff.stream.kind() == StreamKind::PartStaff && count > 0)
                && staves.iter().all(|staff| staff.key != id);
            built.extend(staves);
            if split {
                let mut group = StaffGroup::new((first..first + count).collect());
                group.set_name(name);
                group.set_symbol(Some("brace"))?;
                group.set_bar_together(Some(BarTogether::Yes));
                group.set_name_hidden(true);
                staff_groups.push(group);
            }
        }

        // music21's `partGroups`.
        for group in &groups {
            let mut positions = Vec::new();
            for part_id in &group.part_ids {
                match built.iter().position(|part| part.key == *part_id) {
                    Some(position) => positions.push(position),
                    None => {
                        let prefix = format!("{part_id}-Staff");
                        let mut staves: Vec<(usize, &str)> = built
                            .iter()
                            .enumerate()
                            .filter(|(_, part)| part.key.starts_with(&prefix))
                            .map(|(position, part)| (position, part.key.as_str()))
                            .collect();
                        staves.sort_by(|left, right| left.1.cmp(right.1));
                        if staves.is_empty() {
                            return Err(import_error(format!(
                                "Cannot find part in m21PartObjectsById dictionary by Id: {part_id}"
                            )));
                        }
                        positions.extend(staves.into_iter().map(|(position, _)| position));
                    }
                }
            }
            let mut read = StaffGroup::new(positions);
            let text = |tag: &str| {
                group
                    .element
                    .find(tag)
                    .and_then(Xml::text)
                    .filter(|text| !text.is_empty())
                    .map(str::to_string)
            };
            read.set_name(text("group-name"));
            read.set_abbreviation(text("group-abbreviation"));
            match group.element.find("group-symbol") {
                Some(symbol_element) => {
                    if let Some(symbol) = text("group-symbol") {
                        read.set_symbol(Some(&symbol))?;
                    }
                    read_position(symbol_element, &mut read.style);
                }
                None => read.set_symbol(Some("brace"))?,
            }
            read.set_bar_together(Some(match text("group-barline").as_deref() {
                Some("no") => BarTogether::No,
                Some("Mensurstrich") => BarTogether::Mensurstrich,
                _ => BarTogether::Yes,
            }));
            staff_groups.push(read);
        }

        // Whatever was completed and never put into a part goes into the
        // score, an arpeggio across parts among them.
        for building in &mut self.state.spanners {
            if building.kind == SpannerKind::ArpeggioMark {
                building.complete = true;
            }
        }
        let late: Vec<usize> = (0..self.state.spanners.len())
            .filter(|index| {
                self.state.spanners[*index].complete && !self.state.spanners[*index].placed
            })
            .collect();
        self.state.finished.extend(late);

        // The credits sort before the parts, as music21 sorts its text boxes,
        // and stand before the parts' leaves where spanners count them.
        let mut uids: Vec<Option<usize>> = vec![None; credits.len()];
        let mut events: Vec<StreamEvent> = credits
            .into_iter()
            .map(|credit| StreamEvent::new(0.0, StreamElement::TextBox(Box::new(credit))))
            .collect();
        for part in built {
            uids.extend(part.uids);
            events.push(StreamEvent::new(0.0, part.stream));
        }
        if let Some(defaults) = defaults {
            // music21 inserts it first, and sorts it after the parts.
            events.push(StreamEvent::new(
                0.0,
                StreamElement::Layout(Layout::Score(Box::new(defaults))),
            ));
        }
        let mut assembled = Stream::from_events(StreamKind::Score, events);
        assembled.set_metadata(Some(metadata));
        if let Some(defaults) = root.find("defaults") {
            let style = stream_style(defaults)?;
            if style != crate::style::StreamStyle::default() {
                assembled.set_stream_style(Some(style));
            }
        }
        for group in staff_groups {
            assembled.add_staff_group(group);
        }
        let position_of = |uid: usize| uids.iter().position(|held| *held == Some(uid));
        for index in &self.state.finished {
            assembled.add_spanner(self.state.spanners[*index].finish(&position_of));
        }
        Ok(assembled)
    }

    /// music21's `xmlMetadata`.
    fn metadata(&mut self, root: &Xml) -> Metadata {
        let mut metadata = Metadata::new();
        let add = |metadata: &mut Metadata, element: &Xml, tag: &str, name: &str| {
            if let Some(text) = element.find(tag).and_then(Xml::text)
                && !text.is_empty()
            {
                metadata.add_text(name, text);
            }
        };
        if let Some(work) = root.find("work") {
            add(&mut metadata, work, "work-title", "title");
            add(&mut metadata, work, "work-number", "number");
            add(&mut metadata, work, "opus", "opusNumber");
        }
        add(&mut metadata, root, "movement-number", "movementNumber");
        add(&mut metadata, root, "movement-title", "movementName");
        // A title that only repeats the movement name was put there by a
        // writer for the sake of renderers, and is taken out again.
        let texts = |metadata: &Metadata, name: &str| -> Vec<String> {
            metadata
                .get(name)
                .iter()
                .map(|value| value.text().to_string())
                .collect()
        };
        if texts(&metadata, "title") == texts(&metadata, "movementName") {
            metadata.set("title", Vec::new());
        }

        let Some(identification) = root.find("identification") else {
            return metadata;
        };
        for creator in identification.find_all("creator") {
            // A role music21 has a name for is kept under it.
            let name = match creator.get("type") {
                Some(role) if crate::metadata::is_contributor_unique_name(role) => role,
                _ => "otherContributor",
            };
            metadata.add(name, creator_value(creator));
        }
        if let Some(rights) = identification.find("rights") {
            metadata.add("copyright", rights_value(rights));
        }
        if let Some(encoding) = identification.find("encoding") {
            let read = encoding_of(encoding);
            self.finale = read.finale;
            for software in &read.software {
                metadata.add_text("software", software);
            }
        }
        if let Some(miscellaneous) = identification.find("miscellaneous") {
            for field in miscellaneous.find_all("miscellaneous-field") {
                let Some(name) = field.get("name") else {
                    continue;
                };
                let value = field.text().unwrap_or("");
                // A namespaced name is kept under the unique name it has.
                let unique = crate::metadata::STANDARD_PROPERTIES
                    .iter()
                    .find(|(unique, namespaced, _)| *unique == name || *namespaced == name)
                    .map_or(name, |(unique, _, _)| unique);
                metadata.add_text(unique, value);
            }
        }
        metadata
    }
}

/// What an `<encoding>` says of the program that wrote the document.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Encoding {
    /// Each `<software>` named, in order.
    pub software: Vec<String>,
    /// Whether the first program named is Finale, whose mistakes music21
    /// works around: its `applyFinaleWorkarounds`.
    pub finale: bool,
    /// Whether the document says where every system starts: music21's
    /// `definesExplicitSystemBreaks`.
    pub system_breaks: bool,
    /// Whether it says where every page starts: music21's
    /// `definesExplicitPageBreaks`.
    pub page_breaks: bool,
}

/// music21's `processEncoding`.
pub(super) fn encoding_of(encoding: &Xml) -> Encoding {
    let mut read = Encoding::default();
    for software in encoding.find_all("software") {
        let text = software.stripped();
        if text.is_empty() {
            continue;
        }
        if read.software.is_empty() && text.contains("Finale") {
            read.finale = true;
        }
        read.software.push(text.to_string());
    }
    for supports in encoding.find_all("supports") {
        let value = supports.get("value").or_else(|| supports.get("type"));
        match (supports.get("attribute"), value) {
            (Some("new-system"), Some("yes")) => read.system_breaks = true,
            (Some("new-page"), Some("yes")) => read.page_breaks = true,
            _ => {}
        }
    }
    read
}

/// music21's `parsePartList`: each `<score-part>` by id, and the groups.
fn part_list(root: &Xml) -> (Vec<(String, &Xml)>, Vec<PartGroup<'_>>) {
    let mut score_parts = Vec::new();
    let mut groups: Vec<PartGroup<'_>> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    let Some(list) = root.find("part-list") else {
        return (score_parts, groups);
    };
    for element in &list.children {
        match element.tag.as_str() {
            "score-part" => {
                let id = element.get("id").unwrap_or_default().to_string();
                for index in &open {
                    groups[*index].part_ids.push(id.clone());
                }
                score_parts.push((id, element));
            }
            "part-group" => {
                let number = element.get("number").and_then(parse_int).unwrap_or(1);
                match element.get("type") {
                    Some("start") => {
                        open.push(groups.len());
                        groups.push(PartGroup {
                            element,
                            number,
                            part_ids: Vec::new(),
                        });
                    }
                    Some("stop") => open.retain(|index| groups[*index].number != number),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    (score_parts, groups)
}

// --------------------------------------------------------------------- part

/// music21's `PartParser`.
struct PartParser<'a, 'x> {
    importer: &'a mut Importer,
    part: &'x Xml,
    score_part: &'x Xml,
    unpitched: unpitched::Instruments<'x>,
    id: String,
    name: Option<String>,
    abbreviation: Option<String>,
    name_hidden: bool,
    abbreviation_hidden: bool,
    instrument: Instrument,
    transpositions: std::collections::HashMap<i32, Interval>,
    measures: Vec<MeasureIr>,
    brackets: Vec<Bracket>,
    multi_staff: bool,
    max_staves: i32,
    last_divisions: FloatType,
    last_meter: Option<TimeSignature>,
    last_measure_was_short: bool,
    last_measure_offset: FloatType,
    last_measure_number: IntegerType,
    last_number_suffix: Option<String>,
    last_clefs: Vec<(i32, Clef)>,
    active_tuplets: ActiveTuplets,
    /// The arpeggios across chords, by their number and the offset in the
    /// part they stand at, each as where it stands among the spanners.
    arpeggios: Vec<((String, FloatType), usize)>,
    engraving_slurs: Vec<EngravingSlurMark>,
    note_lines: Vec<note_lines::Open<'x>>,
    wedges: Vec<wedge::Open<'x>>,
    continuous_voice_bars: Vec<std::ops::RangeInclusive<usize>>,
    octave_lines: std::collections::BTreeMap<i32, ottava::OpenLine<'x>>,
    /// The rest of several measures still taking rests, by where it stands
    /// among the spanners, and how many more it takes: music21's
    /// `activeMultiMeasureRestSpanner` and `multiMeasureRestsToCapture`.
    multi_rest: Option<usize>,
    multi_rests_left: i64,
    /// The rests of several measures that have stopped taking rests, in
    /// the order they stopped.
    multi_rests: Vec<usize>,
}

struct EngravingSlurMark {
    time: FloatType,
    uid: usize,
    number: Option<String>,
    voice: String,
    pitch: Option<Pitch>,
    start: bool,
    placement: Option<Placement>,
    line_type: Option<String>,
}

fn matching_engraving_slur(mark: &EngravingSlurMark, open: &[(String, Building)]) -> Option<usize> {
    let matching: Vec<_> = open
        .iter()
        .enumerate()
        .filter(|(_, (_, span))| span.id_local == mark.number)
        .map(|(index, _)| index)
        .collect();
    let same_voice: Vec<_> = matching
        .iter()
        .copied()
        .filter(|index| open[*index].0 == mark.voice)
        .collect();
    if same_voice.len() == 1 {
        Some(same_voice[0])
    } else if same_voice.is_empty() && matching.len() == 1 {
        Some(matching[0])
    } else {
        None
    }
}

fn close_engraving_slur(
    mark: EngravingSlurMark,
    open: &mut Vec<(String, Building)>,
    output: &mut Vec<Building>,
) {
    let Some(index) = matching_engraving_slur(&mark, open) else {
        return;
    };
    let mut building = open.remove(index).1;
    building.add(mark.uid);
    building.slur_end_pitch = mark.pitch;
    if mark.placement.is_some() {
        building.placement = mark.placement;
    }
    if mark.line_type.is_some() {
        building.line_type = mark.line_type;
    }
    building.complete = true;
    output.push(building);
}

impl<'a, 'x> PartParser<'a, 'x> {
    fn new(importer: &'a mut Importer, part: &'x Xml, score_part: &'x Xml, id: &str) -> Self {
        let multi_staff = part.find_all("measure").any(|measure| {
            measure.find_all("attributes").any(|attributes| {
                attributes
                    .find_all("staves")
                    .any(|staves| parse_int(staves.stripped()).is_some_and(|count| count > 1))
            })
        });
        let active_tuplets = importer.tuplets_before.take().unwrap_or_default();
        Self {
            importer,
            part,
            score_part,
            unpitched: unpitched::Instruments::read(part, score_part, multi_staff),
            id: id.to_string(),
            name: None,
            abbreviation: None,
            name_hidden: false,
            abbreviation_hidden: false,
            instrument: Instrument::default(),
            transpositions: Default::default(),
            measures: Vec::new(),
            brackets: Vec::new(),
            multi_staff,
            max_staves: 1,
            last_divisions: 10080.0,
            last_meter: None,
            last_measure_was_short: false,
            last_measure_offset: 0.0,
            last_measure_number: 0,
            last_number_suffix: None,
            last_clefs: Vec::new(),
            active_tuplets,
            arpeggios: Vec::new(),
            engraving_slurs: Vec::new(),
            octave_lines: Default::default(),
            note_lines: Vec::new(),
            wedges: Vec::new(),
            continuous_voice_bars: Vec::new(),
            multi_rest: None,
            multi_rests_left: 0,
            multi_rests: Vec::new(),
        }
    }

    /// music21's `applyMultiMeasureRest`: a rest read joins the rest of
    /// several measures still taking rests, which goes into the part once
    /// it has taken as many as it said.
    fn take_multi_rest(&mut self, uid: usize) {
        let Some(index) = self.multi_rest else {
            return;
        };
        self.importer.state.spanners[index].add(uid);
        self.multi_rests_left -= 1;
        if self.multi_rests_left == 0 {
            self.end_multi_rest();
        }
    }

    /// Puts the rest of several measures still taking rests into the part,
    /// whether or not it took all it said it would.
    ///
    /// One cut short by the part's end or by the next stands in the part as
    /// music21's does, counting the rests it took; one that took none is
    /// left out.
    fn end_multi_rest(&mut self) {
        let Some(index) = self.multi_rest.take() else {
            return;
        };
        let building = &mut self.importer.state.spanners[index];
        if building.uids.is_empty() {
            return;
        }
        building.complete = true;
        building.placed = true;
        self.multi_rests.push(index);
    }

    /// music21's `PartParser.parse`: the part, or one part for each of its
    /// staves.
    fn parse(mut self) -> Result<Vec<BuiltPart>> {
        self.score_part_info()?;
        let part = self.part;
        let mut last_forward: Option<(usize, bool)> = None;
        for measure in part.find_all("measure") {
            // What goes wrong inside a measure says which one, by the number
            // the document gives it, and in which part.
            last_forward = self.measure(measure).map_err(|error| {
                error.placed(|| {
                    Position::measure(measure.get("number").unwrap_or("")).in_part(&self.id)
                })
            })?;
        }
        self.remove_finale_ending_rest(last_forward);
        self.end_multi_rest();
        self.importer.tuplets_after = self.active_tuplets;
        self.finish_engraving_slurs();
        self.report_open_octave_lines();
        self.report_open_note_lines();
        self.report_open_wedges();
        self.keep_continuous_voices();

        // Endings, from the brackets over the measures.
        for bracket in &self.brackets {
            for (place, index) in bracket.measures.iter().enumerate() {
                let measure = &mut self.measures[*index];
                if measure.ending.is_none() {
                    measure.ending = Some(Ending::new(
                        bracket.numbers.clone(),
                        place == 0,
                        place + 1 == bracket.measures.len(),
                    ));
                }
            }
        }

        // Spanners completed by now belong to this part, octave lines last
        // and rests of several measures first, music21 having put each of
        // those in as it was completed.
        let mut ours: Vec<usize> = std::mem::take(&mut self.multi_rests);
        for pass in [false, true] {
            for (index, building) in self.importer.state.spanners.iter_mut().enumerate() {
                let ottava = building.kind == SpannerKind::Ottava;
                if building.complete && !building.placed && ottava == pass {
                    building.placed = true;
                    ours.push(index);
                }
            }
        }
        self.importer.state.finished.extend(ours);

        if self.max_staves > 1 {
            self.separate_staves()
        } else {
            let kind = if self.multi_staff {
                StreamKind::PartStaff
            } else {
                StreamKind::Part
            };
            let measures = std::mem::take(&mut self.measures);
            let built = self.build(kind, None, measures);
            Ok(vec![BuiltPart {
                key: self.id.clone(),
                stream: built.0,
                uids: built.1,
            }])
        }
    }

    fn finish_engraving_slurs(&mut self) {
        self.engraving_slurs
            .sort_by(|a, b| a.time.total_cmp(&b.time));
        let mut seen = std::collections::HashSet::new();
        self.engraving_slurs
            .retain(|mark| seen.insert((mark.uid, mark.number.clone(), mark.start)));
        let mut open: Vec<(String, Building)> = Vec::new();
        let mut pending = Vec::new();
        let mut time = None;
        for mark in std::mem::take(&mut self.engraving_slurs) {
            if time.is_some_and(|previous| previous != mark.time) {
                for stop in pending.drain(..) {
                    close_engraving_slur(stop, &mut open, &mut self.importer.state.spanners);
                }
            }
            time = Some(mark.time);
            if mark.start {
                let mut building = Building::new(SpannerKind::Slur, mark.number.as_deref());
                building.add(mark.uid);
                building.slur_start_pitch = mark.pitch;
                building.placement = mark.placement;
                building.line_type = mark.line_type;
                open.push((mark.voice, building));
            } else if matching_engraving_slur(&mark, &open).is_some() {
                close_engraving_slur(mark, &mut open, &mut self.importer.state.spanners);
            } else {
                // A different voice may list its matching start later at this beat.
                pending.push(mark);
            }
        }
        for stop in pending {
            close_engraving_slur(stop, &mut open, &mut self.importer.state.spanners);
        }
    }

    /// Puts a part together out of its measures.
    fn build(
        &self,
        kind: StreamKind,
        id: Option<String>,
        measures: Vec<MeasureIr>,
    ) -> (Stream, Vec<Option<usize>>) {
        let mut items = vec![(
            Item {
                offset: 0.0,
                seq: 0,
                staff: NO_STAFF,
                uid: None,
                element: self.instrument.clone().into(),
            },
            vec![None],
        )];
        for (seq, measure) in (1..).zip(measures) {
            let offset = measure.offset;
            let (stream, uids) = build_measure(measure);
            items.push((
                Item {
                    offset,
                    seq,
                    staff: NO_STAFF,
                    uid: None,
                    element: stream.into(),
                },
                uids,
            ));
        }
        items.sort_by(|(left, _), (right, _)| {
            left.offset
                .total_cmp(&right.offset)
                .then(left.order().cmp(&right.order()))
                .then(left.seq.cmp(&right.seq))
        });
        let mut uids = Vec::new();
        let mut events = Vec::new();
        for (item, leaf_uids) in items {
            uids.extend(leaf_uids);
            events.push(StreamEvent::new(item.offset, item.element));
        }
        let mut stream = Stream::from_events(kind, events);
        stream.drum_kit = self.unpitched.drum_staff;
        stream.set_id(id.or_else(|| {
            self.instrument
                .best_name()
                .filter(|name| !name.trim().is_empty())
                .map(str::to_string)
        }));
        stream.set_name(self.name.clone());
        stream.set_abbreviation(self.abbreviation.clone());
        // A staff split off a part is music21's `template` of it, which
        // copies this.
        // A staff split off a part is a fresh stream, which prints both.
        if kind != StreamKind::PartStaff || self.max_staves <= 1 {
            stream.set_name_hidden(self.name_hidden);
            stream.set_abbreviation_hidden(self.abbreviation_hidden);
        }
        (stream, uids)
    }

    /// music21's `parseXmlScorePart` and `getDefaultInstrument`.
    fn score_part_info(&mut self) -> Result<()> {
        let score_part = self.score_part;
        let named = |tag: &str| {
            score_part
                .find(tag)
                .and_then(Xml::text)
                .filter(|text| !text.is_empty())
                .map(cleaned)
        };
        let part_name = named("part-name");
        let part_abbreviation = named("part-abbreviation");
        let name_hidden = score_part
            .find("part-name")
            .is_some_and(|name| name.get("print-object") == Some("no"));
        let abbreviation_hidden = score_part
            .find("part-abbreviation")
            .is_some_and(|name| name.get("print-object") == Some("no"));

        let mut warnings = Vec::new();
        let mut instrument = default_instrument(score_part, &mut warnings);
        for warning in warnings {
            self.importer.diagnostics.push(crate::Diagnostic {
                part: self.id.clone(),
                measure: None,
                feature: "midi-unpitched",
                message: warning.to_string(),
            });
        }
        // A part name or MIDI program can imply a transposing instrument
        // even in a concert-pitch file. Only <transpose> changes playback.
        instrument.set_transposition(None);
        instrument.set_part_name(part_name.clone());
        instrument.set_part_abbreviation(part_abbreviation.clone());
        self.name = part_name;
        self.abbreviation = part_abbreviation;
        self.name_hidden = name_hidden;
        self.abbreviation_hidden = abbreviation_hidden;
        self.instrument = instrument;
        Ok(())
    }

    fn keep_continuous_voices(&mut self) {
        // Anonymous parallel branches get fresh LilyPond Voice contexts
        // each bar. Keep a voice alive only for completed cross-bar spans.
        for bars in &self.continuous_voice_bars {
            for measure in &mut self.measures[bars.clone()] {
                if measure.voices.is_empty() {
                    let items = measure
                        .items
                        .extract_if(.., |item| item.is_note_or_rest())
                        .collect();
                    measure.voices.push(VoiceIr {
                        id: "1".into(),
                        items,
                    });
                }
            }
        }
    }

    /// music21's `xmlMeasureToMeasure`. Hands back where a rest a `<forward>`
    /// of Finale's made stands, when it is the last thing read.
    fn measure(&mut self, element: &'x Xml) -> Result<Option<(usize, bool)>> {
        let mut parser = MeasureParser::new(self, element);
        parser.parse()?;
        let MeasureParser {
            mut measure,
            staves,
            rests,
            notes,
            finale_forward,
            use_voices,
            divisions,
            ..
        } = parser;
        self.last_divisions = divisions;
        self.max_staves = self.max_staves.max(staves);
        // music21's `setLastMeasureInfo`.
        if measure.number != self.last_measure_number {
            self.last_measure_number = measure.number;
            self.last_number_suffix = measure.suffix.clone();
        }
        let own_meter = measure.items.iter().find_map(|item| match &item.element {
            StreamElement::TimeSignature(meter) => Some(meter.clone()),
            _ => None,
        });
        if let Some(meter) = own_meter {
            self.last_meter = Some(meter);
        } else if self.last_meter.is_none() {
            self.last_meter = Some(TimeSignature::new(4, 4)?);
        }
        let bar_length = self
            .last_meter
            .as_ref()
            .map_or(4.0, TimeSignature::bar_quarter_length);

        let senza_misura = self
            .last_meter
            .as_ref()
            .and_then(TimeSignature::symbol)
            .is_some_and(|symbol| symbol.starts_with("senza:"));
        // A whole rest is also the glyph for a complete bar of any length.
        // Normalize each rest independently, including in parallel voices.
        for item in measure
            .items
            .iter_mut()
            .chain(measure.voices.iter_mut().flat_map(|v| &mut v.items))
        {
            let StreamElement::Rest(rest) = &mut item.element else {
                continue;
            };
            let duration = rest.duration();
            let length = duration.quarter_length();
            let whole = matches!(
                duration.type_and_dots(),
                Some((DurationType::Whole | DurationType::Breve, 0))
            ) && duration.tuplets().is_empty();
            let pickup = measure.hidden && length > 0.0 && length < bar_length;
            if !senza_misura
                && !pickup
                && (rest.is_full_measure()
                    || (rests == 1 && notes == 0 && !measure.hidden && whole))
            {
                rest.set_duration(Duration::new(bar_length)?);
                rest.set_full_measure(crate::rest::FullMeasure::Yes);
            } else if whole
                && length > 0.0
                && duration
                    .type_and_dots()
                    .is_some_and(|(kind, _)| kind.quarter_length_with_dots(0) != length)
            {
                rest.set_duration(Duration::new(length)?);
            }
        }

        // music21 sums the lengths as floats and snaps where it inserts.
        measure.offset = op_frac(self.last_measure_offset);
        let index = self.measures.len();

        // music21's `adjustTimeAttributesFromMeasure`.
        let has_notes = measure
            .items
            .iter()
            .chain(measure.voices.iter().flat_map(|voice| &voice.items))
            .any(Item::is_note_or_rest);
        let fit = if senza_misura {
            MeasureFit {
                shift: measure.highest_time(),
                ..MeasureFit::default()
            }
        } else {
            measure_fit(&FitAsked {
                highest: measure.highest_time(),
                bar_length,
                has_notes,
                at_start: self.last_measure_offset == 0.0,
                last_was_short: self.last_measure_was_short,
            })
        };
        if fit.fill_with_rest {
            // Some writers leave the rest out of an empty measure.
            let uid = self.importer.uid();
            measure.items.push(Item {
                offset: 0.0,
                seq: usize::MAX,
                staff: NO_STAFF,
                uid: Some(uid),
                element: Rest::new(Duration::new(bar_length)?).into(),
            });
        }
        if let Some(padding) = fit.padding_left {
            measure.padding_left = padding;
        }
        if let Some(padding) = fit.padding_right {
            measure.padding_right = padding;
        }
        self.last_measure_was_short = fit.last_was_short;
        let shift = fit.shift;
        self.last_measure_offset += shift;
        self.measures.push(measure);
        Ok(finale_forward.map(|_| (index, !use_voices)))
    }

    /// music21's `removeFinaleIncorrectEndingForwardRest`: a hidden rest
    /// Finale's `<forward>` left as the last thing in the last measure.
    fn remove_finale_ending_rest(&mut self, last_forward: Option<(usize, bool)>) {
        let Some((index, true)) = last_forward else {
            return;
        };
        let Some(measure) = self.measures.get_mut(index) else {
            return;
        };
        let last = sorted(measure.items.clone()).into_iter().rfind(|item| {
            item.is_note_or_rest() || matches!(item.element, StreamElement::ChordSymbol(_))
        });
        if let Some(last) = last
            && matches!(&last.element, StreamElement::Rest(rest) if rest.hidden())
        {
            measure.items.retain(|item| item.seq != last.seq);
        }
    }

    /// music21's `separateOutPartStaves`: a part written on several staves
    /// becomes one part for each, what is written on no staff in particular
    /// going into every one.
    fn separate_staves(&mut self) -> Result<Vec<BuiltPart>> {
        let mut keys: Vec<i32> = Vec::new();
        for measure in &self.measures {
            for item in measure
                .items
                .iter()
                .chain(measure.voices.iter().flat_map(|voice| &voice.items))
            {
                if item.staff != NO_STAFF && !keys.contains(&item.staff) {
                    keys.push(item.staff);
                }
            }
        }
        keys.sort_unstable();

        let mut source = std::mem::take(&mut self.measures);
        for measure in &mut source {
            measure.route_cross_staff_voices(&self.id);
        }
        let mut taken = std::collections::HashSet::new();
        let mut out = Vec::new();
        for key in keys {
            let id = format!("{}-Staff{key}", self.id);
            let mut measures = Vec::new();
            for measure in &source {
                let mut copy = MeasureIr {
                    offset: measure.offset,
                    number: measure.number,
                    suffix: measure.suffix.clone(),
                    hidden: measure.hidden,
                    left: measure.left.clone(),
                    right: measure.right.clone(),
                    ending: measure.ending.clone(),
                    padding_left: measure.padding_left,
                    padding_right: measure.padding_right,
                    width: measure.width.clone(),
                    // music21 makes the staff's measures from a template,
                    // which keeps nothing of how the measure is drawn.
                    measure_numbering: None,
                    items: Vec::new(),
                    voices: Vec::new(),
                    staff_duration: measure.highest_time(),
                    fine_divisions: measure.fine_divisions,
                    display_staves: Default::default(),
                    receives_cross_staff_notes: measure
                        .display_staves
                        .values()
                        .any(|name| name == &id),
                };
                let mut seq = 0usize;
                let mut take = |items: &[Item], into: &mut Vec<Item>, seq: &mut usize| {
                    for item in sorted(items.to_vec()) {
                        if item.staff != NO_STAFF && item.staff != key {
                            continue;
                        }
                        let mut item = item;
                        // The element itself goes to the first staff that
                        // takes it, and a copy to every one after.
                        if let Some(uid) = item.uid {
                            if !taken.insert(uid) {
                                item.uid = None;
                            } else if let Some(staff) = measure.display_staves.get(&uid) {
                                copy.display_staves.insert(uid, staff.clone());
                            }
                        }
                        item.seq = *seq;
                        *seq += 1;
                        into.push(item);
                    }
                };
                take(&measure.items, &mut copy.items, &mut seq);
                for voice in &measure.voices {
                    let mut items = Vec::new();
                    take(&voice.items, &mut items, &mut seq);
                    copy.voices.push(VoiceIr {
                        id: voice.id.clone(),
                        items,
                    });
                }
                // music21's `flattenUnnecessaryVoices`.
                copy.voices.retain(|voice| !voice.items.is_empty());
                measures.push(copy);
            }
            let (stream, uids) = self.build(StreamKind::PartStaff, Some(id.clone()), measures);
            out.push(BuiltPart {
                key: id,
                stream,
                uids,
            });
        }
        Ok(out)
    }
}

/// A measure put together: the stream, and the uid of each leaf in order.
fn build_measure(mut measure: MeasureIr) -> (Stream, Vec<Option<usize>>) {
    measure.prepare_voices();
    let mut entries: Vec<(Item, Vec<Option<usize>>)> = Vec::new();
    for (index, voice) in measure.voices.into_iter().enumerate() {
        let mut uids = Vec::new();
        let mut events = Vec::new();
        for item in voice.items {
            uids.push(item.uid);
            let mut event = StreamEvent::new(item.offset, item.element);
            event.display_staff = item.uid.and_then(|uid| measure.display_staves.remove(&uid));
            events.push(event);
        }
        let mut stream = Stream::from_events(StreamKind::Voice, events);
        stream.set_id(Some(voice.id));
        entries.push((
            Item {
                offset: 0.0,
                // Voices are made before anything is read into the measure.
                seq: index,
                staff: NO_STAFF,
                uid: None,
                element: stream.into(),
            },
            uids,
        ));
    }
    let voices = entries.len();
    for mut item in measure.items {
        item.seq = item.seq.saturating_add(voices);
        let uid = item.uid;
        entries.push((item, vec![uid]));
    }
    entries.sort_by(|(left, _), (right, _)| {
        left.offset
            .total_cmp(&right.offset)
            .then(left.order().cmp(&right.order()))
            .then(right.is_grace().cmp(&left.is_grace()))
            .then(left.seq.cmp(&right.seq))
    });
    let mut uids = Vec::new();
    let mut events = Vec::new();
    for (item, leaf_uids) in entries {
        uids.extend(leaf_uids);
        events.push(StreamEvent::new(item.offset, item.element));
    }
    let mut stream = Stream::from_events(StreamKind::Measure, events);
    stream.staff_duration = measure.staff_duration;
    stream.receives_cross_staff_notes = measure.receives_cross_staff_notes;
    stream.fine_divisions = measure.fine_divisions;
    stream.set_number(measure.number);
    stream.set_number_suffix(measure.suffix);
    stream.set_number_hidden(measure.hidden);
    stream.set_left_barline(measure.left);
    stream.set_right_barline(measure.right);
    stream.set_ending(measure.ending);
    stream.set_padding_left(measure.padding_left);
    stream.set_padding_right(measure.padding_right);
    stream.set_layout_width(measure.width);
    stream.set_measure_numbering(measure.measure_numbering);
    (stream, uids)
}

// ------------------------------------------------------------------ measure

/// music21's `MeasureParser`.
struct MeasureParser<'p, 'a, 'x> {
    part: &'p mut PartParser<'a, 'x>,
    element: &'x Xml,
    measure: MeasureIr,
    seq: usize,
    divisions: FloatType,
    staves: i32,
    use_voices: bool,
    last_voice: Option<String>,
    offset: FloatType,
    /// Notes of a chord being gathered, with the lyrics written on them.
    chord_notes: Vec<&'x Xml>,
    chord_lyrics: Vec<&'x Xml>,
    /// The uid of the last note, chord or rest read.
    last_note: Option<usize>,
    pending_dynamic: Option<(usize, String)>,
    octave_marks: Vec<ottava::Mark<'x>>,
    wedge_marks: Vec<wedge::Mark<'x>>,
    reported: std::collections::HashSet<&'static str>,
    rests: usize,
    notes: usize,
    /// The seq of the last thing read, when it was a rest made of Finale's
    /// `<forward>`.
    finale_forward: Option<usize>,
    pedal_starts: Vec<(usize, FloatType)>,
    /// The staff layouts read here, by staff number and offset, each with
    /// what it was put in as, where it was put anywhere: music21's
    /// `staffLayoutObjects`.
    staff_layouts: Vec<((i64, FloatType), Option<usize>)>,
}

impl<'p, 'a, 'x> MeasureParser<'p, 'a, 'x> {
    fn new(part: &'p mut PartParser<'a, 'x>, element: &'x Xml) -> Self {
        let divisions = part.last_divisions;
        Self {
            part,
            element,
            measure: MeasureIr::default(),
            seq: 0,
            divisions,
            staves: 1,
            use_voices: false,
            last_voice: None,
            offset: 0.0,
            chord_notes: Vec::new(),
            chord_lyrics: Vec::new(),
            last_note: None,
            pending_dynamic: None,
            octave_marks: Vec::new(),
            wedge_marks: Vec::new(),
            reported: Default::default(),
            rests: 0,
            notes: 0,
            finale_forward: None,
            pedal_starts: Vec::new(),
            staff_layouts: Vec::new(),
        }
    }

    fn loss(&mut self, feature: &'static str, message: &'static str) {
        if self.reported.insert(feature) {
            self.part.importer.diagnostics.push(crate::Diagnostic {
                part: self.part.id.clone(),
                measure: self.element.get("number").map(str::to_string),
                feature,
                message: message.to_string(),
            });
        }
    }

    fn parse(&mut self) -> Result<()> {
        self.measure_attributes();
        self.voice_information();
        let mut covered_until: FloatType = 0.0;
        let element = self.element;
        for (index, child) in element.children.iter().enumerate() {
            match child.tag.as_str() {
                "note" => self.note(child, element.children.get(index + 1))?,
                "backup" => {
                    if let Some(ticks) = parse_float(child.child_text("duration")) {
                        covered_until = covered_until.max(self.offset);
                        self.offset = op_frac(self.offset - ticks / self.divisions).max(0.0);
                    }
                }
                "forward" => self.forward(child, covered_until)?,
                "direction" => self.direction(child)?,
                "attributes" => self.attributes(child)?,
                "harmony" => self.harmony(child)?,
                "figured-bass" if child.get("print-object") != Some("no") => {
                    let figures = child
                        .find_all("figure")
                        .map(|figure| crate::stream::Figure {
                            number: figure.child_text("figure-number").parse().ok(),
                            prefix: figure.child_text("prefix").to_string(),
                            suffix: figure.child_text("suffix").to_string(),
                        })
                        .collect();
                    let next = element.children[index + 1..]
                        .iter()
                        .find(|item| matches!(item.tag.as_str(), "note" | "backup" | "forward"));
                    let note = next.filter(|item| item.tag == "note");
                    let length = parse_float(child.child_text("duration"))
                        .or_else(|| note.and_then(|note| parse_float(note.child_text("duration"))))
                        .map(|ticks| op_frac(ticks / self.divisions));
                    self.insert(
                        self.offset,
                        note.map_or(1, |note| staff_number(note).max(1)),
                        StreamElement::FiguredBass {
                            figures,
                            brackets: child.get("parentheses") == Some("yes"),
                            length,
                        },
                    );
                }
                "sound" => {
                    if child.get("tempo").is_some() {
                        let total = self.offset + self.offset_of(child);
                        self.sound_tempo(child, None, staff_number(child), total);
                    }
                }
                "barline" => self.barline(child)?,
                "print" => self.print(child),
                _ => {}
            }
        }
        self.measure.fine_divisions = self.fine_divisions();
        self.resolve_octave_marks();
        self.resolve_wedges();
        Ok(())
    }

    fn fine_divisions(&self) -> Option<i64> {
        (self.divisions > DENOM_LIMIT as FloatType && self.divisions.fract() == 0.0)
            .then_some(self.divisions as i64)
    }

    /// Puts an element into the measure itself.
    fn insert(
        &mut self,
        offset: FloatType,
        staff: i32,
        element: impl Into<StreamElement>,
    ) -> usize {
        let uid = self.part.importer.uid();
        self.measure.items.push(Item {
            // Keep fine direction offsets intact until writing the timing voice.
            offset: if self.fine_divisions().is_some() {
                offset
            } else {
                op_frac(offset)
            },
            seq: self.seq,
            staff,
            uid: Some(uid),
            element: element.into(),
        });
        self.seq += 1;
        uid
    }

    /// music21's `insertInMeasureOrVoice`, for a note, chord or rest.
    fn insert_note(&mut self, source: &Xml, staff: i32, element: StreamElement) -> usize {
        let uid = self.part.importer.uid();
        let item = Item {
            offset: self.offset,
            seq: self.seq,
            staff: if staff == NO_STAFF { 1 } else { staff },
            uid: Some(uid),
            element,
        };
        self.seq += 1;
        if self.use_voices {
            let written = source.child_text("voice");
            let voice = if written.is_empty() {
                self.last_voice.clone().unwrap_or_else(|| "1".to_string())
            } else {
                self.last_voice = Some(written.to_string());
                written.to_string()
            };
            if let Some(found) = self.measure.voices.iter_mut().find(|held| held.id == voice) {
                found.items.push(item);
                return uid;
            }
        }
        self.measure.items.push(item);
        uid
    }

    /// music21's `parseMeasureAttributes` and `parseMeasureNumbers`.
    fn measure_attributes(&mut self) {
        self.measure.hidden = yes(self.element.get("implicit"));
        self.measure.width = self.element.get("width").map(StyleValue::read);
        let raw = self.element.get("number").unwrap_or("");
        // music21's `getNumFromStr`: the digits, and whatever is left.
        let digits: String = raw.chars().filter(char::is_ascii_digit).collect();
        let rest: String = raw.chars().filter(|c| !c.is_ascii_digit()).collect();
        if let Ok(number) = digits.parse::<IntegerType>() {
            self.measure.number = number;
        }
        if !rest.is_empty() {
            self.measure.suffix = Some(rest);
        }
        let last = self.part.last_measure_number;
        if self.measure.suffix.as_deref() == Some("X")
            && Some(self.measure.number) != last.checked_add(1)
        {
            let mut suffix = format!("X{}", self.measure.number);
            if let Some(before) = &self.part.last_number_suffix {
                suffix = format!("{before}{suffix}");
            }
            self.measure.number = last;
            self.measure.suffix = Some(suffix);
        }
    }

    /// music21's `updateVoiceInformation`: a measure naming more than one
    /// voice holds a voice for each.
    fn voice_information(&mut self) {
        let ids = voice_ids(self.element);
        if !ids.is_empty() {
            self.measure.voices = ids
                .into_iter()
                .map(|id| VoiceIr {
                    id,
                    items: Vec::new(),
                })
                .collect();
            self.use_voices = true;
        }
    }

    /// music21's `xmlToOffset`.
    fn offset_of(&self, element: &Xml) -> FloatType {
        parse_float(element.child_text("offset")).map_or(0.0, |ticks| ticks / self.divisions)
    }

    /// music21's `xmlForward`.
    fn forward(&mut self, element: &'x Xml, covered_until: FloatType) -> Result<()> {
        let Some(ticks) = parse_float(element.child_text("duration")) else {
            return Ok(());
        };
        let change = op_frac(ticks / self.divisions);
        let end = op_frac(self.offset + change);
        // After a backup the cursor can traverse music already written.
        // An unassigned forward there belongs to no particular voice.
        // The next note's offset supplies its gap, even across staff changes.
        let cursor_only = end <= covered_until + 1e-9
            && element.child_text("voice").is_empty()
            && staff_number(element) == NO_STAFF;
        if change > 0.0 && !cursor_only {
            let mut rest = Rest::new(Duration::new(change)?);
            rest.set_hidden(true);
            let seq = self.seq;
            self.insert_note(element, staff_number(element), rest.into());
            if self.part.importer.finale {
                self.finale_forward = Some(seq);
            }
        }
        self.offset = end;
        Ok(())
    }

    /// music21's `parseAttributesTag`.
    fn attributes(&mut self, attributes: &'x Xml) -> Result<()> {
        for child in &attributes.children {
            match child.tag.as_str() {
                "time" => {
                    if let Some(meter) = time_signature(child)? {
                        self.insert(self.offset, staff_number(child), meter);
                    }
                }
                "clef" => {
                    let clef = clef_of(child)?;
                    let staff = staff_number(child);
                    self.insert(self.offset, staff, clef.clone());
                    self.part.last_clefs.retain(|(held, _)| *held != staff);
                    self.part.last_clefs.push((staff, clef));
                }
                "key" => {
                    let key = key_signature(child)?;
                    self.insert(self.offset, staff_number(child), key);
                }
                "divisions" => {
                    if let Some(divisions) = parse_float(child.stripped()) {
                        self.divisions = op_frac(divisions);
                    }
                }
                "staves" => {
                    if let Some(staves) = parse_int(child.stripped()) {
                        self.staves = staves;
                    }
                }
                "transpose" => {
                    // Preserve the beat and staff before splitting a multi-staff part.
                    let staff = staff_number(child);
                    let interval = transpose_interval(child)?;
                    let active = &mut self.part.transpositions;
                    if staff == NO_STAFF && active.keys().any(|key| *key != NO_STAFF) {
                        active.clear();
                    }
                    if active
                        .get(&staff)
                        .or_else(|| active.get(&NO_STAFF))
                        .is_some_and(|last| last.directed_name() == interval.directed_name())
                    {
                        continue;
                    }
                    active.insert(staff, interval.clone());
                    let mut instrument = self.part.instrument.clone();
                    instrument.set_transposition(Some(interval));
                    self.insert(self.offset, staff, instrument);
                }
                "staff-details" => self.staff_details(child),
                "measure-style" => self.measure_style(child)?,
                _ => {}
            }
        }
        Ok(())
    }

    /// music21's `handleMeasureStyle`: a rest of several measures, which
    /// takes the next so many rests the part reads. Its font is the page's.
    fn measure_style(&mut self, style: &'x Xml) -> Result<()> {
        let Some(multiple) = style.find("multiple-rest") else {
            return Ok(());
        };
        let count = parse_int(multiple.stripped()).ok_or_else(|| {
            import_error(format!(
                "invalid literal for int() with base 10: '{}'",
                multiple.stripped()
            ))
        })?;
        self.part.end_multi_rest();
        let mut building = Building::new(SpannerKind::MultiMeasureRest, None);
        building.use_symbols = multiple.get("use-symbols") == Some("yes");
        self.part.importer.state.spanners.push(building);
        self.part.multi_rest = Some(self.part.importer.state.spanners.len() - 1);
        self.part.multi_rests_left = i64::from(count);
        Ok(())
    }

    /// music21's `xmlPrint`: a page layout where the print starts a page or
    /// says how one is laid out, a system layout where it starts a system,
    /// says how one is laid out, or does not concern a page, and a staff
    /// layout for each numbered staff it lays out.
    fn print(&mut self, print: &'x Xml) {
        let says = |name: &str| print.get(name).is_some_and(|value| value != "no");
        let page = says("new-page")
            || print.get("page-number").is_some()
            || print.find("page-layout").is_some();
        let system = says("new-system") || print.find("system-layout").is_some();
        if page {
            let read = print_page_layout(print);
            self.insert(0.0, NO_STAFF, StreamElement::Layout(Layout::Page(read)));
        }
        if system || !page {
            let read = print_system_layout(print);
            self.insert(0.0, NO_STAFF, StreamElement::Layout(Layout::System(read)));
        }
        for written in print.find_all("staff-layout") {
            let read = staff_layout(written);
            let key = (read.staff_number.unwrap_or(1), self.offset);
            // music21 keeps it to be added to before knowing whether it is
            // put anywhere: one with no number is not, and details for its
            // staff added to it are lost with it.
            let Some(number) = read.staff_number else {
                self.staff_layouts.push((key, None));
                continue;
            };
            let uid = self.insert(
                0.0,
                i32::try_from(number).unwrap_or(NO_STAFF),
                StreamElement::Layout(Layout::Staff(read)),
            );
            self.staff_layouts.push((key, Some(uid)));
        }
        if let Some(numbering) = print.find("measure-numbering") {
            self.measure.measure_numbering = numbering.text().map(str::to_string);
        }
    }

    /// music21's `handleStaffDetails`: the details of a staff read into the
    /// staff layout already standing for it here, or into a new one.
    fn staff_details(&mut self, details: &'x Xml) {
        let number = details
            .get("number")
            .and_then(|value| value.trim().parse::<i64>().ok());
        let key = (number.unwrap_or(1), self.offset);
        let existing = self
            .staff_layouts
            .iter()
            .rev()
            .find(|(known, _)| known.0 == key.0 && known.1 == key.1)
            .map(|(_, uid)| *uid);
        match existing {
            Some(Some(uid)) => {
                if let Some(item) = self
                    .measure
                    .items
                    .iter_mut()
                    .find(|item| item.uid == Some(uid))
                    && let StreamElement::Layout(Layout::Staff(layout)) = &mut item.element
                {
                    read_staff_details(details, layout);
                }
            }
            // Added to one never put anywhere.
            Some(None) => {}
            None => {
                let mut read = StaffLayout::default();
                read_staff_details(details, &mut read);
                let uid = self.insert(
                    self.offset,
                    staff_number(details),
                    StreamElement::Layout(Layout::Staff(read)),
                );
                self.staff_layouts.push((key, Some(uid)));
            }
        }
    }

    // ----------------------------------------------------------- notes

    /// music21's `xmlToNote`.
    fn note(&mut self, element: &'x Xml, next: Option<&'x Xml>) -> Result<()> {
        if element.find("unpitched").is_some() && !self.part.unpitched.drum_staff {
            self.loss(
                "unpitched",
                "preserved written position and rhythm without assigning a sound to mixed or unresolved percussion",
            );
        }
        let next_is_chord =
            next.is_some_and(|next| next.tag == "note" && next.find("chord").is_some());
        let is_rest = element.find("rest").is_some();
        let mut is_chord = element.find("chord").is_some();
        if next_is_chord {
            is_chord = true;
            let voice = element.child_text("voice");
            if element.find("voice").is_some() && !voice.is_empty() {
                self.last_voice = Some(voice.to_string());
            }
        }

        let mut increment = 0.0;
        if is_chord {
            self.chord_notes.push(element);
            self.chord_lyrics.extend(element.find_all("lyric"));
        } else {
            let staff = staff_number(element);
            let (mut read, uid) = if is_rest {
                self.rests += 1;
                let rest = self.rest(element)?;
                (ReadNote::Rest(rest), None)
            } else {
                self.notes += 1;
                let (read, uid) = self.simple_note(element, true)?;
                (read, Some(uid))
            };
            let lyrics = lyrics_from(element.find_all("lyric"))?;
            let element_value: StreamElement = match &mut read {
                ReadNote::Rest(rest) => {
                    *rest.lyrics_mut() = lyrics;
                    rest.clone().into()
                }
                ReadNote::Note(note) => {
                    *note.lyrics_mut() = lyrics;
                    note.clone().into()
                }
                ReadNote::Unpitched(stroke) => {
                    *stroke.written_mut().lyrics_mut() = lyrics;
                    stroke.clone().into()
                }
            };
            increment = element_value.quarter_length();
            let placed = self.insert_note(element, staff, element_value);
            match uid {
                // The note was known to its spanners by a number of its own
                // before it had a place.
                Some(early) => self.rename(early, placed),
                None => self.free_pending(placed),
            }
            if is_rest {
                self.part.take_multi_rest(placed);
                self.rest_spanners(element, placed)?;
            }
            self.last_note = Some(placed);
        }

        if !self.chord_notes.is_empty() && !next_is_chord {
            let members = std::mem::take(&mut self.chord_notes);
            let lyrics = lyrics_from(std::mem::take(&mut self.chord_lyrics).into_iter())?;
            let (chord, member_uids) = self.chord(&members, lyrics)?;
            increment = chord.quarter_length();
            let source = members
                .iter()
                .find(|member| member.find("voice").is_some())
                .copied()
                .unwrap_or(element);
            let placed = self.insert_note(source, staff_number(members[0]), chord);
            for early in member_uids {
                self.rename(early, placed);
            }
            self.free_pending(placed);
            self.last_note = Some(placed);
        }

        self.offset = op_frac(self.offset + increment);
        self.finale_forward = None;
        Ok(())
    }

    /// Spanners that knew an element by one number know it by another.
    fn rename(&mut self, from: usize, to: usize) {
        for mark in &mut self.part.engraving_slurs {
            if mark.uid == from {
                mark.uid = to;
            }
        }
        for building in &mut self.part.importer.state.spanners {
            let mut renamed: Vec<usize> = Vec::new();
            for uid in &building.uids {
                let uid = if *uid == from { to } else { *uid };
                if !renamed.contains(&uid) {
                    renamed.push(uid);
                }
            }
            building.uids = renamed;
        }
    }

    /// music21's `freePendingSpannedElementAssignment`.
    fn free_pending(&mut self, uid: usize) {
        let importer = &mut *self.part.importer;
        if let Some(index) = importer.state.pending.pop_front() {
            importer.state.spanners[index].add_first(uid);
        }
    }

    /// music21's `xmlToSimpleNote`: a note or a stroke, known to the
    /// spanners by the number handed back.
    fn simple_note(&mut self, element: &'x Xml, free_spanners: bool) -> Result<(ReadNote, usize)> {
        let duration = self.duration(element)?;
        let mut note = match element.find("unpitched") {
            None => Note::from_pitch(pitch_of(element)?),
            Some(unpitched) => {
                let step = unpitched
                    .child_text("display-step")
                    .chars()
                    .next()
                    .unwrap_or('B');
                let octave = parse_int(unpitched.child_text("display-octave")).unwrap_or(4);
                let mut written = Unpitched::displayed_at(step, octave)?.written().clone();
                if let Some(sound) = self.part.unpitched.resolve(element) {
                    written.set_stored_instrument(sound.instrument.clone());
                    written.drum = sound.drum;
                }
                written
            }
        };
        note.set_duration(duration);

        let beams: Vec<&Xml> = element.find_all("beam").collect();
        if !beams.is_empty() {
            note.set_beams(beams_of(&beams)?);
        }
        if let Some(stem) = element.find("stem") {
            note.set_stem_direction(StemDirection::from_name(stem.stripped())?);
        }
        if let Some(notehead) = element.find("notehead") {
            if let Some(text) = notehead.text().filter(|text| !text.is_empty()) {
                note.set_notehead(Notehead::from_name(text)?);
            }
            if let Some(filled) = notehead.get("filled") {
                note.set_notehead_fill(Some(filled == "yes"));
            }
            if let Some(color) = notehead.get("color") {
                note.set_color(Some(color.to_string()));
            }
            if let Some(parentheses) = notehead.get("parentheses") {
                note.set_notehead_parenthesis(parentheses == "yes");
            }
        }

        let uid = self.part.importer.uid();
        if free_spanners {
            // music21 hands a waiting spanner the note as first read, and a
            // grace note is a copy made after that: the spanner is left
            // holding a note no stream holds.
            let joined = if element.find("grace").is_some() {
                self.part.importer.uid()
            } else {
                uid
            };
            self.free_pending(joined);
        }
        let mut general = General {
            color: note.color().map(str::to_string),
            ..General::default()
        };
        self.general_note(element, &mut general, note.duration().cloned(), uid, false)?;
        note.set_color(general.color);
        note.set_hidden(general.hidden);
        note.no_spacing = general.hidden
            && element.get("print-spacing") == Some("no")
            && element.get("print-dot") != Some("yes")
            && element.get("print-lyric") != Some("yes");
        for tied in element
            .find_all("notations")
            .flat_map(|n| n.find_all("tied"))
        {
            let number = || tied.get("number").unwrap_or("1").to_owned();
            let written = &mut note.written_ties;
            match tied.get("type") {
                Some("start") => written.start = Some(number()),
                Some("stop") => written.stop = Some(number()),
                Some("continue") => {
                    written.stop = Some(number());
                    written.start = Some(number());
                }
                Some("let-ring") => written.ring = true,
                _ => continue,
            }
            written.placement = tie_placement(tied).or(written.placement);
        }
        if let Some(volume) = general.volume {
            note.set_volume(Some(volume));
        }
        note.set_size(general.size);
        note.set_tie(general.tie);
        if let Some(duration) = general.duration {
            note.set_duration(duration);
        }
        *note.articulations_mut() = general.articulations;
        *note.expressions_mut() = general.expressions;

        Ok(if element.find("unpitched").is_some() {
            let mut stroke = Unpitched::new();
            *stroke.written_mut() = note;
            (ReadNote::Unpitched(stroke), uid)
        } else {
            (ReadNote::Note(note), uid)
        })
    }

    /// music21's `xmlToChord`.
    fn chord(
        &mut self,
        members: &[&'x Xml],
        lyrics: Vec<Lyric>,
    ) -> Result<(StreamElement, Vec<usize>)> {
        let mut notes: Vec<(ReadNote, usize)> = Vec::new();
        for member in members {
            notes.push(self.simple_note(member, false)?);
        }
        let percussion = members
            .iter()
            .any(|member| member.find("unpitched").is_some());

        // The chord takes the first note's beams, and each kind of mark
        // once, read off the notes lowest first.
        let mut order: Vec<usize> = (0..notes.len()).collect();
        order.sort_by(|left, right| {
            let ps = |index: &usize| notes[*index].0.written().pitch().ps();
            ps(left).total_cmp(&ps(right))
        });
        let mut articulations: Vec<Articulation> = Vec::new();
        let mut expressions: Vec<Expression> = Vec::new();
        let mut uids = Vec::new();
        for index in order {
            let (read, uid) = &notes[index];
            uids.push(*uid);
            for articulation in read.written().articulations() {
                if !articulation.kind().per_pitch()
                    && articulations
                        .iter()
                        .any(|held| held.kind() == articulation.kind())
                {
                    continue;
                }
                articulations.push(articulation.clone());
            }
            for expression in read.written().expressions() {
                let same = |held: &Expression| match (held, expression) {
                    (Expression::Ornament(left), Expression::Ornament(right)) => {
                        left.kind() == right.kind()
                    }
                    (Expression::Fermata(_), Expression::Fermata(_)) => true,
                    (Expression::Arpeggio(_), Expression::Arpeggio(_)) => true,
                    _ => false,
                };
                if !expressions.iter().any(same) {
                    expressions.push(expression.clone());
                }
            }
        }
        let beams = notes
            .first()
            .map(|(read, _)| read.written().beams().clone())
            .unwrap_or_default();
        let duration = notes
            .first()
            .and_then(|(read, _)| read.written().duration().cloned());
        let stem = notes
            .first()
            .map_or(StemDirection::Unspecified, |(read, _)| {
                read.written().stem_direction()
            });
        for (read, _) in &mut notes {
            let written = read.written_mut();
            // A chord-level list cannot identify which member a fingering
            // belongs to, especially when only some pitches are marked.
            written
                .articulations_mut()
                .retain(|mark| mark.kind().per_pitch());
            written.expressions_mut().clear();
        }
        if let Some((first, _)) = notes.first_mut() {
            first.written_mut().set_beams(Beams::new());
            // A chord's lyrics are kept on its first note.
            *first.written_mut().lyrics_mut() = lyrics;
        }

        let element: StreamElement = if percussion {
            let members: Vec<PercussionNote> = notes
                .into_iter()
                .map(|(read, _)| match read {
                    ReadNote::Unpitched(stroke) => PercussionNote::Unpitched(stroke),
                    ReadNote::Note(note) => PercussionNote::Note(note),
                    ReadNote::Rest(_) => unreachable!("a chord holds no rests"),
                })
                .collect();
            let mut chord = PercussionChord::new(members);
            let written = chord.written_mut();
            if let Some(duration) = duration {
                written.set_duration(duration);
            }
            written.set_beams(beams);
            written.set_stem_direction(stem);
            *written.articulations_mut() = articulations;
            *written.expressions_mut() = expressions;
            chord.into()
        } else {
            let members: Vec<Note> = notes
                .into_iter()
                .map(|(read, _)| match read {
                    ReadNote::Note(note) => note,
                    _ => unreachable!("a chord of pitches holds notes"),
                })
                .collect();
            let mut chord = Chord::new(members);
            if let Some(duration) = duration {
                chord.set_duration(duration);
            }
            chord.set_beams(beams);
            chord.set_stem_direction(stem);
            *chord.articulations_mut() = articulations;
            *chord.expressions_mut() = expressions;
            chord.into()
        };
        Ok((element, uids))
    }

    /// music21's `xmlToRest`.
    fn rest(&mut self, element: &'x Xml) -> Result<Rest> {
        let duration = self.duration(element)?;
        let mut rest = Rest::new(duration);
        let tag = element
            .find("rest")
            .ok_or_else(|| import_error("a rest without a <rest> tag"))?;
        if tag.get("measure") == Some("yes") {
            let written = element.child_text("type");
            if written.is_empty() || matches!(written, "whole" | "breve") {
                rest.set_full_measure(crate::rest::FullMeasure::Yes);
            }
        }
        let step = tag.child_text("display-step");
        if !step.is_empty() {
            let name = format!("{step}{}", tag.child_text("display-octave"));
            let displayed = Pitch::from_name(&name)?;
            let staff = match staff_number(element) {
                NO_STAFF => 1,
                staff => staff,
            };
            let middle = self
                .part
                .last_clefs
                .iter()
                .find(|(held, _)| *held == staff)
                .and_then(|(_, clef)| clef.lowest_line().filter(|_| clef.places_pitches()))
                .map_or(35, |lowest| lowest.saturating_add(4));
            let shift = displayed
                .checked_diatonic_note_number()
                .and_then(|position| position.checked_sub(middle))
                .ok_or_else(|| import_error(format!("a rest shown at {name} is too far off")))?;
            rest.set_step_shift(shift);
        }
        let mut general = General::default();
        let uid = 0;
        self.general_note(
            element,
            &mut general,
            Some(rest.duration().clone()),
            uid,
            true,
        )?;
        rest.set_hidden(general.hidden);
        rest.set_color(general.color);
        rest.set_size(general.size);
        if let Some(duration) = general.duration {
            rest.set_duration(duration);
        }
        *rest.articulations_mut() = general.articulations;
        *rest.expressions_mut() = general.expressions;
        Ok(rest)
    }

    /// The spanners a rest's notations start or stop, which can only be
    /// joined once the rest has a number.
    fn rest_spanners(&mut self, element: &'x Xml, uid: usize) -> Result<()> {
        for notations in element.find_all("notations") {
            self.notation_spanners(notations, uid, element.child_text("voice"), element)?;
        }
        Ok(())
    }

    /// music21's `xmlNoteToGeneralNoteHelper`.
    fn general_note(
        &mut self,
        element: &'x Xml,
        general: &mut General,
        duration: Option<Duration>,
        uid: usize,
        is_rest: bool,
    ) -> Result<()> {
        if let Some(color) = element.get("color") {
            general.color = Some(color.to_string());
        }
        general.hidden = element.get("print-object") == Some("no");
        if !is_rest && let Some(dynamics) = element.get("dynamics").and_then(parse_float) {
            general.volume = Some(Volume::from_velocity_scalar(dynamics * (90.0 / 12700.0))?);
        }
        if element.get("pizzicato") == Some("yes") {
            general
                .articulations
                .push(Articulation::of_kind(ArticulationKind::Pizzicato));
        }
        if let Some(written) = element.find("type")
            && let Some(size) = written.get("size")
        {
            general.size = NoteSize::from_name(size);
        }
        if element.find("tie").is_some() {
            general.tie = tie_of(element);
        }
        let pending = self.pending_dynamic.take();
        if let Some(grace) = element.find("grace") {
            // Grace notes and their main note have equal numeric offsets.
            // Source order distinguishes the two dynamics.
            if let Some((dynamic, voice)) = pending
                && (voice.is_empty() || voice == element.child_text("voice"))
                && let Some(index) = self.measure.items.iter().rposition(|item| {
                    item.uid == Some(dynamic)
                        && item.offset == self.offset
                        && (item.staff == NO_STAFF || item.staff == staff_number(element))
                })
                && let StreamElement::Dynamic(mark) = self.measure.items.remove(index).element
            {
                general
                    .expressions
                    .push(Expression::GraceDynamic(mark.value().to_string()));
            }
            // A grace note is written as an eighth where nothing says.
            let base = duration.unwrap_or_default();
            let mut written = Duration::default();
            written.clear();
            written.set_tuplets(Vec::new());
            for (kind, dots) in base.components() {
                written.add_duration_tuple(kind, dots);
            }
            let unsaid = base.components().is_empty();
            if unsaid {
                written.add_duration_tuple(DurationType::Eighth, 0);
            }
            let mut value = written.grace_duration();
            let mut marks = Grace::new();
            marks.set_value_unsaid(unsaid);
            marks.set_slash(matches!(grace.get("slash"), Some("yes") | None));
            let share = |name: &str| {
                grace
                    .get(name)
                    .and_then(|value| value.parse::<FloatType>().ok())
                    .map(|percent| percent / 100.0)
            };
            marks.set_steal_time_previous(share("steal-time-previous"));
            marks.set_steal_time_following(share("steal-time-following"));
            value.set_grace(Some(marks));
            general.duration = Some(value);
        }
        for notations in element.find_all("notations") {
            self.notations(notations, general)?;
            if !is_rest {
                self.notation_spanners(notations, uid, element.child_text("voice"), element)?;
            }
        }
        Ok(())
    }

    /// music21's `xmlToDuration`.
    fn duration(&mut self, element: &'x Xml) -> Result<Duration> {
        let quarter_length = match element.find("duration") {
            Some(duration) => {
                let ticks = parse_float(duration.stripped())
                    .ok_or_else(|| import_error("a <duration> that is not a number"))?;
                op_frac(ticks / self.divisions)
            }
            None => 0.0,
        };
        let written = element.child_text("type");
        if written.is_empty() {
            // Some rests say how long they last and nothing else.
            return Duration::new(quarter_length);
        }
        let kind = duration_type(written)?;
        let dots = element.find_all("dot").count() as u32;
        let tuplets = if element.find("time-modification").is_some() {
            self.tuplets(element)?
        } else {
            Vec::new()
        };
        if kind.quarter_length_with_dots(dots) == quarter_length && tuplets.is_empty() {
            return Duration::new(quarter_length);
        }
        // Made from the length first, as music21 makes it, so its writing
        // counts as worked out even with the written value put in its place.
        let mut duration = Duration::new(quarter_length)?;
        duration.clear();
        duration.set_tuplets(Vec::new());
        duration.add_duration_tuple(kind, dots);
        duration.set_tuplets(tuplets);
        if (duration.quarter_length() - quarter_length).abs() > 1e-7 {
            // Grace notes and full-measure rests can legitimately have
            // different written and elapsed lengths.
            if element.find("duration").is_some()
                && element.find("grace").is_none()
                && element
                    .find("rest")
                    .is_none_or(|r| r.get("measure") != Some("yes"))
            {
                self.loss(
                    "duration",
                    "Written note value differs from the encoded duration and may change playback timing",
                );
            }
            duration.set_linked(false);
            duration.set_quarter_length(quarter_length)?;
        }
        Ok(duration)
    }

    /// music21's `xmlToTuplets`.
    fn tuplets(&mut self, element: &'x Xml) -> Result<Vec<Tuplet>> {
        let modification = element
            .find("time-modification")
            .ok_or_else(|| import_error("Note without time-modification in xmlToTuplets"))?;
        let count = |tag: &str, fallback: u32| {
            parse_int(modification.child_text(tag)).map_or(fallback, |value| value.max(1) as u32)
        };
        let normal_type = match modification.child_text("normal-type") {
            "" => element.child_text("type"),
            written => written,
        };
        let kind = duration_type(normal_type)?;
        let dots = modification.find_all("normal-dot").count() as u32;
        let time_mod = Tuplet::new(
            count("actual-notes", 3),
            count("normal-notes", 2),
            kind,
            dots,
        );

        let notations = element.find("notations");
        if notations.is_none() {
            self.part.active_tuplets[0] = Some(time_mod);
        }
        // Printed and active tuplets divide the combined time modification.
        // Reduce exactly before checking the size of the residual counts.
        let multiplier = |tuplet: &Tuplet| -> Result<num::BigRational> {
            let ratio = tuplet.multiplier();
            let numerator = *ratio.numer().unwrap_or(&0);
            let denominator = *ratio.denom().unwrap_or(&0);
            if numerator == 0 || denominator == 0 {
                return Err(import_error("invalid tuplet ratio"));
            }
            Ok(num::BigRational::new(numerator.into(), denominator.into()))
        };
        let combined = multiplier(&time_mod)?;
        let mut remaining = combined.clone();
        let mut returned: [Option<Tuplet>; 8] = Default::default();
        let ratio_counts = |ratio: &num::BigRational| -> Result<Tuplet> {
            let too_large = |_| import_error("nested tuplet ratio is too large");
            let actual = u32::try_from(ratio.denom()).map_err(too_large)?;
            let normal = u32::try_from(ratio.numer()).map_err(too_large)?;
            Ok(Tuplet::ratio(actual, normal))
        };
        let mut to_remove: Vec<usize> = Vec::new();
        let mut to_stop: Vec<usize> = Vec::new();

        if let Some(notations) = notations {
            for written in notations.find_all("tuplet") {
                let index = written
                    .get("number")
                    .and_then(parse_int)
                    .map_or(1, |number| number.clamp(0, 6) as usize);
                let tuplet_type = written.get("type");
                if tuplet_type == Some("stop") {
                    if self.part.active_tuplets[index].is_some() {
                        if let Some(held) = &mut returned[index] {
                            held.set_tuplet_type(Some(TupletType::StartStop));
                        }
                        to_remove.push(index);
                        to_stop.push(index);
                    }
                    continue;
                }
                let actual = written.find("tuplet-actual");
                let normal = written.find("tuplet-normal");
                let mut tuplet = match (actual, normal) {
                    (Some(actual), Some(normal)) => {
                        let number = |side: &Xml, fallback: u32| {
                            parse_int(side.child_text("tuplet-number"))
                                .map_or(fallback, |value| value.max(1) as u32)
                        };
                        let mut tuplet = Tuplet::ratio(number(actual, 3), number(normal, 2));
                        let side = |side: &Xml| -> Result<Option<(DurationType, u32)>> {
                            match side.find("tuplet-type") {
                                Some(written) if written.text().is_some() => Ok(Some((
                                    duration_type(written.stripped())?,
                                    side.find_all("tuplet-dot").count() as u32,
                                ))),
                                _ => Ok(None),
                            }
                        };
                        if let Some(value) = side(actual)? {
                            tuplet.set_duration_actual(Some(value));
                        }
                        if let Some(value) = side(normal)? {
                            tuplet.set_duration_normal(Some(value));
                        }
                        tuplet
                    }
                    _ => {
                        // time-modification includes every open layer. Infer
                        // just the new one when a printed side is missing.
                        let mut local = remaining.clone();
                        for (level, active) in self.part.active_tuplets.iter().enumerate().skip(1) {
                            if level != index
                                && returned[level].is_none()
                                && let Some(outer) = active
                            {
                                local /= multiplier(outer)?;
                            }
                        }
                        if local == combined {
                            time_mod
                        } else {
                            ratio_counts(&local)?
                        }
                    }
                };
                tuplet.set_tuplet_type(match tuplet_type {
                    Some("start") => Some(TupletType::Start),
                    Some("startStop") => Some(TupletType::StartStop),
                    _ => None,
                });
                let bracket = written.get("bracket");
                if let Some(bracket) = bracket {
                    tuplet.set_bracket(if bracket == "yes" {
                        TupletBracket::Bracket
                    } else {
                        TupletBracket::None
                    });
                }
                let show_number = written.get("show-number");
                if show_number == Some("none") {
                    tuplet.set_actual_show(None);
                    if bracket.is_none() {
                        tuplet.set_bracket(TupletBracket::None);
                    }
                } else if show_number == Some("both") {
                    tuplet.set_normal_show(Some(TupletShow::Number));
                }
                let both_or_type = |shown: Option<TupletShow>| {
                    Some(if shown.is_some() {
                        TupletShow::Both
                    } else {
                        TupletShow::Type
                    })
                };
                if written.get("show-type") == Some("actual") {
                    tuplet.set_actual_show(both_or_type(tuplet.actual_show()));
                } else if show_number == Some("both") {
                    tuplet.set_actual_show(both_or_type(tuplet.actual_show()));
                    tuplet.set_normal_show(both_or_type(tuplet.normal_show()));
                }
                if written.get("line-shape") == Some("curved") {
                    tuplet.set_bracket(TupletBracket::Slur);
                }
                tuplet.set_placement(placement_of(written));
                remaining /= multiplier(&tuplet)?;
                returned[index] = Some(tuplet);
                if tuplet.tuplet_type() == Some(TupletType::StartStop) {
                    to_remove.push(index);
                }
                self.part.active_tuplets[index] = Some(tuplet);
            }
        }

        for (index, (slot, active)) in returned
            .iter_mut()
            .zip(&self.part.active_tuplets)
            .enumerate()
            .skip(1)
        {
            let Some(active) = active else {
                continue;
            };
            if slot.is_some() {
                continue;
            }
            let mut copy = *active;
            copy.set_tuplet_type(if to_stop.contains(&index) {
                Some(TupletType::Stop)
            } else {
                None
            });
            remaining /= multiplier(&copy)?;
            *slot = Some(copy);
        }
        if remaining.numer() != remaining.denom() {
            let mut remainder = ratio_counts(&remaining)?;
            remainder.set_duration_normal(time_mod.duration_normal());
            remainder.set_duration_actual(time_mod.duration_actual());
            returned[7] = Some(remainder);
        }
        for index in to_remove {
            self.part.active_tuplets[index] = None;
        }
        Ok(returned.into_iter().flatten().collect())
    }

    // ------------------------------------------------------- notations

    /// music21's `xmlNotations`, apart from the spanners.
    fn notations(&mut self, notations: &'x Xml, general: &mut General) -> Result<()> {
        for mark in &notations.children {
            match mark.tag.as_str() {
                "non-arpeggiate" => self.loss("non-arpeggiate", "arpeggio bracket omitted"),
                "arpeggiate" if mark.get("number").is_some() || mark.get("direction").is_some() => {
                    self.loss("arpeggiate", "directed or cross-staff arpeggio omitted")
                }
                _ => {}
            }
        }
        for technical in notations.find_all("technical") {
            for mark in &technical.children {
                let supported = match mark.tag.as_str() {
                    "up-bow" | "down-bow" | "open-string" | "thumb-position" | "stopped"
                    | "snap-pizzicato" => true,
                    "fingering" | "string" => matches!(parse_int(mark.stripped()), Some(0..=9)),
                    _ => false,
                };
                if !supported {
                    self.loss("technical", "some playing techniques omitted");
                }
                if let Some(read) = technical_of(mark, self.divisions) {
                    general.articulations.push(read);
                }
            }
        }
        for articulations in notations.find_all("articulations") {
            for mark in &articulations.children {
                if !matches!(
                    mark.tag.as_str(),
                    "accent"
                        | "strong-accent"
                        | "staccato"
                        | "staccatissimo"
                        | "spiccato"
                        | "tenuto"
                        | "detached-legato"
                        | "breath-mark"
                        | "caesura"
                ) {
                    self.loss("articulations", "some articulations omitted");
                }
                if let Some(read) = articulation_of(mark) {
                    general.articulations.push(read);
                }
            }
        }
        for written in notations.find_all("fermata") {
            let mut fermata = Fermata::new();
            match written.get("type") {
                Some("upright") => fermata.set_fermata_type(FermataType::Upright),
                Some("inverted") => fermata.set_fermata_type(FermataType::Inverted),
                _ => {}
            }
            let shape = written.stripped();
            if !shape.is_empty() {
                fermata.set_shape(Some(shape.to_string()));
            }
            general.expressions.push(fermata.into());
        }
        for tag in ["arpeggiate", "non-arpeggiate"] {
            for written in notations.find_all(tag) {
                let kind = if tag == "non-arpeggiate" {
                    ArpeggioType::NonArpeggio
                } else {
                    ArpeggioType::from_name(written.get("direction").unwrap_or("normal"))?
                };
                match written.get("number") {
                    None => general.expressions.push(Expression::Arpeggio(kind)),
                    Some(number) => general.arpeggio_spanners.push((number.to_string(), kind)),
                }
            }
        }
        let mut latest: Option<usize> = None;
        for ornaments in notations.find_all("ornaments") {
            for mark in &ornaments.children {
                match mark.tag.as_str() {
                    "tremolo" if matches!(mark.get("type"), Some("start" | "stop")) => {
                        self.loss("tremolo", "two-note tremolo omitted")
                    }
                    "accidental-mark" => {
                        self.loss("accidental-mark", "ornament accidental omitted")
                    }
                    "delayed-turn" | "delayed-inverted-turn" => {
                        self.loss("delayed-turn", "turn printed without delay")
                    }
                    "other-ornament" | "vertical-turn" | "inverted-vertical-turn" => {
                        self.loss("ornaments", "some ornaments omitted")
                    }
                    _ => {}
                }
                if mark.tag == "accidental-mark" {
                    let Some(index) = latest else {
                        continue;
                    };
                    let mut accidental = accidental_of(mark)?;
                    accidental.set_display_status(Some(true));
                    if let Expression::Ornament(ornament) = &mut general.expressions[index] {
                        ornament.set_accidental_mark(
                            accidental,
                            mark.get("placement") == Some("below"),
                        );
                    }
                    continue;
                }
                let kind = match mark.tag.as_str() {
                    "trill-mark" => OrnamentKind::Trill,
                    "turn" | "delayed-turn" => OrnamentKind::Turn,
                    "inverted-turn" | "delayed-inverted-turn" => OrnamentKind::InvertedTurn,
                    "shake" => OrnamentKind::Shake,
                    "mordent" => OrnamentKind::Mordent,
                    "inverted-mordent" => OrnamentKind::InvertedMordent,
                    "schleifer" => OrnamentKind::Schleifer,
                    "other-ornament" => OrnamentKind::Ornament,
                    "tremolo" => {
                        if matches!(mark.get("type"), Some("start" | "stop")) {
                            continue;
                        }
                        OrnamentKind::Tremolo
                    }
                    _ => continue,
                };
                let mut ornament = Ornament::of_kind(kind);
                match mark.tag.as_str() {
                    "delayed-turn" | "delayed-inverted-turn" => {
                        ornament.set_delay(OrnamentDelay::Default);
                    }
                    "turn" | "inverted-turn" => ornament.set_delay(OrnamentDelay::NoDelay),
                    "tremolo" => {
                        ornament.set_number_of_marks(tremolo_marks(mark)?)?;
                    }
                    _ => {}
                }
                if mark.tag != "tremolo" {
                    if let Some(placement) = mark.get("placement") {
                        ornament.set_placement(Some(placement.to_string()));
                    }
                    latest = Some(general.expressions.len());
                }
                general.expressions.push(ornament.into());
            }
        }
        Ok(())
    }

    /// music21's `xmlNotationsToSpanners` and the arpeggios across chords.
    fn notation_spanners(
        &mut self,
        notations: &'x Xml,
        uid: usize,
        voice: &str,
        element: &'x Xml,
    ) -> Result<()> {
        for tag in ["arpeggiate", "non-arpeggiate"] {
            for written in notations.find_all(tag) {
                let Some(number) = written.get("number") else {
                    continue;
                };
                let kind = if tag == "non-arpeggiate" {
                    ArpeggioType::NonArpeggio
                } else {
                    ArpeggioType::from_name(written.get("direction").unwrap_or("normal"))
                        .unwrap_or(ArpeggioType::Normal)
                };
                // A number tells apart arpeggios struck together, which may
                // cross staves but not parts.
                let key = (
                    number.to_string(),
                    op_frac(self.part.last_measure_offset + self.offset),
                );
                let found = self
                    .part
                    .arpeggios
                    .iter()
                    .find(|(held, _)| *held == key)
                    .map(|(_, index)| *index);
                let spanners = &mut self.part.importer.state.spanners;
                let index = found.unwrap_or_else(|| {
                    let mut building = Building::new(SpannerKind::ArpeggioMark, Some(number));
                    building.arpeggio = kind;
                    spanners.push(building);
                    spanners.len() - 1
                });
                if found.is_none() {
                    self.part.arpeggios.push((key, index));
                }
                self.part.importer.state.spanners[index].add(uid);
            }
        }
        for ornaments in notations.find_all("ornaments") {
            for mark in &ornaments.children {
                match mark.tag.as_str() {
                    "wavy-line" => {
                        self.note_line(mark, element, uid, ornaments.find("trill-mark"))?;
                    }
                    // music21's `xmlToTremolo`: a tremolo that starts or
                    // stops is one between notes.
                    "tremolo" if matches!(mark.get("type"), Some("start" | "stop")) => {
                        let index = self.one_spanner(mark, uid, SpannerKind::TremoloSpanner);
                        self.part.importer.state.spanners[index].marks = tremolo_marks(mark)?;
                    }
                    _ => {}
                }
            }
        }
        for slur in notations.find_all("slur") {
            if let Some(kind @ ("start" | "stop")) = slur.get("type") {
                self.part.engraving_slurs.push(EngravingSlurMark {
                    time: op_frac(self.part.last_measure_offset + self.offset),
                    uid,
                    number: slur.get("number").map(str::to_owned),
                    voice: if voice.is_empty() {
                        self.last_voice.as_deref().unwrap_or("1")
                    } else {
                        voice
                    }
                    .to_owned(),
                    pitch: if element.find("pitch").is_some() {
                        Some(pitch_of(element)?)
                    } else {
                        None
                    },
                    start: kind == "start",
                    placement: placement_of(slur),
                    line_type: slur.get("line-type").map(str::to_owned),
                });
            }
        }
        for mark in &notations.children {
            if matches!(mark.tag.as_str(), "glissando" | "slide") {
                self.note_line(mark, element, uid, None)?;
            }
        }
        Ok(())
    }

    /// music21's `xmlOneSpanner`: the open spanner of a kind and number, or
    /// a new one.
    fn one_spanner(&mut self, element: &Xml, target: usize, kind: SpannerKind) -> usize {
        let id = element.get("number");
        let spanners = &mut self.part.importer.state.spanners;
        let found = spanners
            .iter()
            .position(|held| held.kind == kind && !held.complete && held.id_local.as_deref() == id);
        let index = match found {
            Some(index) => index,
            None => {
                let mut building = Building::new(kind, id);
                if let Some(placement) = placement_of(element) {
                    building.placement = Some(placement);
                }
                spanners.push(building);
                spanners.len() - 1
            }
        };
        spanners[index].add(target);
        if element.get("type") == Some("stop") {
            spanners[index].complete = true;
        }
        index
    }

    // ------------------------------------------------------ directions

    /// music21's `xmlDirection`.
    fn direction(&mut self, direction: &'x Xml) -> Result<()> {
        let total = self.offset_of(direction) + self.offset;
        let staff = staff_number(direction);
        let mut metronome_added = false;
        for direction_type in direction.find_all("direction-type") {
            for specific in &direction_type.children {
                self.direction_type(specific, direction, staff, total)?;
                if specific.tag == "metronome" {
                    metronome_added = true;
                }
            }
        }
        if !metronome_added
            && let Some(sound) = direction
                .find_all("sound")
                .find(|sound| sound.get("tempo").is_some())
        {
            self.sound_tempo(sound, Some(direction), staff, total);
        }
        Ok(())
    }

    /// music21's `setSoundTempo`: how fast the music is played, where no
    /// mark says.
    fn sound_tempo(&mut self, sound: &Xml, direction: Option<&Xml>, staff: i32, total: FloatType) {
        let Some(tempo) = sound.get("tempo").and_then(sound_tempo) else {
            return;
        };
        let mut mark = MetronomeMark::default().with_number_sounding(tempo);
        if let Some(direction) = direction {
            mark.set_placement(placement_of(direction));
        }
        self.insert(total, staff, mark);
    }

    /// music21's `setDirectionInDirectionType`.
    fn direction_type(
        &mut self,
        specific: &'x Xml,
        direction: &'x Xml,
        staff: i32,
        total: FloatType,
    ) -> Result<()> {
        match specific.tag.as_str() {
            "dynamics" => {
                for written in &specific.children {
                    let text = match (written.tag.as_str(), written.stripped()) {
                        ("other-dynamic", text) if !text.is_empty() => text,
                        (tag, _) => tag,
                    };
                    let mut dynamic = Dynamic::new(text);
                    dynamic.set_placement(placement_of(direction));
                    let uid = self.insert(total, staff, dynamic);
                    self.pending_dynamic = Some((uid, direction.child_text("voice").to_string()));
                }
            }
            "octave-shift" => self.octave_marks.push(ottava::Mark {
                staff: staff.max(1),
                voice: direction.child_text("voice"),
                offset: self.offset,
                element: specific,
            }),
            "wedge" => self.wedge_marks.push(wedge::Mark {
                staff: staff.max(1),
                voice: direction.child_text("voice"),
                offset: total,
                seq: self.seq,
                placement: placement_of(direction).or_else(|| placement_of(specific)),
                element: specific,
            }),
            "bracket" | "dashes" | "pedal" => {
                match specific.tag.as_str() {
                    "bracket" => self.loss("bracket", "direction bracket omitted"),
                    "dashes" => self.loss("dashes", "dashed line omitted"),
                    _ => {}
                }
                let sustain_stop = specific.tag == "pedal"
                    && specific.get("type") == Some("stop")
                    && self
                        .part
                        .importer
                        .state
                        .spanners
                        .iter()
                        .find(|s| {
                            s.kind == SpannerKind::PedalMark
                                && !s.complete
                                && s.id_local.as_deref() == specific.get("number")
                        })
                        .is_some_and(|s| s.pedal.pedal_type == Some(PedalType::Sustain));
                // music21 warns and carries on when one cannot be read.
                if let Ok(made) = self.direction_spanners(specific, staff, total) {
                    if specific.tag == "pedal" {
                        let kind = match specific.get("type") {
                            Some("start") => Some(PedalBoundary::Start),
                            Some("stop") if sustain_stop => Some(PedalBoundary::Stop),
                            _ => None,
                        };
                        if let Some(kind) = kind {
                            self.insert(total, staff, StreamElement::PedalBoundary(kind));
                        }
                    }
                    for index in made {
                        let building = &mut self.part.importer.state.spanners[index];
                        if let Some(placement) = placement_of(specific) {
                            building.placement = Some(placement);
                        }
                        if let Some(line_type) = specific.get("line-type") {
                            building.line_type = Some(line_type.to_string());
                        }
                    }
                }
            }
            "coda" | "segno" => {
                let kind = if specific.tag == "segno" {
                    RepeatExpressionKind::Segno
                } else {
                    RepeatExpressionKind::Coda
                };
                self.insert(total, staff, RepeatExpression::new(kind));
            }
            "rehearsal" => {
                // music21's `xmlToRehearsalMark`.
                let mut mark = RehearsalMark::new(specific.stripped());
                if let Some(enclosure) = specific.get("enclosure") {
                    let lower = enclosure.to_lowercase();
                    if !ENCLOSURES.contains(&lower.as_str()) {
                        return Err(import_error(format!(
                            "Not a supported enclosure: '{enclosure}'"
                        )));
                    }
                    mark.set_enclosure(Some(lower));
                }
                mark.set_placement(placement_of(direction));
                self.insert(total, staff, mark);
            }
            "metronome" => {
                let tempo = metronome(specific, placement_of(direction))?;
                if specific.find("per-minute").is_some()
                    && matches!(&tempo, StreamElement::MetronomeMark(mark) if mark.number().is_none())
                {
                    self.loss(
                        "per-minute",
                        "Could not preserve the metronome marking as a numeric tempo",
                    );
                }
                self.insert(total, staff, tempo);
            }
            "words" => {
                let text = specific.stripped();
                let placement = placement_of(direction);
                // Words that say where to go next are a repeat mark.
                let repeat = RepeatExpressionKind::ALL
                    .into_iter()
                    .find(|kind| RepeatExpression::new(*kind).is_valid_text(text));
                match repeat {
                    Some(kind) => {
                        let mut mark = RepeatExpression::new(kind);
                        mark.set_text(text);
                        // The words are placed, not the mark: one drawn as
                        // its sign, a coda or a segno, stands where music21
                        // puts a sign whatever side its words were on.
                        if !mark.use_symbol() {
                            mark.set_placement(placement);
                        }
                        self.insert(total, staff, mark);
                    }
                    None => {
                        let mut words = TextExpression::new(text);
                        words.set_placement(placement);
                        self.insert(total, staff, words);
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// music21's `xmlDirectionTypeToSpanners`. Hands back the spanners it
    /// started.
    fn direction_spanners(
        &mut self,
        element: &'x Xml,
        staff: i32,
        total: FloatType,
    ) -> Result<Vec<usize>> {
        let last = self.last_note;
        let id = element.get("number");
        let mut made = Vec::new();
        let open = |spanners: &[Building], wanted: &dyn Fn(SpannerKind) -> bool| {
            spanners.iter().position(|held| {
                wanted(held.kind) && !held.complete && held.id_local.as_deref() == id
            })
        };
        match element.tag.as_str() {
            "bracket" | "dashes" => {
                let dashes = element.tag == "dashes";
                let tick = || -> Result<LineEnd> {
                    match element.get("line-end") {
                        Some(name) => LineEnd::from_name(name),
                        None => Ok(LineEnd::Down),
                    }
                };
                let height = element.get("end-length").and_then(parse_float);
                let SpannerState {
                    spanners, pending, ..
                } = &mut self.part.importer.state;
                match element.get("type") {
                    Some("start") => {
                        let mut building = Building::new(SpannerKind::Line, id);
                        if dashes {
                            building.ends.start = LineEnd::None;
                            building.line_type = Some("dashed".to_string());
                        } else {
                            building.ends.start_height = height;
                            building.ends.start = tick()?;
                            if let Some(line_type) = element.get("line-type") {
                                building.line_type = Some(line_type.to_string());
                            }
                        }
                        spanners.push(building);
                        pending.push_back(spanners.len() - 1);
                        made.push(spanners.len() - 1);
                    }
                    Some("stop") => {
                        let Some(index) = open(spanners, &|kind| kind == SpannerKind::Line) else {
                            return Ok(made);
                        };
                        let building = &mut spanners[index];
                        building.complete = true;
                        if dashes {
                            building.ends.end = LineEnd::None;
                            building.line_type = Some("dashed".to_string());
                        } else {
                            building.ends.end = tick()?;
                            if height.is_some() {
                                building.ends.end_height = height;
                            }
                            if let Some(line_type) = element.get("line-type") {
                                building.line_type = Some(line_type.to_string());
                            }
                        }
                        if let Some(last) = last {
                            building.add(last);
                        }
                    }
                    other => {
                        return Err(import_error(format!(
                            "unidentified mxType of mxBracket: {other:?}"
                        )));
                    }
                }
            }
            "pedal" => {
                let SpannerState {
                    spanners, pending, ..
                } = &mut self.part.importer.state;
                match element.get("type") {
                    Some(kind @ ("start" | "sostenuto")) => {
                        let mut building = Building::new(SpannerKind::PedalMark, id);
                        building.pedal.pedal_type = Some(if kind == "start" {
                            PedalType::Sustain
                        } else {
                            PedalType::Sostenuto
                        });
                        if element.get("line") == Some("yes") {
                            building.pedal.form = Some(PedalForm::Line);
                        } else if element.get("line") == Some("no")
                            || element.get("sign") == Some("yes")
                        {
                            building.pedal.form = Some(PedalForm::Symbol);
                        }
                        building.pedal.abbreviated = element.get("abbreviated") == Some("yes");
                        spanners.push(building);
                        pending.push_back(spanners.len() - 1);
                        self.pedal_starts.push((spanners.len() - 1, total));
                        made.push(spanners.len() - 1);
                    }
                    Some(kind @ ("continue" | "stop" | "discontinue" | "resume" | "change")) => {
                        let index = open(spanners, &|kind| kind == SpannerKind::PedalMark)
                            .ok_or_else(|| import_error("Error in getting PedalMark"))?;
                        match kind {
                            "stop" => {
                                spanners[index].complete = true;
                                if let Some(last) = last {
                                    spanners[index].add(last);
                                }
                            }
                            "resume" => {
                                let started = self
                                    .pedal_starts
                                    .iter()
                                    .find(|(held, _)| *held == index)
                                    .map(|(_, at)| *at);
                                if spanners[index].pedal.form == Some(PedalForm::Symbol)
                                    && started == Some(total)
                                {
                                    spanners[index].pedal.form = Some(PedalForm::SymbolLine);
                                } else {
                                    self.pedal_object(PedalObjectKind::GapEnd, index, staff, total);
                                }
                            }
                            "discontinue" => {
                                self.pedal_object(PedalObjectKind::GapStart, index, staff, total);
                            }
                            "change" => {
                                self.pedal_object(PedalObjectKind::Bounce, index, staff, total);
                            }
                            // music21 remembers nothing of a pedal that
                            // carries on.
                            _ => {}
                        }
                    }
                    other => {
                        return Err(import_error(format!(
                            "unidentified mxType of pedal: {other:?}"
                        )));
                    }
                }
            }
            _ => {}
        }
        Ok(made)
    }

    /// A bounce or a gap in a held pedal, put where the direction stands and
    /// joined by the pedal mark it belongs to.
    fn pedal_object(&mut self, kind: PedalObjectKind, pedal: usize, staff: i32, total: FloatType) {
        let uid = self.insert(total, staff, PedalObject::new(kind));
        self.part.importer.state.spanners[pedal].add(uid);
    }

    /// music21's `xmlHarmony` and `xmlToChordSymbol`.
    fn harmony(&mut self, harmony: &'x Xml) -> Result<()> {
        let kind = crate::chordsymbol::resolve_kind_alias(harmony.child_text("kind"));
        let kind_text = harmony
            .find("kind")
            .and_then(|element| element.get("text"))
            .unwrap_or("");
        let pitch_of = |step: &Xml, alter: Option<&Xml>| -> Result<Option<Pitch>> {
            let name = match step.text().filter(|text| !text.is_empty()) {
                Some(text) => text,
                None => match step.get("text") {
                    Some(text) => text,
                    None => return Ok(None),
                },
            };
            let mut pitch = Pitch::from_name(name.trim())?;
            if let Some(alter) = alter.and_then(|alter| parse_float(alter.stripped())) {
                pitch.set_written_accidental(Some(Accidental::from_alter(alter)?));
            }
            Ok(Some(pitch))
        };
        let bass = match harmony.find("bass") {
            Some(bass) => {
                let step = bass
                    .find("bass-step")
                    .ok_or_else(|| import_error("bass-step missing"))?;
                pitch_of(step, bass.find("bass-alter"))?
            }
            None => None,
        };
        let root = match harmony.find("root") {
            Some(root) => match root.find("root-step") {
                Some(step) => pitch_of(step, root.find("root-alter"))?,
                None => None,
            },
            None => None,
        };

        let mut symbol = if kind == "none" {
            ChordSymbol::no_chord((!kind_text.is_empty()).then(|| kind_text.to_string()))
        } else {
            let root = root.ok_or_else(|| {
                import_error("reading a chord symbol given by function is not supported yet")
            })?;
            ChordSymbol::from_harmony(
                root,
                kind,
                bass,
                if kind.is_empty() { "" } else { kind_text },
            )?
        };
        if !symbol.is_no_chord() {
            for degree in harmony.find_all("degree") {
                let value = parse_int(degree.child_text("degree-value"))
                    .ok_or_else(|| import_error("degree-value missing"))?;
                let alter = parse_int(degree.child_text("degree-alter")).unwrap_or(0);
                let modification = ChordStepModification::new(
                    crate::chordsymbol::ChordStepModificationType::from_name(
                        degree.child_text("degree-type"),
                    )?,
                    value.clamp(0, 255) as u8,
                    alter,
                )?;
                symbol.add_chord_step_modification(modification);
            }
        }
        // An inversion with no bass written puts that chord note in the
        // bass, as music21's `ChordSymbol(inversion=...)` does.
        let inversion = parse_int(harmony.child_text("inversion")).unwrap_or(0);
        if let Ok(index) = usize::try_from(inversion) {
            symbol.apply_inversion(index)?;
        }
        if let Some(frame) = harmony.find("frame")
            && harmony.get("print-frame") != Some("no")
        {
            let strings = parse_int(frame.child_text("frame-strings"))
                .filter(|n| (1..=24).contains(n))
                .ok_or_else(|| import_error("invalid frame string count"))?
                as usize;
            let mut frets = vec!["x".to_string(); strings];
            for note in frame.find_all("frame-note") {
                let string = parse_int(note.child_text("string"))
                    .filter(|n| *n > 0 && (*n as usize) <= strings)
                    .ok_or_else(|| import_error("invalid frame string"))?
                    as usize;
                let fret = parse_int(note.child_text("fret"))
                    .filter(|n| *n >= 0)
                    .ok_or_else(|| import_error("invalid frame fret"))?;
                let mut marking = if fret == 0 {
                    "o".to_string()
                } else {
                    fret.to_string()
                };
                if let Some(finger) = note.find("fingering") {
                    let number = parse_int(finger.stripped())
                        .filter(|n| (0..=9).contains(n))
                        .ok_or_else(|| import_error("unsupported frame fingering"))?;
                    marking.push_str(&format!("-{number}"));
                }
                if let Some(barre) = note.find("barre") {
                    match barre.get("type") {
                        Some("start") => marking.push_str("-("),
                        Some("stop") => marking.push_str("-)"),
                        _ => return Err(import_error("unsupported frame barre")),
                    }
                }
                frets[strings - string] = marking;
            }
            symbol.set_frame(format!("{};", frets.join(";")));
        }
        symbol.set_placement(placement_of(harmony));
        let offset = self.offset + self.offset_of(harmony);
        self.insert(offset, staff_number(harmony), symbol);
        Ok(())
    }

    /// music21's `xmlBarline`.
    fn barline(&mut self, element: &'x Xml) -> Result<()> {
        let right = matches!(element.get("location"), Some("right") | None);
        let mut barline = barline_of(element)?;
        // A repeat closing a measure ends the passage, whatever the file
        // says.
        if right && barline.repeat_direction() == Some(RepeatDirection::Start) {
            barline = Barline::repeat(RepeatDirection::End, None);
        }

        if let Some(ending) = element.find("ending") {
            let index = self.part.measures.len();
            let open = self
                .part
                .brackets
                .iter()
                .position(|bracket| !bracket.complete);
            let at = match open {
                Some(at) => {
                    if !self.part.brackets[at].measures.contains(&index) {
                        self.part.brackets[at].measures.push(index);
                    }
                    at
                }
                None => {
                    self.part.brackets.push(Bracket {
                        numbers: vec![0],
                        measures: vec![index],
                        complete: false,
                    });
                    self.part.brackets.len() - 1
                }
            };
            let bracket = &mut self.part.brackets[at];
            if ending.get("type") == Some("start") {
                bracket.numbers = bracket_numbers(ending.get("number").unwrap_or("1"));
                if let Some(text) = ending.text() {
                    let digits = text.strip_suffix('.').unwrap_or(text);
                    if !digits.is_empty()
                        && digits.chars().all(|c| c.is_ascii_digit())
                        && let Ok(number) = digits.parse::<u32>()
                    {
                        bracket.numbers = vec![number];
                    }
                }
            }
            if matches!(ending.get("type"), Some("stop" | "discontinue")) {
                bracket.complete = true;
            }
        }

        // A barline may carry a segno or a coda, which MusicXML allows
        // inside `<barline>` as well as inside a `<direction>`. music21
        // puts each in the measure where the barline stands, at the offset
        // the measure has been read to, exactly as it puts one read from a
        // direction -- so a document saying it either way reads alike.
        for (tag, kind) in [
            ("segno", RepeatExpressionKind::Segno),
            ("coda", RepeatExpressionKind::Coda),
        ] {
            if element.find(tag).is_some() {
                self.insert(self.offset, NO_STAFF, RepeatExpression::new(kind));
            }
        }

        match element.get("location") {
            Some("left") => self.measure.left = Some(barline),
            Some("right") | None => self.measure.right = Some(barline),
            // A barline in the middle of a measure is an element of its own,
            // which music21 appends: after the last thing read so far ends,
            // whatever the file's place for it, and at the very start of a
            // measure whose notes are all in voices.
            Some(_) => {
                let end = self.measure.highest_time_outside_voices();
                self.insert(end, NO_STAFF, barline);
            }
        }
        Ok(())
    }
}

/// music21's `xmlToRepeat` and `xmlToBarline`: what a `<barline>` draws,
/// a repeat in the direction it is written.
pub(super) fn barline_of(element: &Xml) -> Result<Barline> {
    let style = element.child_text("bar-style");
    let barline = match element.find("repeat") {
        Some(repeat) => {
            let written = match repeat.get("direction").map(str::to_lowercase).as_deref() {
                Some("forward") => RepeatDirection::Start,
                Some("backward") => RepeatDirection::End,
                Some(other) => {
                    return Err(import_error(format!(
                        "cannot handle mx direction format: {other}"
                    )));
                }
                None => return Err(import_error("Repeat sign direction is required")),
            };
            // Only an end says how many times.
            let times = repeat
                .get("times")
                .and_then(parse_int)
                .map(|times| times.max(0) as u32)
                .filter(|_| written == RepeatDirection::End);
            // The sign is drawn as its direction draws it, not as the
            // file's bar style says.
            Barline::repeat(written, times)
        }
        None => {
            let mut barline = Barline::default();
            if !style.is_empty() {
                barline.set_bar_type(BarlineType::from_name(style)?);
            }
            barline
        }
    };
    Ok(barline)
}

/// A name as written, its ends trimmed and its line breaks spaces:
/// music21's `_clean`.
fn cleaned(text: &str) -> String {
    text.trim().replace('\n', " ")
}

/// music21's `getDefaultInstrument`: the instrument a `<score-part>`'s
/// MIDI instrument and score instrument name, before the part's own names
/// are put on it; what music21 warns of goes into `warnings`.
pub(super) fn default_instrument(score_part: &Xml, warnings: &mut Vec<Error>) -> Instrument {
    let adjusted = |text: &str| -> Option<u8> {
        parse_int(text).and_then(|value| u8::try_from(value.saturating_sub(1).max(0)).ok())
    };
    let mut instrument: Option<Instrument> = None;
    let mut unpitched = false;
    if let Some(midi) = score_part.find("midi-instrument") {
        let unpitched_text = midi.child_text("midi-unpitched");
        let program_text = midi.child_text("midi-program");
        if !unpitched_text.is_empty() {
            unpitched = true;
            let pitch = adjusted(unpitched_text).unwrap_or(0);
            instrument = Some(crate::instrument::for_percussion_key(pitch).unwrap_or_else(
                |error| {
                    warnings.push(error);
                    let mut drum = Instrument::of_kind("UnpitchedPercussion")
                        .expect("the percussion fallback is in the instrument table");
                    drum.set_percussion_pitch(Some(pitch));
                    drum
                },
            ));
        } else if !program_text.is_empty() {
            let mut read = adjusted(program_text)
                .and_then(|program| Instrument::from_midi_program(program).ok())
                .unwrap_or_default();
            if let Some(channel) = midi
                .find("midi-channel")
                .and_then(Xml::text)
                .and_then(adjusted)
            {
                read.set_midi_channel(Some(channel));
            }
            instrument = Some(read);
        }
    }
    let mut instrument = instrument.unwrap_or_default();
    let score_instrument = score_part.find("score-instrument");
    if let Some(score_instrument) = score_instrument
        && !unpitched
    {
        let name = score_instrument.child_text("instrument-name");
        if !name.is_empty() {
            let mut from_name = Instrument::from_name(name).unwrap_or_default();
            from_name.set_midi_channel(instrument.midi_channel());
            if from_name.midi_program() == instrument.midi_program() || instrument.is_a("Piano") {
                instrument = from_name;
            }
        }
    }
    if let Some(score_instrument) = score_instrument {
        let named = |tag: &str| {
            score_instrument
                .find(tag)
                .and_then(Xml::text)
                .filter(|text| !text.is_empty())
        };
        if let Some(name) = named("instrument-name") {
            instrument.set_name(Some(cleaned(name)));
        }
        if let Some(abbreviation) = named("instrument-abbreviation") {
            instrument.set_abbreviation(Some(cleaned(abbreviation)));
        }
        if let Some(sound) = named("instrument-sound") {
            instrument.set_sound(Some(sound.to_string()));
        }
    }
    instrument
}

/// A parsed note, rest or unpitched stroke.
enum ReadNote {
    Note(Note),
    Unpitched(Unpitched),
    Rest(Rest),
}

impl ReadNote {
    fn written(&self) -> &Note {
        match self {
            Self::Note(note) => note,
            Self::Unpitched(stroke) => stroke.written(),
            Self::Rest(_) => unreachable!("a rest is not written as a note"),
        }
    }

    fn written_mut(&mut self) -> &mut Note {
        match self {
            Self::Note(note) => note,
            Self::Unpitched(stroke) => stroke.written_mut(),
            Self::Rest(_) => unreachable!("a rest is not written as a note"),
        }
    }
}

/// What a `<note>` says that a note, a stroke and a rest all take.
#[derive(Default)]
struct General {
    color: Option<String>,
    hidden: bool,
    volume: Option<Volume>,
    size: Option<NoteSize>,
    tie: Option<Tie>,
    duration: Option<Duration>,
    articulations: Vec<Articulation>,
    expressions: Vec<Expression>,
    arpeggio_spanners: Vec<(String, ArpeggioType)>,
}

/// music21's `_setAttributeFromTagText` with `_floatOrIntStr`: the length
/// a child gives, where it gives one.
fn tenths(element: &Xml, tag: &str) -> Option<Tenths> {
    element
        .find(tag)
        .and_then(Xml::text)
        .filter(|text| !text.is_empty())
        .and_then(Tenths::parse)
}

/// music21's `xmlPageLayoutToPageLayout`.
pub(super) fn read_page_layout(written: &Xml, read: &mut PageLayout) {
    if let Some(height) = tenths(written, "page-height") {
        read.page_height = Some(height);
    }
    if let Some(width) = tenths(written, "page-width") {
        read.page_width = Some(width);
    }
    if let Some(margins) = written.find("page-margins") {
        for (tag, place) in [
            ("top-margin", &mut read.top_margin),
            ("bottom-margin", &mut read.bottom_margin),
            ("left-margin", &mut read.left_margin),
            ("right-margin", &mut read.right_margin),
        ] {
            if let Some(margin) = tenths(margins, tag) {
                *place = Some(margin);
            }
        }
    }
}

/// music21's `xmlPrintToPageLayout`: the page a `<print>` starts.
pub(super) fn print_page_layout(print: &Xml) -> PageLayout {
    let mut read = PageLayout {
        is_new: print.get("new-page").map(|value| value == "yes"),
        page_number: print
            .get("page-number")
            .and_then(|value| value.trim().parse().ok()),
        ..PageLayout::default()
    };
    if let Some(written) = print.find("page-layout") {
        read_page_layout(written, &mut read);
    }
    read
}

/// music21's `xmlPrintToSystemLayout`: the system a `<print>` starts.
pub(super) fn print_system_layout(print: &Xml) -> SystemLayout {
    let mut read = SystemLayout {
        is_new: print.get("new-system").map(|value| value == "yes"),
        ..SystemLayout::default()
    };
    if let Some(written) = print.find("system-layout") {
        read_system_layout(written, &mut read);
    }
    read
}

/// music21's `xmlSystemLayoutToSystemLayout`.
pub(super) fn read_system_layout(written: &Xml, read: &mut SystemLayout) {
    if let Some(margins) = written.find("system-margins") {
        for (tag, place) in [
            ("top-margin", &mut read.top_margin),
            ("bottom-margin", &mut read.bottom_margin),
            ("left-margin", &mut read.left_margin),
            ("right-margin", &mut read.right_margin),
        ] {
            if let Some(margin) = tenths(margins, tag) {
                *place = Some(margin);
            }
        }
    }
    if let Some(distance) = tenths(written, "system-distance") {
        read.distance = Some(distance);
    }
    if let Some(distance) = tenths(written, "top-system-distance") {
        read.top_distance = Some(distance);
    }
}

/// music21's `xmlStaffLayoutToStaffLayout`.
pub(super) fn staff_layout(written: &Xml) -> StaffLayout {
    StaffLayout {
        distance: tenths(written, "staff-distance"),
        staff_number: written
            .get("number")
            .and_then(|value| value.trim().parse().ok()),
        ..StaffLayout::default()
    }
}

/// music21's `xmlStaffLayoutFromStaffDetails`.
pub(super) fn read_staff_details(details: &Xml, read: &mut StaffLayout) {
    if let Some(number) = details
        .get("number")
        .and_then(|value| value.trim().parse().ok())
    {
        read.staff_number = Some(number);
    }
    match details.get("print-object") {
        Some("no") => read.hidden = Some(true),
        Some("yes") => read.hidden = Some(false),
        _ => {}
    }
    if let Some(lines) = details
        .find("staff-lines")
        .and_then(Xml::text)
        .and_then(|text| text.trim().parse().ok())
    {
        read.staff_lines = Some(lines);
    }
    if let Some(kind) = details
        .find("staff-type")
        .and_then(Xml::text)
        .and_then(|text| StaffType::from_name(text.trim()))
    {
        read.staff_type = kind;
    }
    if let Some(size) = tenths(details, "staff-size") {
        read.staff_size = Some(size.value());
    }
}

/// music21's `setPosition` and `setColor`: where a mark stands and its
/// colour, read into a style.
fn read_position(written: &Xml, style: &mut TextStyle) {
    let value = |name: &str| written.get(name).map(StyleValue::read);
    if let Some(read) = value("default-x") {
        style.absolute_x = Some(read);
    }
    if let Some(read) = value("default-y") {
        style.absolute_y = Some(read);
    }
    if let Some(read) = value("relative-x") {
        style.relative_x = Some(read);
    }
    if let Some(read) = value("relative-y") {
        style.relative_y = Some(read);
    }
    if let Some(color) = written.get("color") {
        style.color = Some(color.to_string());
    }
}

/// music21's `setPrintStyleAlign`: where text stands, its font and colour,
/// and how it is aligned, read into a style.
pub(crate) fn read_print_style_align(written: &Xml, style: &mut TextStyle) -> Result<()> {
    let value = |name: &str| written.get(name).map(StyleValue::read);
    if let Some(read) = value("default-x") {
        style.absolute_x = Some(read);
    }
    if let Some(read) = value("default-y") {
        style.absolute_y = Some(read);
    }
    if let Some(read) = value("relative-x") {
        style.relative_x = Some(read);
    }
    if let Some(read) = value("relative-y") {
        style.relative_y = Some(read);
    }
    read_font(written, style)?;
    if let Some(color) = written.get("color") {
        style.color = Some(color.to_string());
    }
    if let Some(align) = written.get("valign") {
        style.set_align_vertical(Some(align))?;
    }
    if let Some(align) = written.get("halign") {
        style.set_align_horizontal(Some(align))?;
    }
    Ok(())
}

/// music21's `creatorToContributor`: a `<creator>`, its type its role.
pub(super) fn creator_value(creator: &Xml) -> MetadataValue {
    let name = creator.stripped();
    match creator.get("type") {
        Some(role) => MetadataValue::with_role(name, role),
        None => MetadataValue::new(name),
    }
}

/// music21's `rightsToCopyright`: a `<rights>`, its type its role. One
/// saying nothing is music21's copyright of `None`, which writes `None`.
pub(super) fn rights_value(rights: &Xml) -> MetadataValue {
    let text = match rights.text() {
        Some(text) => text.trim(),
        None => "None",
    };
    match rights.get("type") {
        Some(role) => MetadataValue::with_role(text, role),
        None => MetadataValue::new(text),
    }
}

/// music21's `setFont`: the family, style, size and weight written.
pub(super) fn read_font(written: &Xml, style: &mut TextStyle) -> Result<()> {
    if let Some(family) = written.get("font-family") {
        style.font_family = Some(
            family
                .split(',')
                .map(|name| name.trim().to_string())
                .collect(),
        );
    }
    if let Some(font_style) = written.get("font-style") {
        style.set_font_style(Some(font_style))?;
    }
    if let Some(size) = written.get("font-size") {
        style.font_size = Some(StyleValue::read(size));
    }
    if let Some(weight) = written.get("font-weight") {
        style.set_font_weight(Some(weight))?;
    }
    Ok(())
}

/// music21's `styleFromXmlDefaults`: the appearance and fonts a score's
/// `<defaults>` give, and its lyrics' languages, English where unsaid.
pub(super) fn stream_style(defaults: &Xml) -> Result<crate::style::StreamStyle> {
    let mut style = crate::style::StreamStyle::default();
    if let Some(appearance) = defaults.find("appearance") {
        read_appearance(appearance, &mut style);
    }
    let font = |written: &Xml| -> Result<TextStyle> {
        let mut read = TextStyle::default();
        read_font(written, &mut read)?;
        Ok(read)
    };
    if let Some(written) = defaults.find("music-font") {
        style.music_font = Some(font(written)?);
    }
    if let Some(written) = defaults.find("word-font") {
        style.word_font = Some(font(written)?);
    }
    for written in defaults.find_all("lyric-font") {
        style.lyric_fonts.push((
            written.get("name").map(str::to_string),
            Some(font(written)?),
        ));
    }
    for written in defaults.find_all("lyric-language") {
        let language = written.get("xml:lang").unwrap_or(DEFAULT_LYRIC_LANGUAGE);
        style.lyric_languages.push((
            written.get("name").map(str::to_string),
            Some(language.to_string()),
        ));
    }
    Ok(style)
}

/// The language music21 takes a lyric to be in where nothing says.
const DEFAULT_LYRIC_LANGUAGE: &str = "en";

/// music21's `xmlAppearanceToStyle`: line widths, note sizes, distances
/// and other appearances, each by its type.
pub(super) fn read_appearance(appearance: &Xml, style: &mut crate::style::StreamStyle) {
    let pairs = |tag: &str, read: fn(&str) -> StyleValue| -> Vec<(String, StyleValue)> {
        appearance
            .find_all(tag)
            .map(|written| {
                let kind = written.get("type").unwrap_or("").to_string();
                (kind, read(written.stripped()))
            })
            .collect()
    };
    // Each a number but the other appearances, which may be anything.
    style
        .line_widths
        .extend(pairs("line-width", StyleValue::read));
    style
        .note_sizes
        .extend(pairs("note-size", StyleValue::read));
    style.distances.extend(pairs("distance", StyleValue::read));
    style
        .other_appearances
        .extend(pairs("other-appearance", |text| {
            StyleValue::Text(text.to_string())
        }));
}

/// music21's `xmlCreditToTextBox`: a text box of the credit's words, one
/// line each, drawn as its first words say, on the page it names or the
/// first. A fresh text box's place, 500 tenths each way, stands where the
/// words say none.
pub(super) fn text_box(credit: &Xml) -> Result<TextBox> {
    let mut read = TextBox::new("");
    read.style.set_align_horizontal(None)?;
    read.style.set_align_vertical(None)?;
    if let Some(page) = credit.get("page") {
        read.page = page.trim().parse().map_err(|_| {
            import_error(format!("invalid literal for int() with base 10: {page:?}"))
        })?;
    }
    let words: Vec<String> = credit
        .find_all("credit-words")
        .filter_map(|words| {
            words
                .text()
                .filter(|text| !text.is_empty())
                .map(str::to_string)
        })
        .collect();
    if words.is_empty() {
        return Ok(read);
    }
    read.content = words.join("\n");
    if let Some(first) = credit.find("credit-words") {
        read_print_style_align(first, &mut read.style)?;
        read.style.set_justify(first.get("justify"))?;
    }
    Ok(read)
}

/// music21's `xmlDefaultsToScoreLayout`.
fn score_layout(defaults: &Xml) -> ScoreLayout {
    let mut read = ScoreLayout::default();
    if let Some(scaling) = defaults.find("scaling") {
        read.scaling_millimeters = tenths(scaling, "millimeters");
        read.scaling_tenths = tenths(scaling, "tenths");
    }
    if let Some(written) = defaults.find("page-layout") {
        let mut page = PageLayout::default();
        read_page_layout(written, &mut page);
        read.page_layout = Some(page);
    }
    if let Some(written) = defaults.find("system-layout") {
        let mut system = SystemLayout::default();
        read_system_layout(written, &mut system);
        read.system_layout = Some(system);
    }
    read.staff_layouts = defaults
        .find_all("staff-layout")
        .map(staff_layout)
        .collect();
    read
}

/// music21's `getStaffNumber`.
pub(super) fn staff_number(element: &Xml) -> i32 {
    match element.tag.as_str() {
        "harmony" | "forward" | "note" | "direction" => {
            parse_int(element.child_text("staff")).unwrap_or(NO_STAFF)
        }
        "clef" | "staff-details" | "staff-layout" => {
            element.get("number").and_then(parse_int).unwrap_or(1)
        }
        "measure-style" | "key" | "time" | "transpose" => element
            .get("number")
            .and_then(parse_int)
            .unwrap_or(NO_STAFF),
        _ => NO_STAFF,
    }
}

/// music21's `xmlToPitch`.
pub(super) fn pitch_of(note: &Xml) -> Result<Pitch> {
    let Some(written) = note.find("pitch") else {
        return Pitch::from_name("C4");
    };
    let step = written.child_text("step");
    let octave = written.child_text("octave");
    let mut pitch = Pitch::from_name(format!("{step}{octave}"))?;
    let alter = parse_float(written.child_text("alter"));
    let accidental = note
        .find("accidental")
        .filter(|written| !written.stripped().is_empty());
    match accidental {
        Some(written) => {
            if let Ok(mut read) = accidental_of(written) {
                read.set_display_status(Some(true));
                if let Some(alter) = alter
                    && alter != read.alter()
                {
                    read.set_alter_independently(alter);
                }
                pitch.set_written_accidental(Some(read));
            }
        }
        None => {
            if let Some(alter) = alter {
                let mut read = Accidental::from_alter(alter)
                    .map_err(|_| import_error(format!("incorrect accidental {alter} for pitch")))?;
                read.set_display_status(Some(false));
                pitch.set_written_accidental(Some(read));
            }
        }
    }
    Ok(pitch)
}

/// music21's `xmlToAccidental`.
pub(super) fn accidental_of(written: &Xml) -> Result<Accidental> {
    let name = written.stripped().to_lowercase();
    let mut accidental = Accidental::natural();
    accidental.set_written_name(accidental_name(&name));
    if let Some(color) = written.get("color") {
        accidental.set_color(Some(color.to_string()));
    }
    match (yes(written.get("parentheses")), yes(written.get("bracket"))) {
        (true, true) => accidental.set_display_style("both")?,
        (true, false) => accidental.set_display_style("parentheses")?,
        (false, true) => accidental.set_display_style("bracket")?,
        (false, false) => {}
    }
    Ok(accidental)
}

/// An accidental's MusicXML name as music21 names it: its
/// `mxAccidentalNameToM21`.
fn accidental_name(name: &str) -> &str {
    match name {
        "quarter-sharp" => "half-sharp",
        "three-quarters-sharp" => "one-and-a-half-sharp",
        "quarter-flat" => "half-flat",
        "three-quarters-flat" => "one-and-a-half-flat",
        "flat-flat" => "double-flat",
        "sharp-sharp" => "double-sharp",
        other => other,
    }
}

/// music21's `xmlToBeams`.
pub(super) fn beams_of(written: &[&Xml]) -> Result<Beams> {
    let mut beams = Beams::new();
    for beam in written {
        let kind = match beam.text().map_or("begin", str::trim) {
            "begin" => Beam::Start,
            "continue" => Beam::Continue,
            "end" => Beam::Stop,
            "forward hook" => Beam::ForwardHook,
            "backward hook" => Beam::BackwardHook,
            other => {
                return Err(import_error(format!(
                    "unexpected beam type encountered ({other})"
                )));
            }
        };
        beams.beams_mut().push(kind);
    }
    Ok(beams)
}

fn tie_placement(tied: &Xml) -> Option<Placement> {
    match tied.get("placement") {
        Some(placement) => Placement::from_name(placement),
        None => match tied.get("orientation") {
            Some("over") => Some(Placement::Above),
            Some("under") => Some(Placement::Below),
            _ => None,
        },
    }
}

/// music21's `xmlToTie`.
pub(super) fn tie_of(note: &Xml) -> Option<Tie> {
    let types: Vec<&str> = note
        .find_all("tie")
        .filter_map(|tie| tie.get("type"))
        .collect();
    let tie_type = if types.len() == 1 {
        TieType::from_name(types[0])?
    } else if types.contains(&"stop") && types.contains(&"start") {
        TieType::Continue
    } else {
        TieType::Start
    };
    let mut tie = Tie::new(tie_type);
    if let Some(first) = note
        .find("notations")
        .and_then(|notations| notations.find("tied"))
    {
        if let Some(style) = first.get("line-type").filter(|style| *style != "wavy")
            && let Some(style) = TieStyle::from_name(style)
        {
            tie.set_style(style);
        }
        tie.set_placement(tie_placement(first));
    }
    Some(tie)
}

/// music21's `updateLyricsFromList`: each `<lyric>` read, one numbered
/// nought taking its place among them.
pub(super) fn lyrics_from<'x>(written: impl Iterator<Item = &'x Xml>) -> Result<Vec<Lyric>> {
    let mut out = Vec::new();
    for (place, lyric) in written.enumerate() {
        let mut read = lyric_of(lyric)?;
        // A bare lyric, which only extends one, keeps its number.
        let sung = lyric.find("text").is_some();
        if sung && read.number() == 0 {
            read.set_number(IntegerType::try_from(place + 1).unwrap_or(IntegerType::MAX));
        }
        out.push(read);
    }
    Ok(out)
}

/// music21's `xmlToLyric`: one `<lyric>`, numbered nought where it says
/// no number.
pub(super) fn lyric_of(lyric: &Xml) -> Result<Lyric> {
    let texts: Vec<&Xml> = lyric.find_all("text").collect();
    let syllabics: Vec<&Xml> = lyric.find_all("syllabic").collect();
    let elisions: Vec<&Xml> = lyric.find_all("elision").collect();
    let mut read = Lyric::unsung();
    if texts.is_empty() {
        // A lyric that only extends one: music21 hands back a bare one.
        return Ok(read);
    }
    if texts.len() == 1 {
        if let Some(text) = texts[0].text() {
            read.set_text(text.trim());
        }
        if let Some(syllabic) = syllabics.first()
            && let Some(syllabic) = Syllabic::from_name(syllabic.stripped())
        {
            read.set_syllabic(syllabic);
        }
    } else if texts.len() > 1 {
        let mut components = Vec::new();
        for (index, text) in texts.iter().enumerate() {
            let mut component = Lyric::unsung();
            if let Some(text) = text.text() {
                component.set_text(text.trim());
            }
            if let Some(syllabic) = syllabics.get(index) {
                if let Some(syllabic) = Syllabic::from_name(syllabic.stripped()) {
                    component.set_syllabic(syllabic);
                }
                if index >= 1
                    && let Some(elision) = elisions.get(index - 1)
                {
                    component.set_elision_before(elision.text().unwrap_or(""));
                }
            }
            components.push(component);
        }
        read.set_components(components);
    }
    read.extend = lyric
        .find("extend")
        .is_some_and(|mark| matches!(mark.get("type"), None | Some("start")));
    match lyric.get("number") {
        Some(number) => match number.trim().parse::<IntegerType>() {
            Ok(number) => read.set_number(number),
            Err(_) => {
                read.set_number(0);
                read.set_identifier(Some(number.to_string()));
            }
        },
        None => read.set_number(0),
    }
    if let Some(name) = lyric.get("name") {
        read.set_identifier(Some(name.to_string()));
    }
    if let Some(justify) = lyric.get("justify") {
        read.set_justify(Some(Justification::from_name(justify)?));
    }
    if let Some(placement) = lyric.get("placement") {
        read.set_placement(Placement::from_name(placement));
    }
    if lyric.get("print-object") == Some("no") {
        read.set_hidden(true);
    }
    if let Some(color) = lyric.get("color") {
        read.set_color(Some(color.to_string()));
    }
    Ok(read)
}

/// music21's `xmlToArticulation`.
pub(super) fn articulation_of(mark: &Xml) -> Option<Articulation> {
    let kind = match mark.tag.as_str() {
        "accent" => ArticulationKind::Accent,
        "strong-accent" => ArticulationKind::StrongAccent,
        "staccato" => ArticulationKind::Staccato,
        "staccatissimo" => ArticulationKind::Staccatissimo,
        "spiccato" => ArticulationKind::Spiccato,
        "tenuto" => ArticulationKind::Tenuto,
        "detached-legato" => ArticulationKind::DetachedLegato,
        "scoop" => ArticulationKind::Scoop,
        "plop" => ArticulationKind::Plop,
        "doit" => ArticulationKind::Doit,
        "falloff" => ArticulationKind::Falloff,
        "breath-mark" => ArticulationKind::BreathMark,
        "caesura" => ArticulationKind::Caesura,
        "stress" => ArticulationKind::Stress,
        "unstress" => ArticulationKind::Unstress,
        "other-articulation" => ArticulationKind::Articulation,
        _ => return None,
    };
    let mut articulation = Articulation::of_kind(kind);
    if let Some(placement) = mark.get("placement") {
        articulation.set_placement(Some(placement.to_string()));
    }
    let text = mark.stripped();
    match mark.tag.as_str() {
        "strong-accent" => {
            if let Some(direction) = mark.get("type") {
                articulation.set_point_direction(Some(direction.to_string()));
            }
        }
        "breath-mark" if !text.is_empty() => articulation.set_symbol(Some(text.to_string())),
        "other-articulation" if !text.is_empty() => {
            articulation.set_display_text(Some(text.to_string()));
        }
        _ => {}
    }
    Some(articulation)
}

/// music21's `xmlTechnicalToArticulation`.
/// A bend's release is read in `divisions` to the quarter.
pub(super) fn technical_of(mark: &Xml, divisions: FloatType) -> Option<Articulation> {
    let kind = match mark.tag.as_str() {
        "up-bow" => ArticulationKind::UpBow,
        "down-bow" => ArticulationKind::DownBow,
        "harmonic" => ArticulationKind::StringHarmonic,
        "open-string" => ArticulationKind::OpenString,
        "thumb-position" => ArticulationKind::StringThumbPosition,
        "fingering" => ArticulationKind::Fingering,
        "pluck" => ArticulationKind::FrettedPluck,
        "double-tongue" => ArticulationKind::DoubleTongue,
        "triple-tongue" => ArticulationKind::TripleTongue,
        "stopped" => ArticulationKind::Stopped,
        "snap-pizzicato" => ArticulationKind::SnapPizzicato,
        "string" => ArticulationKind::StringIndication,
        "bend" => ArticulationKind::FretBend,
        "tap" => ArticulationKind::FretTap,
        "fret" => ArticulationKind::FretIndication,
        "heel" => ArticulationKind::OrganHeel,
        "toe" => ArticulationKind::OrganToe,
        "fingernails" => ArticulationKind::HarpFingerNails,
        "handbell" => ArticulationKind::HandbellIndication,
        "other-technical" => ArticulationKind::TechnicalIndication,
        _ => return None,
    };
    let mut technical = Articulation::of_kind(kind);
    let text = mark.stripped();
    match mark.tag.as_str() {
        "fingering" => {
            technical.set_finger(Some(Finger::from_written(mark.text().unwrap_or(""))));
            if let Some(substitution) = mark.get("substitution") {
                technical.set_substitution(substitution == "yes");
            }
            if let Some(alternate) = mark.get("alternate") {
                technical.set_alternate(alternate == "yes");
            }
        }
        "handbell" | "other-technical" if !text.is_empty() => {
            technical.set_display_text(Some(text.to_string()));
        }
        "fret" | "string" => {
            if let Some(number) = parse_int(text) {
                technical.set_number(number);
            }
        }
        "harmonic" => {
            if mark.find("artificial").is_some() {
                technical.set_harmonic_type(Some("artificial".to_string()));
            } else if mark.find("natural").is_some() {
                technical.set_harmonic_type(Some("natural".to_string()));
            }
            // music21's `setHarmonic`: which pitch the note is written at.
            let pitch_type = [
                ("base-pitch", "base"),
                ("sounding-pitch", "sounding"),
                ("touching-pitch", "touching"),
            ]
            .into_iter()
            .find(|(tag, _)| mark.find(tag).is_some());
            if let Some((_, said)) = pitch_type {
                technical.set_pitch_type(Some(said.to_string()));
            }
        }
        "bend" => read_bend(mark, &mut technical, divisions),
        "heel" | "toe" => {
            if let Some(substitution) = mark.get("substitution") {
                technical.set_substitution(substitution == "yes");
            }
        }
        _ => {}
    }
    if let Some(placement) = mark.get("placement") {
        technical.set_placement(Some(placement.to_string()));
    }
    Some(technical)
}

/// music21's `setBend`: how far a bend goes, whether it is bent before
/// it sounds, the bar it is drawn with and when it is let go, in quarters.
fn read_bend(mark: &Xml, bend: &mut Articulation, divisions: FloatType) {
    if let Some(alter) = mark
        .find("bend-alter")
        .and_then(|alter| parse_float(alter.stripped()))
    {
        bend.set_bend_alter(crate::interval::ChromaticInterval::new(alter).ok());
    }
    if mark.find("pre-bend").is_some() {
        bend.set_pre_bend(true);
    }
    if let Some(bar) = mark.find("with-bar") {
        bend.set_with_bar(bar.text().map(str::to_string));
    }
    if let Some(release) = mark.find("release") {
        // A release that says no offset is let go at once.
        let at = release
            .get("offset")
            .and_then(parse_float)
            .map_or(0.0, |offset| op_frac(offset / divisions));
        bend.set_release(Some(at));
    }
}

/// music21's `xmlToTempoIndication`: a `<metronome>` is a tempo mark, or
/// with two note values a metric modulation, placed as its direction says.
pub(super) fn metronome(written: &Xml, placement: Option<Placement>) -> Result<StreamElement> {
    let mut referents: Vec<Duration> = Vec::new();
    let mut count = None;
    for child in &written.children {
        match child.tag.as_str() {
            "beat-unit" => {
                referents.push(Duration::from_type(duration_type(child.stripped())?));
            }
            "beat-unit-dot" => {
                let last = referents
                    .last_mut()
                    .ok_or_else(|| import_error("encountered metronome components out of order"))?;
                let (kind, dots) = last
                    .type_and_dots()
                    .ok_or_else(|| import_error("a beat unit with no written value"))?;
                *last = Duration::from_type_with_dots(kind, dots + 1);
            }
            "per-minute" if count.is_none() => {
                count = parse_float(child.stripped()).filter(|n| n.is_finite() && *n > 0.0);
            }
            _ => {}
        }
    }
    let parentheses = written.get("parentheses") == Some("yes");
    let mut units = referents.into_iter();
    let first = units.next().unwrap_or_default();
    if let Some(second) = units.next() {
        return Ok(MetricModulation::new(first, second, parentheses, placement).into());
    }
    let mut mark = MetronomeMark::default();
    if let Some(number) = count {
        mark.set_number(number);
    }
    mark.set_referent(first);
    mark.set_parentheses(parentheses);
    mark.set_placement(placement);
    Ok(mark.into())
}

/// music21's `xmlToTimeSignature`.
pub(super) fn time_signature(written: &Xml) -> Result<Option<TimeSignature>> {
    if let Some(senza) = written.find("senza-misura") {
        let mut meter = TimeSignature::new(4, 4)?;
        meter.set_symbol(Some(format!("senza:{}", senza.stripped())));
        return Ok(Some(meter));
    }
    let mut meter = written_meter(written)?;
    if let Some(other) = written.find("interchangeable") {
        use crate::meter::TimeRelation;
        let relation = match other.child_text("time-relation") {
            "" | "parentheses" => TimeRelation::Parentheses,
            "bracket" => TimeRelation::Bracket,
            "equals" => TimeRelation::Equals,
            "hyphen" => TimeRelation::Hyphen,
            "slash" => TimeRelation::Slash,
            "space" => TimeRelation::Space,
            value => return Err(import_error(format!("Unknown time relation {value}"))),
        };
        meter.alternate = Some((relation, Box::new(written_meter(other)?)));
    }
    Ok(Some(meter))
}

fn written_meter(written: &Xml) -> Result<TimeSignature> {
    let mut numerators = Vec::new();
    let mut denominators = Vec::new();
    for child in &written.children {
        match child.tag.as_str() {
            "beats" => numerators.push(child.stripped()),
            "beat-type" => denominators.push(child.stripped()),
            _ => {}
        }
    }
    if numerators.len() != denominators.len() || numerators.is_empty() {
        return Err(import_error("Expected paired beats and beat-type"));
    }
    let ratio = numerators
        .iter()
        .zip(&denominators)
        .map(|(numerator, denominator)| format!("{numerator}/{denominator}"))
        .collect::<Vec<_>>()
        .join("+");
    let mut meter = TimeSignature::from_ratio_string(&ratio)
        .map_err(|_| import_error(format!("Cannot process time signature {ratio}")))?;
    if let Some(color) = written.get("color") {
        meter.set_color(Some(color.to_string()));
    }
    meter.set_hidden(written.get("print-object") == Some("no"));
    match written.get("symbol") {
        Some(symbol @ ("common" | "cut" | "single-number" | "normal")) => {
            meter.set_symbol(Some(symbol.to_string()));
        }
        Some("note") => meter.set_symbolize_denominator(true),
        _ => {}
    }
    Ok(meter)
}

/// music21's `xmlToClef`.
pub(super) fn clef_of(written: &Xml) -> Result<Clef> {
    let sign = written.child_text("sign");
    if matches!(
        sign.to_lowercase().as_str(),
        "tab" | "percussion" | "none" | "jianpu"
    ) {
        Clef::from_string(sign, 0)
    } else {
        let line = match written.find("line") {
            Some(line) => line.stripped(),
            None if sign == "G" => "2",
            None => "4",
        };
        let octave_change = parse_int(written.child_text("clef-octave-change")).unwrap_or(0);
        Clef::from_string(&format!("{sign}{line}"), octave_change)
    }
}

/// music21's `xmlToKeySignature`: a key where the mode is said and is one
/// music21 knows, a signature otherwise.
pub(super) fn key_signature(written: &Xml) -> Result<StreamElement> {
    let color = written.get("color").map(str::to_string);
    if written.find("fifths").is_none() {
        let mut signature = non_traditional_key(written)?;
        key_octaves(written, &mut signature)?;
        signature.set_color(color);
        return Ok(signature.into());
    }
    let sharps = parse_int(written.child_text("fifths")).unwrap_or(0);
    let mut signature = KeySignature::new(sharps);
    let mode = written.find("mode").and_then(Xml::text).unwrap_or("");
    if !mode.is_empty()
        && let Ok(mut key) = signature.try_as_key(mode)
    {
        key.set_color(color);
        return Ok(key.into());
    }
    key_octaves(written, &mut signature)?;
    signature.set_color(color);
    Ok(signature.into())
}

/// The voices a measure's notes and forwards are written in, sorted:
/// music21's `voiceIndices`.
pub(super) fn voice_ids(measure: &Xml) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for tag in ["note", "forward"] {
        for element in measure.find_all(tag) {
            let voice = element.child_text("voice");
            if !voice.is_empty() && !ids.iter().any(|held| held == voice) {
                ids.push(voice.to_string());
            }
        }
    }
    ids.sort();
    ids
}

/// music21's `nonTraditionalKeySignature`: a `<key>` of steps, each with
/// its alteration and perhaps the accidental it is written with.
pub(super) fn non_traditional_key(written: &Xml) -> Result<KeySignature> {
    let mut steps = Vec::new();
    let mut alters = Vec::new();
    let mut accidentals: Vec<Option<&str>> = Vec::new();
    let mut last_tag = "";
    for child in &written.children {
        let tag = child.tag.as_str();
        // A step after an alteration that said no accidental has none.
        if last_tag == "key-alter" && tag == "key-step" {
            accidentals.push(None);
        }
        match tag {
            "key-step" if !child.stripped().is_empty() => steps.push(child.stripped()),
            "key-alter" => {
                if let Some(alter) = parse_float(child.stripped()) {
                    alters.push(alter);
                }
            }
            "key-accidental" => accidentals.push(child.text()),
            _ => {}
        }
        last_tag = tag;
    }
    if accidentals.len() < alters.len() {
        accidentals.push(None);
    }
    if steps.len() != alters.len() {
        return Err(import_error(
            "For non traditional signatures each step must have an alter",
        ));
    }
    let mut pitches = Vec::new();
    for (index, (step, alter)) in steps.into_iter().zip(alters).enumerate() {
        let mut pitch = Pitch::from_name(step)?;
        let accidental = match accidentals.get(index).copied().flatten() {
            Some(written) => {
                let mut accidental = Accidental::natural();
                accidental.set_written_name(accidental_name(&written.to_lowercase()));
                accidental.set_alter(alter);
                accidental
            }
            None => Accidental::from_alter(alter)?,
        };
        pitch.set_written_accidental(Some(accidental));
        pitches.push(pitch);
    }
    Ok(KeySignature::from_altered_pitches(pitches))
}

/// music21's `mxKeyOctaves`: the octave a `<key-octave>` puts each altered
/// pitch of the signature in, by its place among them.
pub(super) fn key_octaves(written: &Xml, signature: &mut KeySignature) -> Result<()> {
    let octaves: Vec<&Xml> = written.find_all("key-octave").collect();
    if octaves.is_empty() {
        return Ok(());
    }
    let mut altered = signature.altered_pitches()?;
    for octave in octaves {
        // A cancelled signature's octaves are not read yet, as music21's.
        if octave.get("cancel") == Some("yes") {
            continue;
        }
        let place = octave
            .get("number")
            .and_then(parse_int)
            .and_then(|number| usize::try_from(number - 1).ok());
        let Some(pitch) = place.and_then(|place| altered.get_mut(place)) else {
            continue;
        };
        if let Some(number) = parse_int(octave.stripped()) {
            pitch.set_octave(Some(number));
        }
    }
    signature.set_altered_pitches(altered);
    Ok(())
}

/// music21's `xmlTransposeToInterval`.
pub(super) fn transpose_interval(written: &Xml) -> Result<Interval> {
    let mut diatonic = written
        .find("diatonic")
        .and_then(|d| parse_int(d.stripped()));
    let chromatic = written
        .find("chromatic")
        .and_then(|c| parse_int(c.stripped()));
    let too_far = || import_error("a <transpose> too far for an interval");
    let mut octave_change = 0;
    if let Some(octaves) = written
        .find("octave-change")
        .and_then(|o| parse_int(o.stripped()))
    {
        octave_change = octaves.checked_mul(12).ok_or_else(too_far)?;
        if let Some(diatonic) = &mut diatonic {
            *diatonic = octaves
                .checked_mul(7)
                .and_then(|steps| diatonic.checked_add(steps))
                .ok_or_else(too_far)?;
        }
    }
    let semitones =
        |chromatic: IntegerType| chromatic.checked_add(octave_change).ok_or_else(too_far);
    match (diatonic, chromatic) {
        (Some(diatonic), Some(chromatic)) => {
            let actual = |steps: IntegerType| {
                let generic = if steps < 0 {
                    steps.checked_sub(1)
                } else {
                    steps.checked_add(1)
                };
                generic.ok_or_else(too_far)
            };
            let semitones = semitones(chromatic)?;
            Interval::from_generic_and_chromatic(actual(diatonic)?, semitones).or_else(|_| {
                let steps = diatonic - octave_change / 12 * 7;
                Interval::from_generic_and_chromatic(actual(steps)?, semitones)
            })
        }
        (None, Some(chromatic)) => Interval::from_semitones(semitones(chromatic)?),
        _ => Interval::from_name("P1"),
    }
}

#[cfg(test)]
#[path = "../../tests/musicxml/read.rs"]
mod tests;
