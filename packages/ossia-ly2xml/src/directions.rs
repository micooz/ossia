use crate::events::{Event, Id, Tick};
use crate::measures::Measure;
use crate::note_xml::duration_type;
use crate::score::{Metronome, Tempo};
use crate::write::{emit_offset, seek, Xml};
use crate::{invalid_events, Result, Warnings};
use ossia_types::AppError;
use std::collections::BTreeMap;
use std::ops::Bound::{Excluded, Included};

#[derive(Clone, Copy)]
pub(super) enum Pedal {
    Damper,
    Sostenuto,
    Soft,
}

pub(super) enum Direction {
    Pedal(Pedal, bool),
    Words(String, i8),
    Dynamic(String),
    Wedge(&'static str),
}

fn default_true() -> bool {
    true
}

#[derive(serde::Deserialize)]
struct RawDynamic(String, #[serde(default = "default_true")] bool);

// A detached Lyrics line with explicit dynamic markup can also carry
// literal symbols. Keep them as text without inventing a hairpin span.
pub(super) fn timed_lyrics(events: &[&Event], source: &str) -> Result<Vec<(Tick, Direction)>> {
    let mut marks = Vec::new();
    for event in events {
        let mark = match event.kind.as_str() {
            "dynamic" => {
                let RawDynamic(text, visible) = event.fields()?;
                if !visible {
                    continue;
                }
                Direction::Dynamic(text)
            }
            "lyric-event" => {
                let (voice, text): (Id, String) = event.fields()?;
                if voice != 0 {
                    return Err(event.fail(source, "mixed lyrics and detached dynamics"));
                }
                Direction::Words(text, -1)
            }
            _ => return Err(event.fail(source, "mixed lyrics and detached dynamics")),
        };
        marks.push((event.time, mark));
    }
    Ok(marks)
}

pub(super) fn directions(
    events: &[&Event],
    end: Tick,
    warnings: &mut Warnings<'_>,
) -> Result<Vec<(Tick, Direction)>> {
    let mut result = Vec::new();
    let mut active = false;
    let mut last_dynamic = None;
    for event in events {
        match event.kind.as_str() {
            "words" => {
                let (text, placement): (String, i8) = event.fields()?;
                if text.trim().is_empty() {
                    warnings.omit(event, "text without a plain-text representation");
                } else {
                    result.push((event.time, Direction::Words(text, placement)));
                }
            }
            "sustain-event" | "sostenuto-event" | "una-corda-event" => {
                let (side,): (i8,) = event.fields()?;
                if !matches!(side, -1 | 1) {
                    return Err(invalid_events());
                }
                let down = side == -1;
                result.push((
                    event.time,
                    match event.kind.as_str() {
                        "sostenuto-event" => Direction::Pedal(Pedal::Sostenuto, down),
                        "una-corda-event" => Direction::Pedal(Pedal::Soft, down),
                        _ => Direction::Pedal(Pedal::Damper, down),
                    },
                ));
            }
            "dynamic" => {
                let RawDynamic(value, visible) = event.fields()?;
                if active {
                    result.push((event.time, Direction::Wedge("stop")));
                    active = false;
                }
                if visible && last_dynamic != Some(event.time) {
                    last_dynamic = Some(event.time);
                    result.push((event.time, Direction::Dynamic(value)));
                }
            }
            "crescendo-event" | "decrescendo-event" => {
                let (side,): (i8,) = event.fields()?;
                if side == -1 {
                    if active {
                        result.push((event.time, Direction::Wedge("stop")));
                    }
                    let kind = if event.kind == "crescendo-event" {
                        "crescendo"
                    } else {
                        "diminuendo"
                    };
                    result.push((event.time, Direction::Wedge(kind)));
                    active = true;
                } else if active {
                    result.push((event.time, Direction::Wedge("stop")));
                    active = false;
                }
            }
            _ => {}
        }
    }
    if active {
        result.push((end, Direction::Wedge("stop")));
    }
    Ok(result)
}

pub(super) enum ScoreMark {
    Rehearsal(String),
    Coda,
    Segno,
}

#[derive(Default)]
pub(super) struct Layout {
    pub breaks: BTreeMap<Tick, &'static str>,
    pub marks: BTreeMap<Tick, Vec<ScoreMark>>,
}

impl Layout {
    pub fn read(
        events: &[Event],
        measures: &[Measure],
        warnings: &mut Warnings<'_>,
    ) -> Result<Self> {
        let mut result = Self::default();
        let end = measures.last().ok_or_else(invalid_events)?.to;
        for e in events {
            let mark = match e.kind.as_str() {
                "system-break" | "page-break" if e.time > 0 && e.time < end => {
                    if measures.binary_search_by_key(&e.time, |m| m.from).is_err() {
                        warnings.omit(e, "a layout break inside a measure");
                    } else if e.kind == "page-break" {
                        result.breaks.insert(e.time, "new-page");
                    } else {
                        result.breaks.entry(e.time).or_insert("new-system");
                    }
                    continue;
                }
                "coda-symbol" => ScoreMark::Coda,
                "segno-symbol" => ScoreMark::Segno,
                "rehearsal" => {
                    let (text,): (String,) = e.fields()?;
                    if text.trim().is_empty() {
                        warnings.omit(e, "a rehearsal mark without text");
                        continue;
                    }
                    ScoreMark::Rehearsal(text)
                }
                _ => continue,
            };
            if e.time > end {
                warnings.omit(e, "a mark outside the score");
            } else {
                result.marks.entry(e.time).or_default().push(mark);
            }
        }
        Ok(result)
    }
}

#[derive(Default)]
pub(super) struct Octaves {
    starts: BTreeMap<Tick, i8>,
    stops: BTreeMap<Tick, i8>,
}

impl Octaves {
    pub fn read(events: &[&Event], end: Tick, source: &str) -> Result<Self> {
        let mut changes = BTreeMap::new();
        for e in events.iter().filter(|e| e.kind == "ottava") {
            let (shift,): (i8,) = e.fields()?;
            if !(-3..=3).contains(&shift) {
                return Err(e.fail(source, "this octave shift"));
            }
            if e.time < end {
                changes.insert(e.time, shift);
            }
        }
        let mut result = Self::default();
        let mut active = 0;
        for (time, shift) in changes.into_iter().chain([(end, 0)]) {
            if active == shift {
                continue;
            }
            if active != 0 {
                result.stops.insert(time, active);
            }
            if shift != 0 {
                result.starts.insert(time, shift);
            }
            active = shift;
        }
        Ok(result)
    }

    // Releases belong to the preceding bar, attacks to the next one.
    pub fn changes(&self, bar: &Measure) -> Vec<(Tick, bool, i8)> {
        let mut changes: Vec<_> = self
            .stops
            .range((Excluded(bar.from), Included(bar.to)))
            .map(|(&t, &shift)| (t, false, shift))
            .chain(
                self.starts
                    .range(bar.from..bar.to)
                    .map(|(&t, &shift)| (t, true, shift)),
            )
            .collect();
        changes.sort_unstable();
        changes
    }

    pub fn write_change(xml: &mut Xml, start: bool, shift: i8, staff: usize) -> Result<()> {
        let kind = if !start {
            "stop"
        } else if shift > 0 {
            "down"
        } else {
            "up"
        };
        xml.start(
            "direction",
            &[("placement", if shift > 0 { "above" } else { "below" })],
        )?;
        xml.start("direction-type", &[])?;
        xml.empty(
            "octave-shift",
            &[
                ("type", kind),
                ("number", &staff.to_string()),
                ("size", &(1 + 7 * shift.abs()).to_string()),
            ],
        )?;
        xml.end("direction-type")?;
        xml.value("staff", staff)?;
        xml.end("direction")
    }

    // Use actual cursor positions for readers that ignore direction offsets
    // when an octave boundary does not align with a voice's note cursor.
    pub fn write_fallback(
        xml: &mut Xml,
        bar: &Measure,
        staff: usize,
        changes: &[(Tick, bool, i8)],
    ) -> Result<()> {
        let mut cursor = bar.from;
        for &(time, start, shift) in changes {
            seek(xml, "forward", time - cursor, None)?;
            cursor = time;
            Self::write_change(xml, start, shift, staff)?;
        }
        seek(xml, "backup", cursor - bar.from, None)
    }
}

pub(super) fn write_tempo(xml: &mut Xml, tempo: &Tempo, offset: Tick) -> Result<()> {
    xml.start("direction", &[("placement", "above")])?;
    if !tempo.text.is_empty() {
        xml.start("direction-type", &[])?;
        xml.value("words", &tempo.text)?;
        xml.end("direction-type")?;
    }
    if let Some(Metronome(log, dots, count, _)) = &tempo.metronome {
        xml.start("direction-type", &[])?;
        xml.start("metronome", &[])?;
        let kind = duration_type(*log).ok_or_else(|| {
            AppError::unsupported("MusicXML export does not support this metronome beat unit")
        })?;
        xml.value("beat-unit", kind)?;
        for _ in 0..*dots {
            xml.empty("beat-unit-dot", &[])?;
        }
        xml.value("per-minute", count)?;
        xml.end("metronome")?;
        xml.end("direction-type")?;
    }
    playback_offset(xml, offset)?;
    if let Some(Metronome(_, _, _, Some(tempo))) = &tempo.metronome {
        xml.empty(
            "sound",
            &[("tempo", &(tempo.0 as f64 / tempo.1 as f64).to_string())],
        )?;
    }
    xml.end("direction")
}

pub(super) fn write_direction(
    xml: &mut Xml,
    direction: &Direction,
    offset: Tick,
    staff: usize,
    voice: Option<usize>,
) -> Result<()> {
    let placement = match direction {
        Direction::Words(_, v) if *v >= 0 => "above",
        _ => "below",
    };
    xml.start("direction", &[("placement", placement)])?;
    xml.start("direction-type", &[])?;
    match direction {
        Direction::Words(text, _) => xml.value("words", text)?,
        Direction::Pedal(Pedal::Soft, down) => {
            xml.value("words", if *down { "una corda" } else { "tre corde" })?
        }
        Direction::Pedal(pedal, down) => {
            let kind = match (pedal, down) {
                (_, false) => "stop",
                (Pedal::Sostenuto, true) => "sostenuto",
                _ => "start",
            };
            if staff > 16 {
                return Err(AppError::unsupported(
                    "MusicXML supports at most 16 numbered pedal lines",
                ));
            }
            xml.empty(
                "pedal",
                &[
                    ("type", kind),
                    ("number", &staff.to_string()),
                    ("line", "yes"),
                ],
            )?;
        }
        Direction::Dynamic(value) => {
            xml.start("dynamics", &[])?;
            match value.as_str() {
                "p" | "pp" | "ppp" | "pppp" | "ppppp" | "pppppp" | "f" | "ff" | "fff" | "ffff"
                | "fffff" | "ffffff" | "mp" | "mf" | "sf" | "sfp" | "sfpp" | "fp" | "rf"
                | "rfz" | "sfz" | "sffz" | "fz" | "n" | "pf" | "sfzp" => xml.empty(value, &[])?,
                _ => xml.value("other-dynamics", value)?,
            }
            xml.end("dynamics")?;
        }
        Direction::Wedge(kind) => {
            let number = voice.unwrap_or(1);
            if number > 16 {
                return Err(AppError::unsupported(
                    "MusicXML export does not support this many hairpin voices",
                ));
            }
            xml.empty("wedge", &[("type", kind), ("number", &number.to_string())])?;
        }
    }
    xml.end("direction-type")?;
    if matches!(direction, Direction::Pedal(..)) {
        playback_offset(xml, offset)?;
    } else {
        emit_offset(xml, offset)?;
        if let Some(voice) = voice {
            xml.value("voice", voice)?;
        }
    }
    xml.value("staff", staff)?;
    if let Direction::Pedal(pedal, down) = direction {
        let key = match pedal {
            Pedal::Soft => "soft-pedal",
            Pedal::Sostenuto => "sostenuto-pedal",
            Pedal::Damper => "damper-pedal",
        };
        xml.empty("sound", &[(key, if *down { "yes" } else { "no" })])?;
    }
    xml.end("direction")
}

// A direction offset is visual only unless playback is explicitly enabled.
fn playback_offset(xml: &mut Xml, offset: Tick) -> Result<()> {
    if offset != 0 {
        xml.text("offset", &[("sound", "yes")], &offset.to_string())?;
    }
    Ok(())
}
