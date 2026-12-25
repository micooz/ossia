//! Writes a LilyPond score from the notation tree.
//!
//! Parent links determine indentation. A child assigned to an attribute
//! takes the new parent, while a list gives a parent only to children
//! that do not already have one.

mod alternate_meter;
mod beams;
mod boundaries;
mod duration;
mod figures;
mod grace;
mod hairpin;
mod lyrics;
mod marks;
mod note_lines;
mod written_ties;
use duration::{duration_dots, duration_type, python_repr, quarter_length_repr};

use crate::bar::{BarlineType, RepeatDirection};
use crate::chord::Chord;
use crate::clef::{Clef, ClefKind};
use crate::defaults::FloatType;
use crate::duration::Duration;
use crate::error::{Error, Result};
use crate::expressions::Expression;
use crate::key::Key;
use crate::metadata::Metadata;
use crate::meter::TimeSignature;
use crate::notation::{Beam, Beams, Notehead, StemDirection, Syllabic, TieType};
use crate::note::Note;
use crate::pitch::Pitch;
use crate::rest::Rest;
use crate::stream::{Stream, StreamElement, StreamKind};
use crate::tempo::MetronomeMark;
use std::collections::HashMap;

/// How a LilyPond file is written.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct LilyOptions {
    /// Major and minor LilyPond version declared in the output.
    pub version: (u32, u32),
}

impl Default for LilyOptions {
    fn default() -> Self {
        Self { version: (2, 24) }
    }
}

fn lily_error(message: impl Into<String>) -> Error {
    Error::Notation(message.into())
}

// ------------------------------------------------------------------ tree

/// A child of a LilyPond object: another object, or text as it stands.
#[derive(Clone, Debug)]
enum Item {
    Node(usize),
    Text(String),
}

/// Nodes in the LilyPond syntax tree.
#[derive(Clone, Debug)]
enum Kind {
    Top {
        contents: Vec<Item>,
    },
    Header {
        body: Option<usize>,
    },
    HeaderBody {
        assignments: Vec<Item>,
    },
    Assignment {
        id: String,
        value: String,
    },
    Embedded(String),
    ScoreBlock {
        body: usize,
    },
    ScoreBody {
        music: usize,
    },
    OutputDef {
        minimal_breaking: bool,
    },
    Layout,
    MusicList {
        contents: Vec<Item>,
    },
    Music {
        composite: usize,
    },
    Sequential {
        list: usize,
        start_staff: bool,
    },
    Simultaneous {
        list: usize,
    },
    SimpleMusic {
        chord: usize,
    },
    ContextModification {
        list: Vec<String>,
    },
    Composite {
        prefix: Option<usize>,
        grouped: Option<usize>,
        lyrics: Option<usize>,
    },
    Grouped {
        simultaneous: Option<usize>,
        sequential: Option<usize>,
    },
    OptionalId(String),
    Prefix {
        kind: &'static str,
        context: String,
        id: Option<usize>,
        modification: Option<usize>,
        music: usize,
        fraction: String,
    },
    NewLyrics {
        lists: Vec<usize>,
    },
    EventChord {
        simple: Option<usize>,
        post: Vec<String>,
        note_chord: Option<usize>,
    },
    NoteChordElement {
        body: usize,
        duration: usize,
        post: Vec<String>,
    },
    ChordBody {
        elements: Vec<usize>,
    },
    ChordBodyElement {
        parts: Vec<Item>,
    },
    Pitch {
        name: String,
        quotes: String,
    },
    Duration {
        number: String,
        dots: u32,
    },
    SimpleElement {
        parts: Vec<Item>,
    },
    LyricElement(String),
}

#[derive(Clone, Debug)]
struct Node {
    parent: Option<usize>,
    kind: Kind,
}

#[derive(Default)]
struct Tree {
    nodes: Vec<Node>,
}

impl Tree {
    /// A new object, its object attributes taking it as their parent and
    /// those in its lists taking it where they have none yet.
    fn add(&mut self, kind: Kind) -> usize {
        let index = self.nodes.len();
        let (attributes, listed) = children(&kind);
        self.nodes.push(Node { parent: None, kind });
        for child in attributes {
            self.nodes[child].parent = Some(index);
        }
        for child in listed {
            self.adopt(index, child);
        }
        index
    }

    /// An attribute set to an object: it takes this parent, whatever it had.
    fn set_parent(&mut self, child: usize, parent: usize) {
        self.nodes[child].parent = Some(parent);
    }

    /// A list set with an object in it: it takes this parent only where it
    /// has none.
    fn adopt(&mut self, parent: usize, child: usize) {
        if self.nodes[child].parent.is_none() {
            self.nodes[child].parent = Some(parent);
        }
    }

    fn contents_mut(&mut self, node: usize) -> Result<&mut Vec<Item>> {
        match &mut self.nodes[node].kind {
            Kind::MusicList { contents } | Kind::Top { contents } => Ok(contents),
            _ => Err(lily_error(
                "Cannot get a currentMusicList from contextObject",
            )),
        }
    }

    /// `newlineIndent`: a newline and a space for every object above.
    fn newline_indent(&self, node: usize) -> String {
        let mut depth = 0;
        let mut current = self.nodes[node].parent;
        while let Some(parent) = current {
            depth += 1;
            current = self.nodes[parent].parent;
        }
        format!("\n{}", " ".repeat(depth))
    }

    /// `str()`: the object written out, a blank line closed up.
    fn str_of(&self, node: usize) -> String {
        self.string_output(node).replace("\n\n", "\n")
    }

    fn item(&self, item: &Item) -> String {
        match item {
            Item::Node(node) => self.str_of(*node),
            Item::Text(text) => text.clone(),
        }
    }

    /// `newlineSeparateStringOutputIfNotNone`.
    fn newline_separated(&self, node: usize, items: &[Item]) -> String {
        let indent = self.newline_indent(node);
        items.iter().map(|item| self.item(item) + &indent).collect()
    }

    /// `encloseCurly` of one object.
    fn enclose(&self, node: usize, inner: Option<String>) -> String {
        let Some(inner) = inner else {
            return " { } ".to_string();
        };
        let indent = self.newline_indent(node);
        format!(" {{ {indent}{inner}{indent} }} {indent}")
    }

    fn string_output(&self, node: usize) -> String {
        match &self.nodes[node].kind {
            Kind::Top { contents } => self.newline_separated(node, contents),
            Kind::Header { body } => {
                format!(
                    "\\header{}",
                    self.enclose(node, body.map(|body| self.str_of(body)))
                )
            }
            Kind::HeaderBody { assignments } => self.newline_separated(node, assignments),
            Kind::Assignment { id, value } => [id.as_str(), "=", &quote(value), " "].join(" "),
            Kind::Embedded(content) => content.clone(),
            Kind::ScoreBlock { body } => {
                format!("\\score {}", self.enclose(node, Some(self.str_of(*body))))
            }
            Kind::ScoreBody { music } | Kind::Music { composite: music } => {
                self.string_output(*music)
            }
            Kind::OutputDef { minimal_breaking } => {
                if *minimal_breaking {
                    "\\paper { page-breaking = #ly:minimal-breaking }".to_string()
                } else {
                    "\\paper { }".to_string()
                }
            }
            Kind::Layout => {
                let lines = [
                    "\\layout {",
                    " \\context {",
                    "   \\RemoveEmptyStaves",
                    "   \\override VerticalAxisGroup.remove-first = ##t",
                    " }",
                    "}",
                ];
                let indent = self.newline_indent(node);
                lines.iter().map(|line| format!("{line}{indent}")).collect()
            }
            Kind::MusicList { contents } => self.newline_separated(node, contents),
            Kind::Sequential { list, start_staff } => format!(
                "{{ {}{} }} {}",
                if *start_staff { "\\startStaff " } else { "" },
                self.string_output(*list),
                self.newline_indent(node)
            ),
            Kind::Simultaneous { list } => {
                let indent = self.newline_indent(node);
                format!("{indent}<< {} >>{indent}", self.string_output(*list))
            }
            Kind::SimpleMusic { chord } => self.string_output(*chord),
            Kind::ContextModification { list } => {
                let indent = self.newline_indent(node);
                format!(
                    "\\with  {{ {indent}{}{indent} }} {indent}",
                    list.join(&indent)
                )
            }
            Kind::Composite {
                prefix,
                grouped,
                lyrics,
            } => {
                let lyrics = lyrics.map(|lyrics| self.str_of(lyrics)).unwrap_or_default();
                let music = prefix.or(*grouped).expect("composite music holds music");
                format!("{}\n{lyrics}", self.str_of(music))
            }
            Kind::Grouped {
                simultaneous,
                sequential,
            } => self.str_of(
                simultaneous
                    .or(*sequential)
                    .expect("grouped music holds music"),
            ),
            Kind::OptionalId(content) => format!(" = {content}"),
            Kind::Prefix {
                kind,
                context,
                id,
                modification,
                music,
                fraction,
            } => {
                if *kind == "tuplet" {
                    return format!("\\tuplet {fraction} {} ", self.str_of(*music));
                }
                let mut out = format!("\\{kind} {context} ");
                if let Some(id) = id {
                    out += &(self.str_of(*id) + " ");
                }
                if let Some(modification) = modification {
                    out += &(self.str_of(*modification) + " ");
                }
                if context == "DrumStaff" {
                    out += "\\drummode ";
                }
                out + &self.str_of(*music) + " "
            }
            Kind::NewLyrics { lists } => lists
                .iter()
                .map(|list| format!("\\addlyrics {}", self.string_output(*list)))
                .collect(),
            Kind::EventChord {
                simple,
                post,
                note_chord,
            } => {
                if let Some(note_chord) = note_chord {
                    return self.str_of(*note_chord) + " ";
                }
                let mut out = simple.map(|simple| self.str_of(simple)).unwrap_or_default();
                for event in post {
                    out += &format!(" {event}");
                }
                out + " "
            }
            Kind::NoteChordElement {
                body,
                duration,
                post,
            } => {
                let mut out = self.str_of(*body);
                out += &(self.str_of(*duration) + " ");
                for event in post {
                    out += &format!("{event} ");
                }
                out
            }
            Kind::ChordBody { elements } => {
                let inner: Vec<String> = elements
                    .iter()
                    .map(|element| self.str_of(*element))
                    .collect();
                ["<", &inner.join(" "), "> "].join(" ")
            }
            Kind::ChordBodyElement { parts } => parts
                .iter()
                .map(|part| self.item(part))
                .collect::<Vec<_>>()
                .join(" "),
            Kind::Pitch { name, quotes } => format!("{name}{quotes} "),
            Kind::Duration { number, dots } => {
                let dots = ".".repeat(*dots as usize);
                if let Some((base, multiplier)) = number.split_once('*') {
                    format!("{base}{dots}*{multiplier} ")
                } else {
                    format!("{number}{dots} ")
                }
            }
            Kind::SimpleElement { parts } => parts.iter().map(|part| self.item(part)).collect(),
            Kind::LyricElement(text) => format!("{text} "),
        }
    }
}

/// The objects a kind holds as attributes, and those it holds in lists.
fn children(kind: &Kind) -> (Vec<usize>, Vec<usize>) {
    let nodes = |items: &[Item]| -> Vec<usize> {
        items
            .iter()
            .filter_map(|item| match item {
                Item::Node(node) => Some(*node),
                Item::Text(_) => None,
            })
            .collect()
    };
    match kind {
        Kind::Top { contents } | Kind::MusicList { contents } => (Vec::new(), nodes(contents)),
        Kind::HeaderBody { assignments } => (Vec::new(), nodes(assignments)),
        Kind::Header { body } => (body.iter().copied().collect(), Vec::new()),
        Kind::ScoreBlock { body } => (vec![*body], Vec::new()),
        Kind::ScoreBody { music } | Kind::Music { composite: music } => (vec![*music], Vec::new()),
        Kind::Sequential { list, .. } | Kind::Simultaneous { list } => (vec![*list], Vec::new()),
        Kind::SimpleMusic { chord } => (vec![*chord], Vec::new()),
        Kind::Composite {
            prefix,
            grouped,
            lyrics,
        } => (
            [*prefix, *grouped, *lyrics].into_iter().flatten().collect(),
            Vec::new(),
        ),
        Kind::Grouped {
            simultaneous,
            sequential,
        } => (
            [*simultaneous, *sequential].into_iter().flatten().collect(),
            Vec::new(),
        ),
        Kind::Prefix {
            id,
            modification,
            music,
            ..
        } => (
            [*id, *modification, Some(*music)]
                .into_iter()
                .flatten()
                .collect(),
            Vec::new(),
        ),
        Kind::NewLyrics { lists } => (Vec::new(), lists.clone()),
        Kind::EventChord {
            simple, note_chord, ..
        } => (
            [*simple, *note_chord].into_iter().flatten().collect(),
            Vec::new(),
        ),
        Kind::NoteChordElement { body, duration, .. } => (vec![*body, *duration], Vec::new()),
        Kind::ChordBody { elements } => (Vec::new(), elements.clone()),
        Kind::ChordBodyElement { parts } | Kind::SimpleElement { parts } => {
            (Vec::new(), nodes(parts))
        }
        _ => (Vec::new(), Vec::new()),
    }
}

