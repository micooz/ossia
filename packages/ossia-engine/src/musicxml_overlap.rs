use crate::{AppError, RunContext};
use quick_xml::{events::Event, Reader};
use std::collections::{BTreeSet, HashMap};

#[derive(Default)]
struct Note {
    duration: i64,
    chord: bool,
    rest: bool,
    step: Option<i64>,
    alter: i64,
    unknown_alter: bool,
    octave: Option<i64>,
    staff: String,
    voice: String,
    grace: bool,
}

#[derive(Hash, PartialEq, Eq)]
enum Timeline {
    StaffPitch(String, i64),
    Voice(String),
}

impl Note {
    fn timeline(&self, converter: ossia_types::MusicXmlConverter) -> Option<Timeline> {
        if self.rest || self.grace || self.duration == 0 {
            return None;
        }
        let id = |value: &str| {
            if value.is_empty() {
                "1".to_owned()
            } else {
                value.to_owned()
            }
        };
        match converter {
            // musicxml2ly serializes each voice across staves. A chord's
            // additional pitches belong to the same event as its first note.
            ossia_types::MusicXmlConverter::LilyPond if !self.chord => {
                Some(Timeline::Voice(id(&self.voice)))
            }
            ossia_types::MusicXmlConverter::Ossia if !self.unknown_alter => {
                let pitch = self
                    .octave?
                    .saturating_mul(12)
                    .saturating_add(self.step?)
                    .saturating_add(self.alter);
                Some(Timeline::StaffPitch(id(&self.staff), pitch))
            }
            _ => None,
        }
    }
}

/// Detect overlaps that affect the selected converter within a measure.
/// Timelines containing a mid-measure divisions change are not comparable.
pub(crate) fn overlapping_notes(
    xml: &[u8],
    converter: ossia_types::MusicXmlConverter,
    context: &RunContext,
) -> Result<Vec<String>, AppError> {
    let mut reader = Reader::from_reader(xml);
    let mut stack = Vec::<String>::new();
    let mut note = Note::default();
    let (mut cursor, mut previous, mut duration) = (0_i64, 0_i64, 0_i64);
    let mut divisions = None;
    let mut comparable = true;
    let mut timeline_seen = false;
    let mut measure = String::new();
    let mut intervals: HashMap<Timeline, Vec<(i64, i64)>> = HashMap::new();
    let mut found = BTreeSet::new();
    loop {
        context.check()?;
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let tag = e.local_name().as_ref().to_owned();
                match tag.as_str() {
                    "part" => divisions = None,
                    "measure" => {
                        cursor = 0;
                        previous = 0;
                        comparable = true;
                        timeline_seen = false;
                        intervals.clear();
                        measure = e
                            .attributes()
                            .flatten()
                            .find(|a| a.key.local_name().as_ref() == "number")
                            .map(|a| a.value.to_string())
                            .unwrap_or_else(|| "?".into());
                    }
                    "note" => note = Note::default(),
                    "backup" | "forward" => duration = 0,
                    "chord" => note.chord = true,
                    "rest" => note.rest = true,
                    "grace" => note.grace = true,
                    _ => {}
                }
                stack.push(tag);
            }
            Ok(Event::Empty(e)) => match e.local_name().as_ref() {
                "chord" => note.chord = true,
                "rest" => note.rest = true,
                "grace" => note.grace = true,
                _ => {}
            },
            Ok(Event::Text(value)) => {
                let text = value.as_ref().trim();
                match stack.last().map(String::as_str) {
                    Some("divisions") => {
                        if let Ok(next) = text.parse::<i64>() {
                            if timeline_seen && divisions != Some(next) {
                                comparable = false;
                            }
                            divisions = Some(next);
                        }
                    }
                    Some("duration") if stack.iter().any(|s| s == "note") => {
                        note.duration = text.parse::<i64>().unwrap_or(0).max(0)
                    }
                    Some("duration") => duration = text.parse::<i64>().unwrap_or(0).max(0),
                    Some("voice") if stack.iter().any(|s| s == "note") => {
                        note.voice = text.to_owned()
                    }
                    Some("staff") if stack.iter().any(|s| s == "note") => {
                        note.staff = text.to_owned()
                    }
                    Some("step") if stack.iter().any(|s| s == "pitch") => {
                        note.step = match text {
                            "C" => Some(0),
                            "D" => Some(2),
                            "E" => Some(4),
                            "F" => Some(5),
                            "G" => Some(7),
                            "A" => Some(9),
                            "B" => Some(11),
                            _ => None,
                        }
                    }
                    Some("alter") if stack.iter().any(|s| s == "pitch") => {
                        match text.parse::<f64>() {
                            Ok(v)
                                if v.is_finite()
                                    && v.fract() == 0.0
                                    && (-128.0..=128.0).contains(&v) =>
                            {
                                note.alter = v as i64
                            }
                            _ => note.unknown_alter = true,
                        }
                    }
                    Some("octave") if stack.iter().any(|s| s == "pitch") => {
                        note.octave = text.parse().ok()
                    }
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                match e.local_name().as_ref() {
                    "note" => {
                        timeline_seen |= note.duration > 0;
                        let start = if note.chord {
                            previous
                        } else {
                            let start = cursor;
                            previous = start;
                            cursor = cursor.saturating_add(note.duration);
                            start
                        };
                        if let Some(key) = note.timeline(converter) {
                            intervals
                                .entry(key)
                                .or_default()
                                .push((start, start.saturating_add(note.duration)));
                        }
                    }
                    "backup" => {
                        timeline_seen |= duration > 0;
                        cursor = cursor.saturating_sub(duration);
                    }
                    "forward" => {
                        timeline_seen |= duration > 0;
                        cursor = cursor.saturating_add(duration);
                    }
                    "measure"
                        if comparable && divisions.is_some_and(|d| d > 0) && found.len() < 8 =>
                    {
                        let overlaps = intervals.values_mut().any(|events| {
                            events.sort_unstable();
                            let mut end = i64::MIN;
                            for &(start, stop) in events.iter() {
                                if start < end {
                                    return true;
                                }
                                end = end.max(stop);
                            }
                            false
                        });
                        if overlaps {
                            found.insert(measure.clone());
                        }
                    }
                    _ => {}
                }
                stack.pop();
            }
            Ok(Event::Eof) => return Ok(found.into_iter().collect()),
            Ok(_) => {}
            Err(error) => return Err(AppError::invalid(format!("invalid MusicXML: {error}"))),
        }
    }
}

#[cfg(test)]
#[path = "../tests/musicxml_overlap.rs"]
mod tests;