/// `quoteString`: in double quotes, a space after.
fn quote(text: &str) -> String {
    format!("{} ", string_literal(text))
}

/// Text as one LilyPond string: in double quotes, with each backslash and
/// quote inside escaped, so nothing in it is read as LilyPond or Scheme.
fn string_literal(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// `makeLettersOnlyId`: every character not a letter turned into one.
fn letters_only(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_alphabetic() {
                c
            } else {
                char::from_u32(c as u32 % 26 + 97).unwrap_or('a')
            }
        })
        .collect()
}

// ------------------------------------------------------------ translator

/// Tracks the active LilyPond context while converting a score.
struct Converter<'a> {
    tree: Tree,
    top: usize,
    context: usize,
    stored: Vec<usize>,
    current_measure: Option<&'a Stream>,
    tuplet_depth: usize,
    irregular_measures: HashMap<usize, (Option<String>, FloatType)>,
    in_word: bool,
    /// The time signature last written, which a pickup with none of its
    /// own is a part of.
    meter: Option<TimeSignature>,
    /// Next generated identifier for an unnamed stream.
    unnamed: usize,
    suppress_measure_metadata: bool,
    ignore_page_layout: bool,
    automatic_staccato: bool,
    rest_direction_overrides: Vec<(FloatType, &'static str)>,
    rest_position_overrides: Vec<(FloatType, i32)>,
    split_rest_position: Option<i32>,
    staff_id: String,
    staff_index: Option<usize>,
    staff_has_pedal: bool,
    drum_kit: bool,
    staff_lowest_line: i32,
    measure_clefs: Vec<(FloatType, i32)>,
    marks: HashMap<usize, SpanMarks>,
    next_slur_id: usize,
    note_owners: HashMap<usize, (String, String)>,
    grace_padding: HashMap<usize, GracePadding>,
    cross_voice_slurs: Vec<CrossVoiceSlur>,
    beam_repairs: HashMap<usize, Beams>,
    automatic_bars: std::collections::HashSet<usize>,
    direction_graces: HashMap<(usize, u64), FloatType>,
    repeat_starts: HashMap<usize, u32>,
    open_repeat_barlines: std::collections::HashSet<usize>,
    alternative_starts: HashMap<usize, (bool, Vec<u32>)>,
    alternative_ends: HashMap<usize, bool>,
    measure_dynamics: Vec<(FloatType, String)>,
}

#[derive(Clone, Default)]
struct GracePadding {
    durations: std::rc::Rc<[String]>,
    index: usize,
    total: FloatType,
    remaining: FloatType,
}

impl GracePadding {
    fn skips(&self, before: bool) -> String {
        let durations = if before {
            &self.durations[..self.index]
        } else {
            &self.durations[self.index + 1..]
        };
        durations
            .iter()
            .map(|duration| format!("s{duration} "))
            .collect()
    }
}

struct CrossVoiceSlur {
    start_staff: String,
    end_staff: String,
    start_time: FloatType,
    end_time: FloatType,
    end_duration: FloatType,
    start_grace: Option<String>,
    end_grace: Option<String>,
    start_padding: GracePadding,
    end_padding: GracePadding,
    start_pitch: Pitch,
    end_pitch: Pitch,
    placement: Option<crate::notation::Placement>,
    line_type: Option<String>,
    id: usize,
}

#[derive(Clone, Default)]
struct SpanMarks {
    slur_starts: Vec<usize>,
    slur_stops: Vec<usize>,
    pedal_bounce: bool,
    ottava_start: Option<i8>,
    ottava_stop: bool,
    hairpin: hairpin::Events,
    lines: note_lines::Events,
}

/// Uses the stream identifier or assigns a stable sequential one.
fn stream_id(stream: &Stream, unnamed: &mut usize) -> String {
    match stream.id() {
        Some(id) => id.to_string(),
        None => {
            *unnamed += 1;
            format!("{}", 1_000_000 + *unnamed)
        }
    }
}

// Lyrics look up their associated voice across staves. MusicXML voice
// numbers are local to a part and can repeat on separate staves.
fn voice_id(staff: Option<usize>, voice: &str) -> String {
    match staff {
        Some(index) => string_literal(&format!("ossia-voice-{index}-{voice}")),
        None => string_literal(&format!("ossia-voice-{voice}")),
    }
}

fn is_part(stream: &Stream) -> bool {
    matches!(stream.kind(), StreamKind::Part | StreamKind::PartStaff)
}

fn measure_metadata(element: &StreamElement) -> bool {
    matches!(
        element,
        StreamElement::Clef(_)
            | StreamElement::Instrument(_)
            | StreamElement::KeySignature(_)
            | StreamElement::Key(_)
            | StreamElement::TimeSignature(_)
            | StreamElement::TextExpression(_)
            | StreamElement::RehearsalMark(_)
            | StreamElement::RepeatExpression(_)
            | StreamElement::ChordSymbol(_)
            | StreamElement::MetronomeMark(_)
            | StreamElement::Layout(_)
    )
}

fn dynamic_command(value: &str) -> Option<&str> {
    if value == "sffz" {
        return Some("#(make-dynamic-script \"sffz\")");
    }
    matches!(
        value,
        "ppppp"
            | "pppp"
            | "ppp"
            | "pp"
            | "p"
            | "mp"
            | "mf"
            | "f"
            | "ff"
            | "fff"
            | "ffff"
            | "fffff"
            | "sf"
            | "sfz"
            | "fp"
            | "rfz"
    )
    .then_some(value)
}

fn dynamic_expression(value: &str) -> String {
    if value.starts_with('#') {
        value.to_string()
    } else {
        format!("\\{value}")
    }
}

fn slur_pitch(element: &StreamElement) -> Option<&Pitch> {
    match element {
        StreamElement::Note(note) => Some(note.pitch()),
        StreamElement::Chord(chord) => chord.notes().first().map(Note::pitch),
        _ => None,
    }
}

fn collect_note_owners(
    stream: &Stream,
    staff: &str,
    voice: &str,
    owners: &mut HashMap<usize, (String, String)>,
) {
    let staff_name = if is_part(stream) {
        stream.id().map(letters_only).unwrap_or_default()
    } else {
        staff.to_string()
    };
    let voice_name = if stream.kind() == StreamKind::Voice {
        stream.id().unwrap_or("").to_string()
    } else {
        voice.to_string()
    };
    for event in stream {
        match event.element() {
            StreamElement::Stream(inner) => {
                collect_note_owners(inner, &staff_name, &voice_name, owners)
            }
            element if slur_pitch(element).is_some() => {
                owners.insert(
                    element as *const StreamElement as usize,
                    (staff_name.clone(), voice_name.clone()),
                );
            }
            _ => {}
        }
    }
}

fn grace_duration(element: &StreamElement) -> Result<Option<(String, FloatType)>> {
    let Some(duration) = element.duration().filter(|duration| duration.is_grace()) else {
        return Ok(None);
    };
    let (kind, dots) = duration
        .type_and_dots()
        .unwrap_or((crate::duration::DurationType::Eighth, 0));
    let written = Duration::from_type_with_dots(kind, dots);
    let (number, dots) = duration_number(&written)?;
    Ok(Some((
        format!("{number}{}", ".".repeat(dots as usize)),
        written.quarter_length(),
    )))
}

fn collect_grace_padding(
    stream: &Stream,
    padding: &mut HashMap<usize, GracePadding>,
) -> Result<()> {
    let events = stream.events();
    let mut start = 0;
    while start < events.len() {
        let offset = events[start].offset();
        let mut end = start + 1;
        while end < events.len() && events[end].offset() == offset {
            end += 1;
        }
        let mut grace = Vec::new();
        for event in &events[start..end] {
            if let StreamElement::Stream(inner) = event.element() {
                collect_grace_padding(inner, padding)?;
            } else if let Some((duration, quarters)) = grace_duration(event.element())? {
                grace.push((
                    event.element() as *const StreamElement as usize,
                    duration,
                    quarters,
                ));
            }
        }
        let durations: std::rc::Rc<[String]> = grace
            .iter()
            .map(|(_, duration, _)| duration.clone())
            .collect::<Vec<_>>()
            .into();
        let total = grace.iter().map(|(_, _, length)| length).sum();
        let mut remaining = 0.0;
        for (index, (key, _, length)) in grace.iter().enumerate().rev() {
            remaining += length;
            padding.insert(
                *key,
                GracePadding {
                    durations: durations.clone(),
                    index,
                    total,
                    remaining,
                },
            );
        }
        start = end;
    }
    Ok(())
}

// Independent rational approximations of adjacent skips can overflow
// LilyPond's moment arithmetic. Use the source grid when both ends fit.
fn direction_gap(measure: &Stream, from: FloatType, to: FloatType) -> Result<String> {
    if let Some(divisions) = measure.fine_divisions {
        let start = from * divisions as FloatType;
        let end = to * divisions as FloatType;
        if (start.round() - start).abs() < 1e-6 && (end.round() - end).abs() < 1e-6 {
            let ticks = end.round() - start.round();
            if ticks > 0.0 {
                return Ok(format!("4*{ticks}/{divisions}"));
            }
        }
    }
    scaled_duration(to - from)
}

fn scaled_duration(quarters: FloatType) -> Result<String> {
    use crate::common::numbertools::{OffsetQL, op_frac};
    let (numerator, denominator) = match op_frac(quarters)? {
        OffsetQL::Fraction {
            numerator,
            denominator,
        } => (numerator, denominator * 4),
        OffsetQL::Float(value) => ((value * 65536.0).round() as i64, 262144),
    };
    Ok(format!("1*{numerator}/{denominator}"))
}

impl<'a> Converter<'a> {
    fn prepare_spanners(&mut self, stream: &'a Stream) -> Result<()> {
        let leaves = stream.leaves();
        for span in stream.spanners() {
            use crate::spanner::{PedalObjectKind, PedalType, SpannerKind};
            if span.kind() == SpannerKind::PedalMark
                && span
                    .pedal()
                    .is_some_and(|pedal| pedal.pedal_type == Some(PedalType::Sustain))
            {
                for position in span.spanned().iter().flatten() {
                    if let Some((_, element @ StreamElement::PedalObject(mark))) =
                        leaves.get(*position).copied()
                        && mark.kind() == PedalObjectKind::Bounce
                    {
                        self.marks
                            .entry(element as *const StreamElement as usize)
                            .or_default()
                            .pedal_bounce = true;
                    }
                }
            }
            if !matches!(span.kind(), SpannerKind::Slur | SpannerKind::Ottava)
                && span.hairpin().is_none()
                && span.note_line.0.is_none()
            {
                continue;
            }
            let Some(first) = span
                .spanned()
                .first()
                .and_then(|i| *i)
                .and_then(|i| leaves.get(i))
            else {
                continue;
            };
            let Some(last) = span
                .spanned()
                .last()
                .and_then(|i| *i)
                .and_then(|i| leaves.get(i))
            else {
                continue;
            };
            let first_key = first.1 as *const StreamElement as usize;
            let last_key = last.1 as *const StreamElement as usize;
            if let Some(style) = span.note_line.0 {
                self.marks.entry(first_key).or_default().lines.start(
                    span,
                    style,
                    first_key == last_key,
                );
                if span.kind() == SpannerKind::TrillExtension && last_key != first_key {
                    self.marks.entry(last_key).or_default().lines.stop();
                }
                continue;
            }
            if let Some(style) = span.hairpin() {
                self.marks.entry(first_key).or_default().hairpin.start(
                    span.kind(),
                    span.placement(),
                    style,
                );
                self.marks.entry(last_key).or_default().hairpin.end(style);
                continue;
            }
            if span.kind() == SpannerKind::Ottava {
                self.marks.entry(first_key).or_default().ottava_start = span.ottava();
                self.marks.entry(last_key).or_default().ottava_stop = true;
                continue;
            }
            self.next_slur_id += 1;
            let id = self.next_slur_id;
            if let (Some(start_owner), Some(end_owner), Some(start_pitch), Some(end_pitch)) = (
                self.note_owners.get(&first_key),
                self.note_owners.get(&last_key),
                slur_pitch(first.1),
                slur_pitch(last.1),
            ) && start_owner != end_owner
                && (last.0 > first.0
                    || (last.0 == first.0
                        && first.1.duration().is_some_and(Duration::is_grace)
                        && (!last.1.duration().is_some_and(Duration::is_grace)
                            || self
                                .grace_padding
                                .get(&first_key)
                                .zip(self.grace_padding.get(&last_key))
                                .is_some_and(|(start, end)| start.remaining > end.remaining))))
                && (last.1.quarter_length() > 0.0
                    || last.1.duration().is_some_and(Duration::is_grace))
                && !start_owner.0.is_empty()
                && !end_owner.0.is_empty()
            {
                self.cross_voice_slurs.push(CrossVoiceSlur {
                    start_staff: start_owner.0.clone(),
                    end_staff: end_owner.0.clone(),
                    start_time: first.0,
                    end_time: last.0,
                    end_duration: last.1.quarter_length(),
                    start_grace: grace_duration(first.1)?.map(|(duration, _)| duration),
                    end_grace: grace_duration(last.1)?.map(|(duration, _)| duration),
                    start_padding: self
                        .grace_padding
                        .get(&first_key)
                        .cloned()
                        .unwrap_or_default(),
                    end_padding: self
                        .grace_padding
                        .get(&last_key)
                        .cloned()
                        .unwrap_or_default(),
                    start_pitch: span
                        .slur_pitches()
                        .map_or_else(|| start_pitch.clone(), |pitches| pitches.0.clone()),
                    end_pitch: span
                        .slur_pitches()
                        .map_or_else(|| end_pitch.clone(), |pitches| pitches.1.clone()),
                    placement: span.placement(),
                    line_type: span.line_type().map(str::to_string),
                    id,
                });
            } else {
                self.marks
                    .entry(first_key)
                    .or_default()
                    .slur_starts
                    .push(id);
                self.marks.entry(last_key).or_default().slur_stops.push(id);
            }
        }
        for event in stream {
            if let StreamElement::Stream(inner) = event.element() {
                self.prepare_spanners(inner)?;
            }
        }
        Ok(())
    }

    fn prepare_repeats(&mut self, stream: &'a Stream) -> Result<()> {
        let measures: Vec<&Stream> = stream
            .events()
            .iter()
            .filter_map(|event| match event.element() {
                StreamElement::Stream(inner) if inner.kind() == StreamKind::Measure => {
                    Some(&**inner)
                }
                _ => None,
            })
            .collect();
        let mut starts = Vec::new();
        let mut implicit = 0;
        for (index, measure) in measures.iter().enumerate() {
            if measure.left_barline().and_then(|b| b.repeat_direction())
                == Some(RepeatDirection::Start)
            {
                starts.push(index);
            }
            if let Some(bar) = measure
                .right_barline()
                .filter(|b| b.repeat_direction() == Some(RepeatDirection::End))
            {
                let start = starts.pop().unwrap_or(implicit);
                self.repeat_starts.insert(
                    measures[start] as *const Stream as usize,
                    bar.repeat_times().unwrap_or(2),
                );
                implicit = index + 1;
            }
        }
        for index in starts {
            self.open_repeat_barlines
                .insert(measures[index] as *const Stream as usize);
        }
        // Associate consecutive complete endings with the repeat that closes
        // their first branch. Leave other repeat structures untouched.
        for (end, measure) in measures.iter().enumerate() {
            if measure.right_barline().and_then(|b| b.repeat_direction())
                != Some(RepeatDirection::End)
                || !measure.ending().is_some_and(|ending| ending.stops())
            {
                continue;
            }
            let Some(first) = (0..=end).rev().find(|&index| {
                measures[index]
                    .ending()
                    .is_some_and(|ending| ending.starts())
            }) else {
                continue;
            };
            if !(first..=end).all(|index| measures[index].ending().is_some()) {
                continue;
            }
            let mut last = end;
            while last + 1 < measures.len() && measures[last + 1].ending().is_some() {
                last += 1;
            }
            if last == end
                || !measures[last].ending().is_some_and(|ending| ending.stops())
                || (first..=last).any(|index| {
                    let measure = measures[index];
                    self.repeat_starts
                        .contains_key(&(measure as *const Stream as usize))
                        || measure
                            .ending()
                            .is_some_and(|ending| ending.numbers().contains(&0))
                })
            {
                continue;
            }
            for (index, measure) in measures.iter().enumerate().take(last + 1).skip(first) {
                let ending = measure.ending().unwrap();
                let key = *measure as *const Stream as usize;
                if ending.starts() {
                    self.alternative_starts
                        .insert(key, (index == first, ending.numbers().to_vec()));
                }
                if ending.stops() {
                    self.alternative_ends.insert(key, index == last);
                }
            }
        }
        for event in stream {
            if let StreamElement::Stream(inner) = event.element() {
                self.prepare_repeats(inner)?;
            }
        }
        Ok(())
    }

    fn new() -> Self {
        let mut tree = Tree::default();
        let top = tree.add(Kind::Top {
            contents: Vec::new(),
        });
        Self {
            tree,
            top,
            context: top,
            stored: Vec::new(),
            current_measure: None,
            tuplet_depth: 0,
            irregular_measures: HashMap::new(),
            in_word: false,
            meter: None,
            unnamed: 0,
            suppress_measure_metadata: false,
            ignore_page_layout: false,
            automatic_staccato: false,
            rest_direction_overrides: Vec::new(),
            rest_position_overrides: Vec::new(),
            split_rest_position: None,
            staff_id: String::new(),
            staff_index: None,
            staff_has_pedal: false,
            drum_kit: false,
            staff_lowest_line: 31,
            measure_clefs: Vec::new(),
            marks: HashMap::new(),
            next_slur_id: 0,
            note_owners: HashMap::new(),
            grace_padding: HashMap::new(),
            cross_voice_slurs: Vec::new(),
            beam_repairs: HashMap::new(),
            automatic_bars: Default::default(),
            direction_graces: HashMap::new(),
            repeat_starts: HashMap::new(),
            open_repeat_barlines: std::collections::HashSet::new(),
            alternative_starts: HashMap::new(),
            alternative_ends: HashMap::new(),
            measure_dynamics: Vec::new(),
        }
    }

    fn new_context(&mut self, context: usize) {
        self.stored.push(self.context);
        self.context = context;
    }

    fn restore_context(&mut self) {
        self.context = self.stored.pop().unwrap_or(self.top);
    }

    /// Appends an object to the context's contents and gives it the context
    /// as its parent.
    fn append_to_context(&mut self, node: usize) -> Result<()> {
        let context = self.context;
        self.tree.contents_mut(context)?.push(Item::Node(node));
        self.tree.set_parent(node, context);
        Ok(())
    }

    fn embedded(&mut self, content: impl Into<String>) -> usize {
        self.tree.add(Kind::Embedded(content.into()))
    }

    /// `loadObjectFromScore`.
    fn load_score(&mut self, score: &'a Stream, options: &LilyOptions) -> Result<()> {
        let (repairs, isolated) = beams::repairs(score);
        self.beam_repairs = repairs;
        collect_note_owners(score, "", "", &mut self.note_owners);
        collect_grace_padding(score, &mut self.grace_padding)?;
        self.prepare_spanners(score)?;
        self.prepare_repeats(score)?;
        self.prepare_boundaries(score);
        let version = self.embedded(format!(
            "\\version {}",
            quote(&format!("{}.{}", options.version.0, options.version.1))
        ));
        let header = self.tree.add(Kind::Header { body: None });
        let score_block = self.score_block(score)?;
        // LilyPond's optimal page breaker can assert on imported forced breaks.
        let minimal_breaking = !self.ignore_page_layout
            && score.leaves().iter().any(|(_, element)| {
                matches!(
                    element,
                    StreamElement::Layout(crate::layout::Layout::Page(_))
                )
            });
        let output = self.tree.add(Kind::OutputDef { minimal_breaking });
        let layout = self.tree.add(Kind::Layout);
        let warning = (isolated > 0).then(|| {
            self.embedded(format!(
                "#(ly:warning \"Ossia MusicXML: isolated beam marks omitted: {isolated}\")"
            ))
        });
        let contents: Vec<Item> = [
            Some(version),
            warning,
            Some(header),
            Some(score_block),
            Some(output),
            Some(layout),
        ]
        .into_iter()
        .flatten()
        .map(Item::Node)
        .collect();
        if let Some(metadata) = score.metadata() {
            self.set_header(metadata, header);
        }
        // An unbalanced tuplet can leave the writer in the wrong context.
        let context = self.context;
        if matches!(self.tree.nodes[context].kind, Kind::Composite { .. }) {
            return Err(lily_error(
                "a tuplet opened and never closed, or closed and never opened, leaves nowhere to write the score",
            ));
        }
        for item in &contents {
            if let Item::Node(node) = item {
                self.tree.adopt(context, *node);
            }
        }
        *self.tree.contents_mut(context)? = contents;
        Ok(())
    }

    /// `setHeaderFromMetadata`: the best title and the alternative title.
    fn set_header(&mut self, metadata: &Metadata, header: usize) {
        let body = self.tree.add(Kind::HeaderBody {
            assignments: Vec::new(),
        });
        if let Kind::Header { body: held } = &mut self.tree.nodes[header].kind {
            *held = Some(body);
        }
        self.tree.set_parent(body, header);
        let best = ["title", "popularTitle", "alternativeTitle", "movementName"]
            .iter()
            .find_map(|name| metadata.title_text(name).filter(|title| !title.is_empty()));
        for (id, value) in [
            ("title", best),
            (
                "subtitle",
                metadata
                    .title_text("alternativeTitle")
                    .filter(|title| !title.is_empty()),
            ),
        ] {
            let Some(value) = value else {
                continue;
            };
            let assignment = self.tree.add(Kind::Assignment {
                id: id.to_string(),
                value,
            });
            if let Kind::HeaderBody { assignments } = &mut self.tree.nodes[body].kind {
                assignments.push(Item::Node(assignment));
            }
            self.tree.set_parent(assignment, body);
        }
    }

    /// `lyScoreBlockFromScore`.
    fn score_block(&mut self, score: &'a Stream) -> Result<usize> {
        let composite = self.tree.add(Kind::Composite {
            prefix: None,
            grouped: None,
            lyrics: None,
        });
        self.new_context(composite);
        let parts = score.parts();
        if parts.is_empty() {
            let prefix = self.prefix_from_stream(score, None, None, false, None)?;
            if let Kind::Composite { prefix: held, .. } = &mut self.tree.nodes[composite].kind {
                *held = Some(prefix);
            }
            self.tree.set_parent(prefix, composite);
        } else {
            let grouped = self.grouped_from_parts(&parts, score)?;
            if let Kind::Composite { grouped: held, .. } = &mut self.tree.nodes[composite].kind {
                *held = Some(grouped);
            }
            self.tree.set_parent(grouped, composite);
        }
        let music = self.tree.add(Kind::Music { composite });
        let body = self.tree.add(Kind::ScoreBody { music });
        let block = self.tree.add(Kind::ScoreBlock { body });
        self.restore_context();
        Ok(block)
    }

    /// Plan meter changes and report whether all parts share a bar grid.
    fn prepare_irregular_measures(&mut self, parts: &[&Stream]) -> Result<bool> {
        let rows: Vec<Vec<&Stream>> = parts
            .iter()
            .map(|part| {
                part.events()
                    .iter()
                    .filter_map(|event| match event.element() {
                        StreamElement::Stream(measure) if measure.kind() == StreamKind::Measure => {
                            Some(measure.as_ref())
                        }
                        _ => None,
                    })
                    .collect()
            })
            .collect();
        let Some(first) = rows.first() else {
            return Ok(false);
        };
        if first.is_empty() || rows.iter().any(|row| row.len() != first.len()) {
            return Ok(false);
        }
        let mut meters = vec![None; rows.len()];
        let mut plans = HashMap::new();
        let mut previous_irregular = false;
        let mut regular_gaps = Vec::new();
        let mut aligned = true;
        for index in 0..first.len() {
            for (row, meter) in rows.iter().zip(&mut meters) {
                if row[index].number() != first[index].number() {
                    return Ok(false);
                }
                *meter = meter_of(row[index], meter.clone());
            }
            let Some(signature) = meters[0].as_ref() else {
                return Ok(false);
            };
            if meters.iter().flatten().any(|other| {
                other.numerator() != signature.numerator()
                    || other.denominator() != signature.denominator()
            }) {
                return Ok(false);
            }
            let expected = signature.bar_quarter_length();
            let mut lengths = rows.iter().map(|row| {
                let bar = row[index];
                bar.end_offset().max(bar.staff_duration)
            });
            let actual = lengths.clone().fold(0.0, FloatType::max);
            let irregular = actual > expected + 1e-9 && first[index].padding_left() == 0.0;
            // A timing change at the opening would hide the printed initial meter.
            if index == 0 && irregular {
                return Ok(false);
            }
            let change = if irregular {
                let value = scaled_duration(actual)?;
                let Some(fraction) = value.strip_prefix("1*") else {
                    return Ok(false);
                };
                let Some((n, d)) = fraction.split_once('/') else {
                    return Ok(false);
                };
                let (Ok(n), Ok(d)) = (n.parse::<u32>(), d.parse::<u32>()) else {
                    return Ok(false);
                };
                let (mut x, mut y) = (n, d);
                while y != 0 {
                    (x, y) = (y, x % y);
                }
                if x == 0 {
                    return Ok(false);
                }
                let (n, d) = (n / x, d / x);
                if n == 0 || n > 255 || d == 0 || d > 128 || !d.is_power_of_two() {
                    return Ok(false);
                }
                Some(format!("{n}/{d}"))
            } else if previous_irregular {
                Some(format!(
                    "{}/{}",
                    signature.numerator(),
                    signature.denominator()
                ))
            } else {
                None
            };
            // In a numbered, metered bar a complete peer can establish
            // the downbeat. Missing time on a split staff is already
            // covered by its part's shared duration.
            if !irregular && lengths.any(|len| len < actual - 1e-9) {
                let anchored = index > 0
                    && (actual - expected).abs() < 1e-9
                    && rows.iter().all(|row| !row[index].is_measure_fragment())
                    && meters.iter().all(|meter| {
                        meter.as_ref().is_some_and(|m| {
                            !m.symbol()
                                .is_some_and(|symbol| symbol.starts_with("senza:"))
                        })
                    });
                if !anchored {
                    aligned = false;
                } else {
                    for row in &rows {
                        let bar = row[index];
                        let gap = actual - bar.end_offset();
                        if gap > 1e-9 {
                            regular_gaps.push((bar as *const Stream as usize, gap));
                        }
                    }
                }
            }
            if let Some(signature) = change {
                for row in &rows {
                    let measure = row[index];
                    let padding = if irregular {
                        (actual - measure.end_offset()).max(0.0)
                    } else {
                        0.0
                    };
                    plans.insert(
                        measure as *const Stream as usize,
                        (Some(signature.clone()), padding),
                    );
                }
            }
            previous_irregular = irregular;
        }
        // A mismatched pickup or split bar makes ordinal alignment
        // ambiguous. Keep the original overfull-bar plan in that case.
        if aligned {
            for (key, gap) in regular_gaps {
                plans.entry(key).or_insert((None, 0.0)).1 = gap;
            }
        }
        self.irregular_measures = plans;
        Ok(aligned)
    }

    /// `lyGroupedMusicListFromScoreWithParts`.
    fn grouped_from_parts(&mut self, parts: &[&'a Stream], score: &Stream) -> Result<usize> {
        let grouped = self.tree.add(Kind::Grouped {
            simultaneous: None,
            sequential: None,
        });
        let list = self.tree.add(Kind::MusicList {
            contents: Vec::new(),
        });
        let simultaneous = self.tree.add(Kind::Simultaneous { list });
        if let Kind::Grouped {
            simultaneous: held, ..
        } = &mut self.tree.nodes[grouped].kind
        {
            *held = Some(simultaneous);
        }
        self.tree.set_parent(simultaneous, grouped);
        self.new_context(list);
        let mut composites = Vec::new();
        for (index, part) in parts.iter().enumerate() {
            self.staff_index = (parts.len() > 1).then_some(index);
            let prefix = self.prefix_from_stream(part, None, None, false, None)?;
            let ties = written_ties::overlays(part, &self.staff_id, &self.note_owners)?;
            composites.push((prefix, ties));
        }
        self.restore_context();
        for (composite, _) in &composites {
            self.tree.adopt(list, *composite);
        }
        let mut groups = Vec::new();
        for group in score.staff_groups() {
            let positions = group.parts();
            if group.symbol() != Some("brace")
                || group.bar_together() != Some(crate::stream::BarTogether::Yes)
                || positions.len() < 2
            {
                continue;
            }
            let first = positions[0];
            let last = positions[positions.len() - 1];
            if last >= parts.len()
                || positions.iter().copied().ne(first..=last)
                || groups
                    .iter()
                    .any(|&(start, end)| first <= end && start <= last)
            {
                continue;
            }
            groups.push((first, last));
        }
        let mut items = Vec::new();
        // A recording lead-in delays playback without extending the pickup.
        let delay = score
            .metadata()
            .map_or(&[][..], |m| m.get("ossia:playback-lead-in-ms"));
        let ms = match delay {
            [] => 0,
            [field] => field
                .text()
                .trim()
                .parse::<u32>()
                .map_err(|_| lily_error("invalid playback lead-in"))?,
            _ => return Err(lily_error("multiple playback lead-ins")),
        };
        if ms > 0 {
            items.push(Item::Text(format!(
                "\\new Devnull {{ \\grace {{ s4*{ms}/225 }} s1*1/1920 }} "
            )));
        }
        for (index, (composite, ties)) in composites.into_iter().enumerate() {
            if groups.iter().any(|&(first, _)| first == index) {
                items.push(Item::Text("\\new PianoStaff << ".to_string()));
            }
            items.push(Item::Node(composite));
            items.extend(ties);
            items.extend(
                lyrics::voice_tracks(parts[index], (parts.len() > 1).then_some(index))?
                    .into_iter()
                    .map(Item::Text),
            );
            if groups.iter().any(|&(_, last)| last == index) {
                items.push(Item::Text(">> ".to_string()));
            }
        }
        // LilyPond slurs cannot cross voices. A silent, hidden voice visits
        // both original pitches and staves without duplicating sounding notes.
        for span in &self.cross_voice_slurs {
            let start = format!(
                "{}{}",
                base_name(&span.start_pitch),
                octave_marks(&span.start_pitch)?
            );
            let end = format!(
                "{}{}",
                base_name(&span.end_pitch),
                octave_marks(&span.end_pitch)?
            );
            let initial = if span.start_time > 0.0 {
                format!("s{} ", scaled_duration(span.start_time)?)
            } else {
                String::new()
            };
            let gap = span.end_time - span.start_time;
            let same_beat_graces =
                gap == 0.0 && span.start_grace.is_some() && span.end_grace.is_some();
            let same_beat = if same_beat_graces {
                let leading = span.start_padding.total.max(span.end_padding.total)
                    - span.start_padding.remaining;
                let skip = if leading > 0.0 {
                    format!("s{} ", scaled_duration(leading)?)
                } else {
                    String::new()
                };
                Some(format!(
                    "\\grace {{ {skip}{start}{}\\={} ( \\change Staff = {} {end}{}\\={} ) }}",
                    scaled_duration(span.start_padding.remaining - span.end_padding.remaining)?,
                    span.id,
                    span.end_staff,
                    scaled_duration(span.end_padding.remaining)?,
                    span.id
                ))
            } else {
                None
            };
            let start_event = if same_beat_graces {
                String::new()
            } else if let Some(duration) = &span.start_grace {
                let skip = if gap > 0.0 {
                    format!("s{} ", scaled_duration(gap)?)
                } else {
                    String::new()
                };
                format!(
                    "\\grace {{ {}{start}{duration}\\={} ( {} }} {skip}",
                    span.start_padding.skips(true),
                    span.id,
                    span.start_padding.skips(false)
                )
            } else {
                format!("{start}{}\\={} ( ", scaled_duration(gap)?, span.id)
            };
            let end_event = if same_beat_graces {
                String::new()
            } else if let Some(duration) = &span.end_grace {
                format!(
                    "\\grace {{ {}{end}{duration}\\={} ) {} }}",
                    span.end_padding.skips(true),
                    span.id,
                    span.end_padding.skips(false)
                )
            } else {
                format!(
                    "{end}{}\\={} )",
                    scaled_duration(span.end_duration)?,
                    span.id
                )
            };
            let direction = match span.placement {
                Some(crate::notation::Placement::Above) => "\\slurUp ",
                Some(crate::notation::Placement::Below) => "\\slurDown ",
                None => "",
            };
            let line = match span.line_type.as_deref() {
                Some("dashed") => "\\slurDashed ",
                Some("dotted") => "\\slurDotted ",
                _ => "",
            };
            let events = same_beat.unwrap_or_else(|| {
                format!(
                    "{start_event}\\change Staff = {} {end_event}",
                    span.end_staff
                )
            });
            let overlay = format!(
                "\\context Staff = {} \\new Voice \\with {{ \\remove \"Note_performer\" }} {{ \\hideNotes \\voiceFour \\autoBeamOff \\override NoteColumn.ignore-collision = ##t {direction}{line}{initial}{events} }}",
                span.start_staff,
            );
            items.push(Item::Text(overlay));
        }
        if let Kind::MusicList { contents } = &mut self.tree.nodes[list].kind {
            *contents = items;
        }
        Ok(grouped)
    }

    /// `lyPrefixCompositeMusicFromStream`.
    fn prefix_from_stream(
        &mut self,
        stream: &'a Stream,
        context_type: Option<&str>,
        kind: Option<&'static str>,
        start_staff: bool,
        voice_style: Option<&str>,
    ) -> Result<usize> {
        let id_text = stream_id(stream, &mut self.unnamed);
        if is_part(stream) {
            self.drum_kit = stream.drum_kit;
            self.staff_has_pedal = stream.events().iter().any(|event| {
                matches!(event.element(), StreamElement::Stream(bar)
                    if bar.events().iter().any(|item| matches!(item.element(), StreamElement::PedalBoundary(_))))
            });
            self.staff_id = letters_only(&id_text);
            self.staff_lowest_line = 31;
            self.measure_clefs.clear();
        }
        let (context, id) = match context_type {
            Some(context) => (
                context.to_string(),
                Some(self.tree.add(Kind::OptionalId(letters_only(&id_text)))),
            ),
            None if is_part(stream) => (
                "Staff".to_string(),
                Some(self.tree.add(Kind::OptionalId(letters_only(&id_text)))),
            ),
            None if stream.kind() == StreamKind::Voice && stream.id().is_some() => (
                "Voice".to_string(),
                Some(
                    self.tree
                        .add(Kind::OptionalId(voice_id(self.staff_index, &id_text))),
                ),
            ),
            None => ("Voice".to_string(), None),
        };
        let context = match context.as_str() {
            "Staff" if self.drum_kit => "DrumStaff".to_string(),
            "Voice" if self.drum_kit => "DrumVoice".to_string(),
            _ => context,
        };
        let mut modifications = Vec::new();
        if crate::makenotation::beams_made(stream) {
            modifications.push("\\autoBeamOff ".to_string());
        }
        let lines = staff_lines(stream);
        if lines != 5 {
            modifications.push(format!("\\override StaffSymbol.line-count = #{lines}"));
        }
        let lyrics = self.new_lyrics(stream);
        let sequential = self.sequential_from_stream(stream, start_staff)?;
        if let Some(style) = voice_style {
            let list = match self.tree.nodes[sequential].kind {
                Kind::Sequential { list, .. } => list,
                _ => unreachable!(),
            };
            self.tree
                .contents_mut(list)?
                .insert(0, Item::Text(format!("{style} ")));
        }
        let grouped = self.tree.add(Kind::Grouped {
            simultaneous: None,
            sequential: Some(sequential),
        });
        let composite = self.tree.add(Kind::Composite {
            prefix: None,
            grouped: Some(grouped),
            lyrics: Some(lyrics),
        });
        let music = self.tree.add(Kind::Music { composite });
        let modification = (!modifications.is_empty()).then(|| {
            self.tree.add(Kind::ContextModification {
                list: modifications,
            })
        });
        Ok(self.tree.add(Kind::Prefix {
            kind: kind.unwrap_or(
                if stream.kind() == StreamKind::Voice && stream.id().is_some() {
                    "context"
                } else {
                    "new"
                },
            ),
            context,
            id,
            modification,
            music,
            fraction: String::new(),
        }))
    }

    /// `lyNewLyricsFromStream`.
    fn new_lyrics(&mut self, stream: &Stream) -> usize {
        let mut lists = Vec::new();
        if stream.kind() == StreamKind::Voice {
            return self.tree.add(Kind::NewLyrics { lists });
        }
        for (_, lyrics) in stream_lyrics(stream) {
            let mut items = vec![Item::Text("\\set ignoreMelismata = ##t ".to_string())];
            self.in_word = false;
            for lyric in lyrics {
                let text = self.lyric_text(lyric);
                items.push(Item::Node(self.tree.add(Kind::LyricElement(text))));
            }
            self.in_word = false;
            let list = self.tree.add(Kind::MusicList { contents: items });
            let sequential = self.tree.add(Kind::Sequential {
                list,
                start_staff: false,
            });
            lists.push(self.tree.add(Kind::Grouped {
                simultaneous: None,
                sequential: Some(sequential),
            }));
        }
        self.tree.add(Kind::NewLyrics { lists })
    }

    /// `lyLyricElementFromM21Lyric`.
    fn lyric_text(&mut self, lyric: Option<&crate::notation::Lyric>) -> String {
        let mut in_word = self.in_word;
        let text = match lyric {
            None => " _ ".to_string(),
            Some(lyric) if lyric.text().is_empty() => " _ ".to_string(),
            Some(lyric) => {
                let mut text = string_literal(&lyric.text());
                match lyric.syllabic() {
                    Syllabic::End => {
                        in_word = false;
                    }
                    Syllabic::Begin | Syllabic::Middle => {
                        text += " --";
                        in_word = true;
                    }
                    _ => {}
                }
                if lyric.extend {
                    text += " __";
                }
                text
            }
        };
        self.in_word = in_word;
        text
    }

    /// `lySequentialMusicFromStream`.
    fn sequential_from_stream(&mut self, stream: &'a Stream, start_staff: bool) -> Result<usize> {
        let list = self.tree.add(Kind::MusicList {
            contents: Vec::new(),
        });
        let sequential = self.tree.add(Kind::Sequential { list, start_staff });
        self.new_context(list);
        self.append_stream(stream)?;
        if let Some(bar) = self.close_measure() {
            // Appended, so it takes no parent.
            self.tree.contents_mut(list)?.push(Item::Node(bar));
        }
        self.restore_context();
        Ok(sequential)
    }

    fn playback_dynamics(&mut self, offset: FloatType, dynamic_index: &mut usize) -> Result<()> {
        while let Some((at, value)) = self.measure_dynamics.get(*dynamic_index) {
            if *at > offset + 1e-9 {
                break;
            }
            if let Some(value) = dynamic_command(value) {
                let command = self.embedded(format!(
                    "\\once \\omit DynamicText <>{} ",
                    dynamic_expression(value)
                ));
                self.append_to_context(command)?;
            }
            *dynamic_index += 1;
        }
        Ok(())
    }

    /// `appendObjectsToContextFromStream`: the stream's elements a group of
    /// those at one offset at a time, voices together at once.
    fn append_stream(&mut self, stream: &'a Stream) -> Result<()> {
        let events = stream.events();
        let mut start = 0;
        let graces = grace::roles(stream);
        let mut display_staff = None;
        let mut dynamic_index = 0;
        let mut cursor: FloatType = 0.0;
        while start < events.len() {
            let offset = events[start].offset();
            let mut end = start + 1;
            while end < events.len() && events[end].offset() == offset {
                end += 1;
            }
            let group = &events[start..end];
            let has_timed_notes = group.iter().any(|event| {
                matches!(
                    event.element(),
                    StreamElement::Note(_)
                        | StreamElement::Chord(_)
                        | StreamElement::Rest(_)
                        | StreamElement::Unpitched(_)
                        | StreamElement::PercussionChord(_)
                )
            });
            if has_timed_notes && matches!(stream.kind(), StreamKind::Voice | StreamKind::Measure) {
                let gap = offset - cursor;
                if gap > 1e-9 {
                    let skip = self.embedded(format!("s{} ", scaled_duration(gap)?));
                    self.append_to_context(skip)?;
                }
                cursor = cursor.max(
                    offset
                        + group
                            .iter()
                            .map(|event| event.element().quarter_length())
                            .fold(0.0, FloatType::max),
                );
            }
            // The playback dynamic must follow all grace attacks at this beat.
            let on_beat = group
                .iter()
                .find(|event| event.element().quarter_length() > 0.0);
            let dynamic_target = on_beat.filter(|_| {
                has_timed_notes && matches!(stream.kind(), StreamKind::Voice | StreamKind::Measure)
            });
            self.split_rest_position = None;
            if stream.kind() == StreamKind::Voice
                && group.iter().any(
                    |event| matches!(event.element(), StreamElement::Rest(rest) if !rest.hidden()),
                )
            {
                self.split_rest_position = self
                    .rest_position_overrides
                    .iter()
                    .find(|(at, _)| (*at - offset).abs() < 1e-9)
                    .map(|(_, pos)| *pos);
                if let Some((_, position)) = self
                    .rest_position_overrides
                    .iter()
                    .find(|(at, _)| (*at - offset).abs() < 1e-9)
                    .copied()
                {
                    let command = self.embedded(format!(
                        "\\once \\override Rest.staff-position = #{position}"
                    ));
                    self.append_to_context(command)?;
                }
                if let Some((_, direction)) = self
                    .rest_direction_overrides
                    .iter()
                    .find(|(at, _)| (*at - offset).abs() < 1e-9)
                    .copied()
                {
                    let command =
                        self.embedded(format!("\\once \\override Rest.direction = #{direction}"));
                    self.append_to_context(command)?;
                }
            }
            if group.len() == 1 {
                if !(stream.kind() == StreamKind::Measure
                    && matches!(
                        group[0].element(),
                        StreamElement::Dynamic(_)
                            | StreamElement::PedalObject(_)
                            | StreamElement::PedalBoundary(_)
                    ))
                {
                    if dynamic_target.is_some() {
                        self.playback_dynamics(offset, &mut dynamic_index)?;
                    }
                    self.change_staff(&mut display_staff, group[0].display_staff.as_deref())?;
                    self.append_with_graces(group[0].element(), &graces)?;
                }
            } else {
                let voices: Vec<&'a Stream> = group
                    .iter()
                    .filter_map(|event| match event.element() {
                        StreamElement::Stream(inner) if inner.kind() == StreamKind::Voice => {
                            Some(&**inner)
                        }
                        _ => None,
                    })
                    .collect();
                if !voices.is_empty() {
                    let grouped = self.tree.add(Kind::Grouped {
                        simultaneous: None,
                        sequential: None,
                    });
                    let list = self.tree.add(Kind::MusicList {
                        contents: Vec::new(),
                    });
                    let simultaneous = self.tree.add(Kind::Simultaneous { list });
                    if let Kind::Grouped {
                        simultaneous: held, ..
                    } = &mut self.tree.nodes[grouped].kind
                    {
                        *held = Some(simultaneous);
                    }
                    self.tree.set_parent(simultaneous, grouped);
                    let mut composites = Vec::new();
                    let single = voices.len() == 1;
                    let automatic_staccato = !single
                        && !self.drum_kit
                        && !stream.receives_cross_staff_notes
                        && !has_timed_notes
                        && marks::one_written_voice(&voices);
                    // Choose each rest against the sounding pitches and other
                    // rests at this time, relative to the active clef. Keep a
                    // deterministic distance from noteheads and rest glyphs.
                    let mut positions: Vec<Vec<(FloatType, i32)>> = vec![Vec::new(); voices.len()];
                    if voices.len() >= 3 {
                        let mut used: Vec<(FloatType, FloatType, i32, i32)> = Vec::new();
                        for (index, voice) in voices.iter().enumerate() {
                            for event in voice.events() {
                                if !matches!(event.element(), StreamElement::Rest(rest) if !rest.hidden())
                                {
                                    continue;
                                }
                                let at = event.offset();
                                let end = at + event.element().quarter_length();
                                let height = match event.element() {
                                    StreamElement::Rest(rest) => {
                                        match rest.duration().type_and_dots().map(|(kind, _)| kind)
                                        {
                                            Some(
                                                crate::duration::DurationType::Whole
                                                | crate::duration::DurationType::Half,
                                            ) => 2,
                                            Some(crate::duration::DurationType::ThirtySecond) => 12,
                                            Some(crate::duration::DurationType::SixtyFourth) => 14,
                                            Some(
                                                crate::duration::DurationType::HundredTwentyEighth,
                                            ) => 16,
                                            Some(
                                                crate::duration::DurationType::TwoHundredFiftySixth
                                                | crate::duration::DurationType::FiveHundredTwelfth
                                                | crate::duration::DurationType::TenTwentyFourth
                                                | crate::duration::DurationType::TwentyFortyEighth,
                                            ) => 20,
                                            _ => 8,
                                        }
                                    }
                                    _ => 8,
                                };
                                let lowest = self
                                    .measure_clefs
                                    .iter()
                                    .filter(|(time, _)| *time <= at + 1e-9)
                                    .map(|(_, line)| *line)
                                    .next_back()
                                    .unwrap_or(self.staff_lowest_line);
                                let mut obstacles = Vec::new();
                                for other in &voices {
                                    for item in other.events() {
                                        if item.offset() > at + 1e-9
                                            || item.offset() + item.element().quarter_length()
                                                <= at + 1e-9
                                        {
                                            continue;
                                        }
                                        match item.element() {
                                            StreamElement::Note(n) => obstacles.push(
                                                n.pitch().diatonic_note_number() - lowest - 4,
                                            ),
                                            StreamElement::Chord(chord) => {
                                                obstacles.extend(chord.notes().iter().map(|n| {
                                                    n.pitch().diatonic_note_number() - lowest - 4
                                                }))
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                                let occupied: Vec<(i32, i32)> = used
                                    .iter()
                                    .filter(|(start, stop, _, _)| {
                                        *start < end - 1e-9 && *stop > at + 1e-9
                                    })
                                    .map(|(_, _, p, h)| (*p, *h))
                                    .collect();
                                let preferred = if index % 2 == 0 { 4 } else { -4 };
                                let mut candidates: Vec<i32> = (-128i32..=128)
                                    .step_by(2)
                                    .filter(|pos| {
                                        obstacles.iter().all(|n| (*pos - *n).abs() >= height + 2)
                                            && occupied.iter().all(|(r, h)| {
                                                (*pos - *r).abs() >= height.max(*h) + 2
                                            })
                                    })
                                    .collect();
                                candidates.sort_by_key(|pos| {
                                    (
                                        (pos - preferred).abs() + (pos.abs() - 4).max(0),
                                        pos.abs(),
                                        *pos,
                                    )
                                });
                                let position = candidates.first().copied().ok_or_else(|| {
                                    lily_error(
                                        "cannot find safe rest position in experimental range",
                                    )
                                })?;
                                used.push((at, end, position, height));
                                positions[index].push((at, position));
                            }
                        }
                    }
                    // LilyPond's rest-only collision handler needs at least one
                    // rest in each direction, even for separately positioned rests.
                    let mut rest_changes: Vec<Vec<(FloatType, &'static str)>> =
                        vec![Vec::new(); voices.len()];
                    for (index, voice) in voices.iter().enumerate() {
                        for event in voice.events() {
                            if !matches!(event.element(), StreamElement::Rest(rest) if !rest.hidden())
                            {
                                continue;
                            }
                            let at = event.offset();
                            let mut rest_indices = Vec::new();
                            let mut has_other = false;
                            for (other_index, other) in voices.iter().enumerate() {
                                for candidate in other
                                    .events()
                                    .iter()
                                    .filter(|candidate| (candidate.offset() - at).abs() < 1e-9)
                                {
                                    match candidate.element() {
                                        StreamElement::Rest(rest) if !rest.hidden() => {
                                            rest_indices.push(other_index)
                                        }
                                        StreamElement::Rest(_) => {}
                                        other if other.duration().is_some() => has_other = true,
                                        _ => {}
                                    }
                                }
                            }
                            if !has_other
                                && rest_indices.len() > 1
                                && rest_indices.last() == Some(&index)
                                && rest_indices.iter().all(|other| other % 2 == index % 2)
                            {
                                rest_changes[index]
                                    .push((at, if index % 2 == 0 { "DOWN" } else { "UP" }));
                            }
                        }
                    }
                    for (index, voice) in voices.into_iter().enumerate() {
                        let style = if single {
                            "\\oneVoice \\revert Rest.staff-position \\revert NoteColumn.horizontal-shift".to_string()
                        } else if index < 4 {
                            format!(
                                "{} \\revert Rest.staff-position",
                                ["\\voiceOne", "\\voiceTwo", "\\voiceThree", "\\voiceFour"][index]
                            )
                        } else {
                            format!(
                                "{} \\revert Rest.staff-position \\override NoteColumn.horizontal-shift = #{}",
                                if index % 2 == 0 {
                                    "\\voiceOne"
                                } else {
                                    "\\voiceTwo"
                                },
                                index / 2
                            )
                        };
                        let saved = std::mem::replace(
                            &mut self.rest_direction_overrides,
                            std::mem::take(&mut rest_changes[index]),
                        );
                        let saved_pos = std::mem::replace(
                            &mut self.rest_position_overrides,
                            std::mem::take(&mut positions[index]),
                        );
                        let previous =
                            std::mem::replace(&mut self.automatic_staccato, automatic_staccato);
                        let composite =
                            self.prefix_from_stream(voice, None, None, false, Some(&style));
                        self.automatic_staccato = previous;
                        self.rest_direction_overrides = saved;
                        self.rest_position_overrides = saved_pos;
                        composites.push(composite?);
                    }
                    for composite in &composites {
                        self.tree.adopt(list, *composite);
                    }
                    if let Kind::MusicList { contents } = &mut self.tree.nodes[list].kind {
                        *contents = composites.into_iter().map(Item::Node).collect();
                    }
                    self.append_to_context(grouped)?;
                }
                for event in group {
                    if !(matches!(event.element(), StreamElement::Stream(inner) if inner.kind() == StreamKind::Voice)
                        || (stream.kind() == StreamKind::Measure
                            && matches!(
                                event.element(),
                                StreamElement::Dynamic(_)
                                    | StreamElement::PedalObject(_)
                                    | StreamElement::PedalBoundary(_)
                            )))
                    {
                        if dynamic_target.is_some_and(|target| std::ptr::eq(event, target)) {
                            self.playback_dynamics(offset, &mut dynamic_index)?;
                        }
                        self.change_staff(&mut display_staff, event.display_staff.as_deref())?;
                        self.append_with_graces(event.element(), &graces)?;
                    }
                }
            }
            start = end;
        }
        self.change_staff(&mut display_staff, None)
    }

    fn change_staff(
        &mut self,
        current: &mut Option<&'a str>,
        target: Option<&'a str>,
    ) -> Result<()> {
        if *current != target {
            let staff = target
                .map(letters_only)
                .unwrap_or_else(|| self.staff_id.clone());
            let command = self.embedded(format!("\\change Staff = {staff} "));
            self.append_to_context(command)?;
            *current = target;
        }
        Ok(())
    }

    /// `appendM21ObjectToContext`.
    fn append_element(&mut self, element: &'a StreamElement) -> Result<()> {
        if self.suppress_measure_metadata && measure_metadata(element) {
            return Ok(());
        }
        if element.duration().is_some_and(Duration::is_grace) {
            return self.append_before_grace(element, None);
        }
        let marks = self
            .marks
            .get(&(element as *const StreamElement as usize))
            .cloned()
            .unwrap_or_default();
        // MusicXML already encodes the pitch under the line. Only the
        // staff's printed position changes, independently of transposition.
        if let Some(shift) = marks.ottava_start {
            let mark = self.embedded(format!("\\ottava #{shift} "));
            self.append_to_context(mark)?;
        }
        self.tuplet_start(element.duration())?;
        marks.hairpin.open(self, element.duration())?;
        self.append_marked_element(element, &marks)?;
        marks.hairpin.close(self)?;
        self.tuplet_stop(element.duration());
        if marks.ottava_stop {
            let mark = self.embedded("\\ottava #0 ");
            self.append_to_context(mark)?;
        }
        Ok(())
    }

    fn append_marked_element(
        &mut self,
        element: &'a StreamElement,
        marks: &SpanMarks,
    ) -> Result<()> {
        if marks.pedal_bounce {
            let mark = self.embedded("<>\\sustainOff <>\\sustainOn ");
            self.append_to_context(mark)?;
        }
        if !matches!(element, StreamElement::Stream(_))
            && let Some(duration) = element.duration()
            && duration.is_complex()
        {
            for (index, (_, piece)) in crate::makenotation::element_at_durations(element, duration)?
                .into_iter()
                .enumerate()
            {
                if index > 0
                    && matches!(element, StreamElement::Rest(_))
                    && let Some(position) = self.split_rest_position
                {
                    let command = self.embedded(format!(
                        "\\once \\override Rest.staff-position = #{position}"
                    ));
                    self.append_to_context(command)?;
                }
                if index == 0 {
                    self.append_owned(piece, &marks.lines)?;
                } else {
                    self.append_owned(piece, &Default::default())?;
                }
                if index == 0 {
                    for id in &marks.slur_starts {
                        let mark = self.embedded(format!("\\={id}( "));
                        self.append_to_context(mark)?;
                    }
                }
            }
            for id in &marks.slur_stops {
                let mark = self.embedded(format!("\\={id}) "));
                self.append_to_context(mark)?;
            }
            return Ok(());
        }
        match element {
            StreamElement::Stream(measure) if measure.kind() == StreamKind::Measure => {
                if let Some(bar) = self.close_measure() {
                    self.append_to_context(bar)?;
                }
                if self
                    .open_repeat_barlines
                    .contains(&(measure.as_ref() as *const Stream as usize))
                {
                    let mark = self.embedded("\\bar \".|:\" ");
                    self.append_to_context(mark)?;
                }
                if let Some(times) = self
                    .repeat_starts
                    .get(&(measure.as_ref() as *const Stream as usize))
                {
                    let mark = self.embedded(format!("\\repeat volta {times} {{ "));
                    self.append_to_context(mark)?;
                }
                if let Some((first, numbers)) = self
                    .alternative_starts
                    .get(&(measure.as_ref() as *const Stream as usize))
                {
                    let numbers = numbers
                        .iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(" ");
                    let prefix = if *first { "} \\alternative { " } else { "" };
                    let number = if numbers.contains(' ') {
                        format!("#'({numbers})")
                    } else {
                        numbers
                    };
                    let mark = self.embedded(format!("{prefix}\\volta {number} {{ "));
                    self.append_to_context(mark)?;
                }
                if let Some(pad) = self.padding(measure)? {
                    self.append_to_context(pad)?;
                }
                self.measure_clefs = measure
                    .events()
                    .iter()
                    .filter_map(|event| match event.element() {
                        StreamElement::Clef(clef) => {
                            clef.lowest_line().map(|line| (event.offset(), line))
                        }
                        _ => None,
                    })
                    .collect();
                self.measure_dynamics = measure
                    .events()
                    .iter()
                    .filter_map(|event| match event.element() {
                        StreamElement::Dynamic(dynamic) => {
                            Some((event.offset(), dynamic.value().to_string()))
                        }
                        _ => None,
                    })
                    .collect();
                self.measure_dynamics.sort_by(|a, b| a.0.total_cmp(&b.0));
                let begin = self.embedded("<< { ");
                self.append_to_context(begin)?;
                self.suppress_measure_metadata = true;
                self.append_stream(measure)?;
                self.suppress_measure_metadata = false;
                // The MIDI pedal performer belongs to Voice. Keep that context
                // alive through barlines, including bars with no directions.
                let voice = if self.drum_kit { "DrumVoice" } else { "Voice" };
                let next = self.embedded(if self.staff_has_pedal {
                    format!(
                        "}} \\context {voice} = \"ossia-directions-{}\" {{ ",
                        self.staff_index.unwrap_or(0)
                    )
                } else {
                    format!("}} \\new {voice} {{ ")
                });
                self.append_to_context(next)?;
                let mut at = 0.0;
                let mut moved = self.append_grace_directions(measure, at)?;
                let mut rehearsal_at = None;
                let mut timing_change = self
                    .irregular_measures
                    .get(&(measure.as_ref() as *const Stream as usize))
                    .and_then(|(signature, _)| signature.clone());
                for event in measure.events() {
                    if !measure_metadata(event.element())
                        && !matches!(
                            event.element(),
                            StreamElement::Dynamic(_)
                                | StreamElement::PedalObject(_)
                                | StreamElement::PedalBoundary(_)
                        )
                    {
                        continue;
                    }
                    if event.offset() > 1e-9
                        && let Some(signature) = timing_change.take()
                    {
                        let command = self.embedded(format!(
                            "\\once \\omit Staff.TimeSignature \\time {signature} "
                        ));
                        self.append_to_context(command)?;
                    }
                    let gap = event.offset() - at;
                    if gap > 1e-9 {
                        let skip = self
                            .embedded(format!("s{} ", direction_gap(measure, at, event.offset())?));
                        self.append_to_context(skip)?;
                    }
                    if at != event.offset() {
                        at = event.offset();
                        moved = self.append_grace_directions(measure, at)?;
                    }
                    if moved && boundaries::before_grace(event.element()) {
                        if !matches!(event.element(), StreamElement::TimeSignature(_)) {
                            continue;
                        }
                        // Release the staff override only after the last grace note.
                        let omit = self.embedded(
                            "\\unset Staff.timeSignature \\once \\omit Staff.TimeSignature ",
                        );
                        self.append_to_context(omit)?;
                    }
                    // LilyPond accepts only one rehearsal mark at a time.
                    if let StreamElement::RehearsalMark(mark) = event.element()
                        && rehearsal_at.replace(at) == Some(at)
                    {
                        let label = self.embedded(format!("<>^\\markup {}", quote(mark.content())));
                        self.append_to_context(label)?;
                    } else {
                        self.append_element(event.element())?;
                    }
                }
                if let Some(signature) = timing_change {
                    let command = self.embedded(format!(
                        "\\once \\omit Staff.TimeSignature \\time {signature} "
                    ));
                    self.append_to_context(command)?;
                }
                // A staff can fall silent before the end of its part's bar.
                // Advance its parallel timing track to the common boundary.
                let padding = self
                    .irregular_measures
                    .get(&(measure.as_ref() as *const Stream as usize))
                    .map_or(0.0, |(_, padding)| *padding);
                let end = measure.end_offset();
                let target = measure.staff_duration.max(end + padding);
                if (self.staff_has_pedal || target > end + 1e-9) && target > at + 1e-9 {
                    let skip = self.embedded(format!("s{} ", direction_gap(measure, at, target)?));
                    self.append_to_context(skip)?;
                }
                let mut parallel = String::from("} ");
                if let Some(figures) = figures::track(measure)? {
                    parallel.push_str(&format!("\\new FiguredBass \\figuremode {{ {figures}}} "));
                }
                parallel.push_str(">> ");
                let end = self.embedded(parallel);
                self.append_to_context(end)?;
                if let Some((_, line)) = self.measure_clefs.last() {
                    self.staff_lowest_line = *line;
                }
                self.current_measure = Some(measure);
            }
            StreamElement::Stream(inner) => {
                let style = (inner.kind() == StreamKind::Voice)
                    .then_some("\\oneVoice \\revert Rest.staff-position");
                let prefix = self.prefix_from_stream(inner, None, None, false, style)?;
                self.append_to_context(prefix)?;
            }
            other => {
                let mut written = other.clone();
                if let Some(beams) = self
                    .beam_repairs
                    .get(&(element as *const StreamElement as usize))
                {
                    match &mut written {
                        StreamElement::Note(note) => note.set_beams(beams.clone()),
                        StreamElement::Chord(chord) => chord.set_beams(beams.clone()),
                        StreamElement::Unpitched(stroke) => {
                            stroke.written_mut().set_beams(beams.clone())
                        }
                        StreamElement::PercussionChord(chord) => {
                            chord.written_mut().set_beams(beams.clone())
                        }
                        _ => {}
                    }
                }
                self.append_owned(written, &marks.lines)?;
            }
        }
        for id in &marks.slur_stops {
            let mark = self.embedded(format!("\\={id}) "));
            self.append_to_context(mark)?;
        }
        for id in &marks.slur_starts {
            let mark = self.embedded(format!("\\={id}( "));
            self.append_to_context(mark)?;
        }
        Ok(())
    }

    /// `appendM21ObjectToContext` for what is not a stream.
    fn append_owned(
        &mut self,
        mut element: StreamElement,
        lines: &note_lines::Events,
    ) -> Result<()> {
        lines.prepare(&mut element);
        match &element {
            StreamElement::Note(note) => self.append_note(note)?,
            StreamElement::Unpitched(stroke) => self.append_note(stroke.written())?,
            StreamElement::PercussionChord(chord) => {
                self.append_chord(chord.written(), chord.duration())?
            }
            StreamElement::Instrument(_) if self.drum_kit => {}
            StreamElement::Instrument(instrument) => {
                if let Some(interval) = instrument.transposition() {
                    // LilyPond expects the sounding pitch of written middle C.
                    let pitch = interval.transpose_pitch(&Pitch::from_name("C4")?)?;
                    let command = self.embedded(format!(
                        "\\transposition {}{} ",
                        base_name(&pitch),
                        octave_marks(&pitch)?
                    ));
                    self.append_to_context(command)?;
                }
            }
            StreamElement::Rest(rest) => self.append_rest(rest)?,
            StreamElement::Chord(chord) => self.append_chord(chord, chord.duration())?,
            StreamElement::TextExpression(words) => {
                let side = if words.placement() == Some(crate::notation::Placement::Below) {
                    '_'
                } else {
                    '^'
                };
                let mark = self.embedded(format!("<>{side}\\markup {}", quote(words.content())));
                self.append_to_context(mark)?;
            }
            StreamElement::RehearsalMark(mark) => {
                let mark = self.embedded(format!("\\mark \\markup {}", quote(mark.content())));
                self.append_to_context(mark)?;
            }
            StreamElement::RepeatExpression(mark) => {
                use crate::repeat::RepeatExpressionKind;
                let label = match mark.kind() {
                    RepeatExpressionKind::Segno if mark.use_symbol() => {
                        r#"\musicglyph "scripts.segno""#.to_string()
                    }
                    RepeatExpressionKind::Coda if mark.use_symbol() => {
                        r#"\musicglyph "scripts.coda""#.to_string()
                    }
                    _ => string_literal(mark.text()),
                };
                let mark = self.embedded(format!("<>^\\markup {label} "));
                self.append_to_context(mark)?;
            }
            StreamElement::ChordSymbol(symbol) => {
                let mut figure = if symbol.is_no_chord() {
                    symbol.kind_text().unwrap_or("N.C.").to_string()
                } else if let Some(text) = symbol.kind_text() {
                    let mut name = format!("{}{text}", symbol.root().name().replace('-', "♭"));
                    if let Some(bass) = symbol.bass() {
                        name.push('/');
                        name.push_str(&bass.name().replace('-', "♭"));
                    }
                    name
                } else {
                    symbol.figure().replace('-', "♭")
                };
                for modification in symbol.chord_step_modifications() {
                    use crate::chordsymbol::ChordStepModificationType;
                    let alter = modification.interval().semitones() as i32;
                    let accidental = if alter < 0 {
                        "♭".repeat((-alter) as usize)
                    } else {
                        "♯".repeat(alter as usize)
                    };
                    let action = match modification.modification_type() {
                        ChordStepModificationType::Add => "add",
                        ChordStepModificationType::Subtract => "omit",
                        ChordStepModificationType::Alter => "",
                    };
                    figure.push_str(&format!("({action}{accidental}{})", modification.degree()));
                }
                let label = quote(&figure);
                let markup = if let Some(frame) = symbol.frame() {
                    format!(
                        "\\markup \\center-column {{ {label} \\fret-diagram-terse #{} }}",
                        quote(frame)
                    )
                } else {
                    format!("\\markup {label}")
                };
                let scheme = self.embedded(format!("<>^{markup} "));
                self.append_to_context(scheme)?;
            }
            StreamElement::Clef(clef) => {
                let scheme = self.embedded(clef_scheme(clef));
                self.append_to_context(scheme)?;
            }
            StreamElement::KeySignature(_) | StreamElement::Key(_) if self.drum_kit => {}
            StreamElement::KeySignature(signature) => {
                let scheme = self.embedded(key_scheme(&signature.major_key()));
                self.append_to_context(scheme)?;
            }
            StreamElement::Key(key) => {
                let scheme = self.embedded(key_scheme(key));
                self.append_to_context(scheme)?;
            }
            StreamElement::TimeSignature(meter) => {
                let was_senza = self
                    .meter
                    .as_ref()
                    .and_then(TimeSignature::symbol)
                    .is_some_and(|symbol| symbol.starts_with("senza:"));
                if was_senza
                    && !meter
                        .symbol()
                        .is_some_and(|symbol| symbol.starts_with("senza:"))
                {
                    let command = self.embedded("\\cadenzaOff \\undo \\omit Staff.TimeSignature ");
                    self.append_to_context(command)?;
                }
                self.meter = Some(meter.clone());
                let scheme = self.embedded(time_scheme(meter));
                self.append_to_context(scheme)?;
            }
            StreamElement::MetronomeMark(mark) => {
                if let Some(scheme) = tempo_scheme(mark)? {
                    let scheme = self.embedded(scheme);
                    self.append_to_context(scheme)?;
                }
            }
            StreamElement::Dynamic(mark) => {
                if let Some(value) = dynamic_command(mark.value()) {
                    let scheme = self.embedded(format!("<>{} ", dynamic_expression(value)));
                    self.append_to_context(scheme)?;
                }
            }
            StreamElement::PedalBoundary(mark) => {
                let value = match mark {
                    crate::stream::PedalBoundary::Start => "<>\\sustainOn ",
                    crate::stream::PedalBoundary::Stop => "<>\\sustainOff ",
                };
                let scheme = self.embedded(value);
                self.append_to_context(scheme)?;
            }
            StreamElement::Layout(_) if !self.ignore_page_layout => {
                if let Some(command) = boundaries::opening_break(&element) {
                    let scheme = self.embedded(command);
                    self.append_to_context(scheme)?;
                }
            }
            _ => {}
        }
        lines.append(self)?;
        Ok(())
    }

    /// Open each written bracket, outermost first. Continuations and
    /// residual timing factors have no bracket of their own.
    fn tuplet_start(&mut self, duration: Option<&Duration>) -> Result<()> {
        use crate::duration::TupletType::{Start, StartStop};
        for tuplet in duration.into_iter().flat_map(Duration::tuplets) {
            if !matches!(tuplet.tuplet_type(), Some(Start | StartStop)) {
                continue;
            }
            let fraction = format!("{}/{}", tuplet.tuplet_actual().0, tuplet.tuplet_normal().0);
            let list = self.tree.add(Kind::MusicList {
                contents: Vec::new(),
            });
            let sequential = self.tree.add(Kind::Sequential {
                list,
                start_staff: false,
            });
            let prefix = self.tree.add(Kind::Prefix {
                kind: "tuplet",
                context: String::new(),
                id: None,
                modification: None,
                music: sequential,
                fraction,
            });
            self.append_to_context(prefix)?;
            self.new_context(list);
            self.tuplet_depth += 1;
        }
        Ok(())
    }

    fn tuplet_stop(&mut self, duration: Option<&Duration>) {
        use crate::duration::TupletType::{StartStop, Stop};
        for tuplet in duration.into_iter().flat_map(Duration::tuplets).rev() {
            if matches!(tuplet.tuplet_type(), Some(Stop | StartStop)) && self.tuplet_depth > 0 {
                self.restore_context();
                self.tuplet_depth -= 1;
            }
        }
    }

    /// `appendBeamCode`: how many beams leave the stem on each side.
    fn beam_code(&mut self, beams: &Beams) -> Result<()> {
        let (mut left, mut right) = (0, 0);
        for beam in beams.beams() {
            match beam {
                Beam::Start | Beam::ForwardHook => right += 1,
                Beam::Continue => {
                    right += 1;
                    left += 1;
                }
                Beam::Stop | Beam::BackwardHook => left += 1,
            }
        }
        if left > 0 {
            let scheme = self.embedded(format!("\\set stemLeftBeamCount = #{left}"));
            self.append_to_context(scheme)?;
        }
        if right > 0 {
            let scheme = self.embedded(format!("\\set stemRightBeamCount = #{right}"));
            self.append_to_context(scheme)?;
        }
        Ok(())
    }

    /// `appendStemCode`: a stem said to go up or down.
    fn stem_code(&mut self, direction: StemDirection) -> Result<()> {
        let said = match direction {
            StemDirection::Up => "UP",
            StemDirection::Down => "DOWN",
            _ => return Ok(()),
        };
        let scheme = self.embedded(format!("\\once \\override Stem.direction = #{said} "));
        self.append_to_context(scheme)
    }

    /// `appendContextFromNoteOrRest` for a note.
    fn append_note(&mut self, note: &Note) -> Result<()> {
        let duration = note.duration();
        if duration.is_some_and(Duration::is_grace) {
            return Ok(());
        }
        self.beam_code(note.beams())?;
        self.stem_code(note.stem_direction())?;
        let mut parts = Vec::new();
        if let Some(color) = note.color().filter(|color| !color.is_empty())
            && !note.hidden()
        {
            let color = string_literal(color);
            parts.push(Item::Text(format!("\\override NoteHead.color = {color}\n")));
            parts.push(Item::Text(format!("\\override Stem.color = {color}\n")));
        }
        if note.hidden() {
            parts.push(Item::Text(hidden_note_prefix(note.no_spacing).into()));
        }
        parts.extend(self.note_token(note)?);
        let length = self.duration_node(&element_duration(duration))?;
        parts.push(Item::Node(length));
        if let Some(tremolo) = marks::tremolo(note.expressions(), duration) {
            parts.push(Item::Text(tremolo));
        }
        if let Some(first) = note.beams().beams().first() {
            match first {
                Beam::Start => parts.push(Item::Text("[ ".to_string())),
                Beam::Stop => parts.push(Item::Text("] ".to_string())),
                _ => {}
            }
        }
        let mut post = post_events(note.tie().map(|tie| tie.tie_type()), note.expressions());
        if note.written_ties.ring {
            post.push(written_ties::ring(note));
        }
        marks::articulations(
            &mut post,
            note.articulations(),
            true,
            self.automatic_staccato,
        );
        self.push_simple(parts, post)?;
        Ok(())
    }

    /// `appendContextFromNoteOrRest` for a rest.
    fn append_rest(&mut self, rest: &Rest) -> Result<()> {
        if rest.duration().is_grace() {
            return Ok(());
        }
        let mut parts = vec![Item::Text(
            if rest.hidden() { "s " } else { "r " }.to_string(),
        )];
        // MusicXML forwards are spacers. Their exact length need not have a
        // named note value, even when every visible note in the bar does.
        let length = if rest.hidden()
            && self.tuplet_depth == 0
            && matches!(
                duration_type(rest.duration()).as_str(),
                "inexpressible" | "complex"
            ) {
            self.tree.add(Kind::Duration {
                number: scaled_duration(rest.duration().quarter_length())?,
                dots: 0,
            })
        } else {
            self.duration_node(rest.duration())?
        };
        parts.push(Item::Node(length));
        let post = post_events(rest.tie().map(|tie| tie.tie_type()), rest.expressions());
        self.push_simple(parts, post)?;
        Ok(())
    }

    fn push_simple(&mut self, parts: Vec<Item>, post: Vec<String>) -> Result<()> {
        let simple = self.tree.add(Kind::SimpleElement { parts });
        let chord = self.tree.add(Kind::EventChord {
            simple: Some(simple),
            post,
            note_chord: None,
        });
        let music = self.tree.add(Kind::SimpleMusic { chord });
        self.append_to_context(music)
    }

    /// Writes beam and stem settings before and inside the chord.
    fn append_chord(&mut self, chord: &Chord, duration: Option<&Duration>) -> Result<()> {
        self.beam_code(chord.beams())?;
        self.stem_code(chord.stem_direction())?;
        let mut elements = Vec::new();
        let hidden = chord.notes().iter().all(Note::hidden);
        if hidden {
            let prefix = self.embedded(hidden_note_prefix(
                chord.notes().iter().all(|n| n.no_spacing),
            ));
            self.append_to_context(prefix)?;
        }
        for note in chord.notes() {
            let mut parts = self.note_token(note)?;
            if note.hidden() && !hidden {
                parts.insert(0, Item::Text(r"\tweak transparent ##t \tweak no-ledgers ##t \tweak Accidental.transparent ##t ".into()));
            }
            if note.written_ties.ring {
                parts.push(Item::Text(written_ties::ring(note)));
            }
            let mut techniques = Vec::new();
            marks::articulations(
                &mut techniques,
                note.articulations(),
                true,
                self.automatic_staccato,
            );
            parts.extend(techniques.into_iter().map(Item::Text));
            if note
                .tie()
                .is_some_and(|tie| tie.tie_type() != TieType::Stop)
            {
                parts.push(Item::Text("~".to_string()));
            }
            elements.push(self.tree.add(Kind::ChordBodyElement { parts }));
        }
        let body = self.tree.add(Kind::ChordBody { elements });
        let length = self.duration_node(&element_duration(duration))?;
        let mut post = Vec::new();
        if let Some(tremolo) = marks::tremolo(chord.expressions(), duration) {
            post.push(tremolo);
        }
        if let Some(first) = chord.beams().beams().first() {
            match first {
                Beam::Start => post.push("[".to_string()),
                Beam::Stop => post.push("]".to_string()),
                _ => {}
            }
        }
        post.extend(post_events(None, chord.expressions()));
        marks::articulations(
            &mut post,
            chord.articulations(),
            false,
            self.automatic_staccato,
        );
        let note_chord = self.tree.add(Kind::NoteChordElement {
            body,
            duration: length,
            post,
        });
        let event = self.tree.add(Kind::EventChord {
            simple: None,
            post: Vec::new(),
            note_chord: Some(note_chord),
        });
        let music = self.tree.add(Kind::SimpleMusic { chord: event });
        self.append_to_context(music)?;
        Ok(())
    }

    fn note_token(&mut self, note: &Note) -> Result<Vec<Item>> {
        let mut parts = Vec::new();
        if note.parenthesized() {
            parts.push(Item::Text(r"\parenthesize ".into()));
        }
        if self.drum_kit {
            let drum = note
                .drum
                .ok_or_else(|| lily_error("unresolved DrumStaff note"))?;
            parts.push(Item::Text(drum.lily().into()));
            return Ok(parts);
        }
        // Keep written shapes on ordinary staves, including percussion
        // without an exact playback mapping. Styles are fixed LilyPond names.
        let style = match note.notehead() {
            Notehead::X | Notehead::Cross => Some("cross"),
            Notehead::CircleX => Some("xcircle"),
            Notehead::Diamond => Some("harmonic-mixed"),
            Notehead::Triangle => Some("do"),
            Notehead::Slash => Some("slash"),
            _ => None,
        };
        if let Some(style) = style {
            parts.push(Item::Text(format!(r"\tweak style #(quote {style}) ")));
        }
        parts.push(Item::Node(self.pitch_node(note.pitch())?));
        if !note.hidden() {
            parts.extend(accidental_marks(note.pitch()));
        }
        Ok(parts)
    }

    /// `lyPitchFromPitch`.
    fn pitch_node(&mut self, pitch: &Pitch) -> Result<usize> {
        let quotes = octave_marks(pitch)?;
        Ok(self.tree.add(Kind::Pitch {
            name: base_name(pitch),
            quotes,
        }))
    }

    /// `lyMultipliedDurationFromDuration`.
    fn duration_node(&mut self, duration: &Duration) -> Result<usize> {
        let (mut number, dots) = duration_number(duration)?;
        if self.tuplet_depth == 0 && !duration.tuplets().is_empty() {
            let multiplier = duration.aggregate_tuplet_multiplier();
            if let (Some(n), Some(d)) = (multiplier.numer(), multiplier.denom())
                && n != d
            {
                number.push_str(&format!("*{n}/{d}"));
            }
        }
        Ok(self.tree.add(Kind::Duration { number, dots }))
    }

    /// `closeMeasure`: the barline closing the measure last written.
    fn close_measure(&mut self) -> Option<usize> {
        let measure = self.current_measure.take()?;
        let ending = self
            .alternative_ends
            .get(&(measure as *const Stream as usize));
        let mut bar = if let Some(last) = ending {
            if *last {
                "} } ".to_string()
            } else {
                "} ".to_string()
            }
        } else {
            match measure.right_barline() {
                Some(barline) if barline.repeat_direction() == Some(RepeatDirection::End) => {
                    "} ".to_string()
                }
                bar if bar.is_none_or(|b| b.bar_type() == BarlineType::Regular)
                    && self
                        .automatic_bars
                        .contains(&(measure as *const Stream as usize)) =>
                {
                    "| ".to_string()
                }
                None => format!("\\bar {}", quote("|")),
                Some(barline) => format!("\\bar {}", quote(barline_sign(barline.bar_type()))),
            }
        };
        bar += &format!(" %{{ end measure {} %}} ", measure.number());
        Some(self.embedded(bar))
    }

    /// Use the actual pickup length. A previous part's meter may differ,
    /// and a forward or a tuplet need not occupy a whole number of 32nds.
    fn padding(&mut self, measure: &Stream) -> Result<Option<usize>> {
        let length = measure.end_offset();
        if measure.padding_left() == 0.0 || length == 0.0 {
            return Ok(None);
        }
        let units = length * 8.0;
        let duration = if units.fract() == 0.0 {
            format!("32*{units}")
        } else {
            scaled_duration(length)?
        };
        Ok(Some(self.embedded(format!("\\partial {duration} "))))
    }
}

/// The time signature a measure says, or the one in force before it.
fn meter_of(measure: &Stream, fallback: Option<TimeSignature>) -> Option<TimeSignature> {
    measure
        .events()
        .iter()
        .find_map(|event| match event.element() {
            StreamElement::TimeSignature(meter) => Some(meter.clone()),
            _ => None,
        })
        .or(fallback)
}

/// A duration, or a quarter where there is none.
fn element_duration(duration: Option<&Duration>) -> Duration {
    duration.cloned().unwrap_or_else(Duration::quarter)
}

/// The note-value number LilyPond writes for a duration and its dots.
fn duration_number(duration: &Duration) -> Result<(String, u32)> {
    let name = duration_type(duration);
    let number: FloatType = match name.as_str() {
        "duplex-maxima" => 0.0625,
        "maxima" => 0.125,
        "longa" => 0.25,
        "breve" => 0.5,
        "zero" => 0.0,
        "inexpressible" | "complex" => {
            return Err(lily_error(format!(
                "DurationException: cannot write {name} duration ({} quarter notes) as one LilyPond value",
                quarter_length_repr(duration.quarter_length())
            )));
        }
        "whole" => 1.0,
        "half" => 2.0,
        "quarter" => 4.0,
        "eighth" => 8.0,
        other => other
            .trim_end_matches(|c: char| c.is_ascii_alphabetic())
            .parse()
            .unwrap_or(0.0),
    };
    if number == 0.0 {
        return Err(lily_error(format!(
            "Cannot write a duration of {} quarter notes",
            quarter_length_repr(duration.quarter_length())
        )));
    }
    let written = if number < 1.0 {
        if number == 0.5 {
            "\\breve".to_string()
        } else if number == 0.25 {
            "\\longa".to_string()
        } else if number == 0.125 {
            "\\maxima".to_string()
        } else if number == 0.0625 {
            "\\maxima*2".to_string()
        } else {
            return Err(lily_error("Cannot support this duration"));
        }
    } else {
        format!("{}", number as i64)
    };
    Ok((written, duration_dots(duration)))
}

/// `baseNameFromPitch`: the letter, with LilyPond's Dutch accidental.
fn base_name(pitch: &Pitch) -> String {
    let mut name = pitch.step().as_char().to_ascii_lowercase().to_string();
    if let Some(accidental) = pitch.written_accidental() {
        name += match accidental.name() {
            "double-sharp" => "isis",
            "double-flat" => "eses",
            "one-and-a-half-sharp" => "isih",
            "one-and-a-half-flat" => "eseh",
            "sharp" => "is",
            "flat" => "es",
            "half-sharp" => "ih",
            "half-flat" => "eh",
            _ => "",
        };
    }
    name
}

/// `octaveCharactersFromPitch`: commas below the third octave, quotes above.
fn octave_marks(pitch: &Pitch) -> Result<String> {
    let Some(octave) = pitch.octave() else {
        return Err(lily_error(
            "a pitch with no octave has no place on the staff",
        ));
    };
    if octave.unsigned_abs() > 128 {
        return Err(lily_error("pitch octave outside the supported range"));
    }
    Ok(if octave < 3 {
        ",".repeat((3 - octave) as usize)
    } else {
        "'".repeat((octave - 3) as usize)
    })
}

/// An accidental in parentheses is cautionary.
fn accidental_marks(pitch: &Pitch) -> Vec<Item> {
    let mut marks = Vec::new();
    if pitch
        .written_accidental()
        .is_some_and(|accidental| accidental.display_style() == "parentheses")
    {
        marks.push(Item::Text("? ".to_string()));
    }
    marks
}

/// `postEventsFromObject`: a tie going on, and fermatas.
fn post_events(tie: Option<TieType>, expressions: &[Expression]) -> Vec<String> {
    let mut post = Vec::new();
    if tie.is_some_and(|tie| tie != TieType::Stop) {
        post.push("~ ".to_string());
    }
    for expression in expressions {
        match expression {
            Expression::GraceDynamic(value) => {
                if let Some(command) = dynamic_command(value) {
                    post.push(dynamic_expression(command));
                }
            }
            Expression::Ornament(ornament) => {
                if let Some(mark) = marks::ornament(ornament.kind()) {
                    post.push(mark.to_string());
                }
            }
            Expression::Fermata(_) => post.push("\\fermata ".to_string()),
            Expression::Arpeggio(crate::expressions::ArpeggioType::Normal) => {
                post.push("\\arpeggio ".to_string());
            }
            _ => {}
        }
    }
    post
}

/// `lyEmbeddedScmFromClef`.
fn clef_scheme(clef: &Clef) -> String {
    let name = match clef.kind() {
        ClefKind::Treble8vbClef => "treble_8",
        ClefKind::Treble8vaClef => "treble^8",
        ClefKind::TrebleClef => "treble",
        ClefKind::Bass8vbClef => "bass_8",
        ClefKind::Bass8vaClef => "bass^8",
        ClefKind::BassClef => "bass",
        ClefKind::AltoClef => "alto",
        ClefKind::TenorClef => "tenor",
        ClefKind::SopranoClef => "soprano",
        ClefKind::PercussionClef => "percussion",
        _ => "",
    };
    format!("\\clef {}\n", quote(name))
}

fn key_scheme(key: &Key) -> String {
    format!("\\key {} \\{} \n", base_name(key.tonic()), key.mode())
}

// Invisible notes still carry pitch, duration, ties and MIDI attacks.
fn hidden_note_prefix(no_spacing: bool) -> &'static str {
    if no_spacing {
        r"\once \omit NoteHead \once \omit Stem \once \omit Flag \once \omit Dots \once \omit Accidental \once \override NoteColumn.ignore-collision = ##t "
    } else {
        r"\once \hideNotes "
    }
}

/// `lyEmbeddedScmFromTimeSignature`.
fn time_scheme(meter: &TimeSignature) -> String {
    if let Some(text) = meter
        .symbol()
        .and_then(|symbol| symbol.strip_prefix("senza:"))
    {
        let mark = if text.is_empty() {
            String::new()
        } else {
            format!("\\mark \\markup {} ", quote(text))
        };
        return format!("\\cadenzaOn \\omit Staff.TimeSignature {mark}");
    }
    let prefix = if meter.hidden() {
        "\\once \\omit Staff.TimeSignature "
    } else {
        ""
    };
    let display = alternate_meter::override_text(meter);
    format!("{prefix}{display}\\time {}\n", meter_value(meter))
}

fn meter_value(meter: &TimeSignature) -> String {
    let ratio = meter.ratio_string();
    if ratio.contains('+') {
        let parts = ratio
            .split('+')
            .map(|part| {
                let (n, d) = part
                    .split_once('/')
                    .expect("meter ratio contains a denominator");
                format!("({n} . {d})")
            })
            .collect::<Vec<_>>()
            .join(" ");
        format!("#'({parts})")
    } else {
        ratio.to_string()
    }
}

/// `lyEmbeddedScmFromMetronomeMark`: nothing for a mark with no number.
fn tempo_scheme(mark: &MetronomeMark) -> Result<Option<String>> {
    let Some(number) = mark.number() else {
        return Ok(None);
    };
    let (steno, dots) = duration_number(mark.referent())?;
    let steno = format!("{steno}{} ", ".".repeat(dots as usize));
    Ok(Some(format!(
        "\\tempo {steno} = {}\n",
        if number.fract() == 0.0 {
            format!("{}", number as i64)
        } else {
            python_repr(number)
        }
    )))
}

/// `barlineDict`: LilyPond's sign for a barline.
fn barline_sign(bar: BarlineType) -> &'static str {
    match bar {
        BarlineType::Regular => "|",
        BarlineType::Dotted => ";",
        BarlineType::Dashed => "!",
        BarlineType::Heavy => ".",
        BarlineType::Double => "||",
        BarlineType::Final => "|.",
        BarlineType::HeavyLight => ".|",
        BarlineType::HeavyHeavy => "..",
        BarlineType::Tick => "'",
        BarlineType::Short => ",",
        BarlineType::None => "",
    }
}

/// `staffLines`: the first staff layout at the start that says, else five.
fn staff_lines(stream: &Stream) -> i64 {
    for (offset, element) in stream.recurse() {
        if offset > 0.0 {
            break;
        }
        if let StreamElement::Layout(crate::layout::Layout::Staff(staff)) = element
            && let Some(lines) = staff.staff_lines
        {
            return lines;
        }
    }
    5
}

/// `Stream.lyrics(skipTies=True)`: for each verse, the lyric of every note
/// the stream holds, or of its measures, a note tied over skipped.
fn stream_lyrics(stream: &Stream) -> Vec<(i64, Vec<Option<&crate::notation::Lyric>>)> {
    let mut verses: Vec<(i64, Vec<Option<&crate::notation::Lyric>>)> = Vec::new();
    let mut count = 0usize;
    // A harmony label takes no lyric slot. Only attacks in this voice
    // (or directly in its measures) consume syllables.
    let events = stream
        .events()
        .iter()
        .flat_map(|event| match event.element() {
            StreamElement::Stream(measure) if measure.kind() == StreamKind::Measure => {
                measure.events()
            }
            _ => std::slice::from_ref(event),
        });
    for event in events {
        let Some((None | Some(TieType::Start), lyrics)) = lyrics::attached(event.element()) else {
            continue;
        };
        let mut said: Vec<i64> = Vec::new();
        for lyric in lyrics {
            let number = lyric.number() as i64;
            match verses.iter_mut().find(|(known, _)| *known == number) {
                Some((_, list)) => list.push(Some(lyric)),
                None => {
                    let mut list = vec![None; count];
                    list.push(Some(lyric));
                    verses.push((number, list));
                }
            }
            said.push(number);
        }
        for (number, list) in &mut verses {
            if !said.contains(number) {
                list.push(None);
            }
        }
        count += 1;
    }
    verses.sort_by_key(|(number, _)| *number);
    verses
}

/// Write LilyPond while optionally discarding imported page and system breaks.
///
/// # Errors
///
/// Returns an error when a duration or musical structure cannot be written.
pub fn to_lilypond_with_layout(
    mut score: Stream,
    options: &LilyOptions,
    ignore_page_layout: bool,
) -> Result<String> {
    let mut converter = Converter::new();
    converter.ignore_page_layout = ignore_page_layout;
    let aligned = converter.prepare_irregular_measures(&score.parts())?;
    if aligned && !converter.irregular_measures.is_empty() {
        score.advance_measures(|bar| {
            converter
                .irregular_measures
                .get(&(bar as *const Stream as usize))
                .map_or(0.0, |(_, gap)| *gap)
        });
    }
    converter.load_score(&score, options)?;
    let written = converter.tree.str_of(converter.top);
    Ok(collapse_blank_lines(&written).trim().to_string())
}

/// `re.sub(r'\s*\n\s*\n', '\n', text)`: a run of whitespace holding two
/// newlines or more, up to its last newline, is one newline.
fn collapse_blank_lines(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < chars.len() {
        if !chars[index].is_whitespace() {
            out.push(chars[index]);
            index += 1;
            continue;
        }
        let mut end = index;
        while end < chars.len() && chars[end].is_whitespace() {
            end += 1;
        }
        let newlines: Vec<usize> = (index..end).filter(|&at| chars[at] == '\n').collect();
        if let [_, .., last] = newlines[..] {
            out.push('\n');
            out.extend(&chars[last + 1..end]);
        } else {
            out.extend(&chars[index..end]);
        }
        index = end;
    }
    out
}

#[cfg(test)]
#[path = "../tests/lily.rs"]
mod tests;
