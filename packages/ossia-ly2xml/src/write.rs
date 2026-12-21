use super::events::Tick;
use super::harmony::write_harmony;
use super::measures::Barline;
use super::note_xml::{write_note_group, NoteTrack};
use super::score::{Part, Score};
use super::{invalid_events, Result};
use crate::attributes::write_attributes;
use crate::directions::{write_direction, write_tempo, Octaves, ScoreMark};
use crate::{failure, io_error, Check};
use ossia_types::AppError;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use quick_xml::Writer;
use std::collections::BTreeSet;
use std::ops::Bound::{Excluded, Included};

pub(super) fn encode(score: &Score, check: &Check<'_>) -> Result<Vec<u8>> {
    let mut xml = Xml(Writer::new(Vec::new()));
    xml.0
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))
        .map_err(io_error)?;
    xml.start("score-partwise", &[("version", "4.0")])?;
    if !score.metadata.title.is_empty() {
        xml.start("work", &[])?;
        xml.value("work-title", &score.metadata.title)?;
        xml.end("work")?;
    }
    xml.start("identification", &[])?;
    for (role, name) in [
        ("composer", &score.metadata.composer),
        ("lyricist", &score.metadata.poet),
    ] {
        if !name.is_empty() {
            xml.text("creator", &[("type", role)], name)?;
        }
    }
    xml.start("encoding", &[])?;
    xml.value("software", "Ossia")?;
    xml.end("encoding")?;
    if score.lead_in_ms > 0 || !score.warnings.is_empty() {
        // Recording silence has no written duration or staff assignment.
        xml.start("miscellaneous", &[])?;
        for warning in &score.warnings {
            xml.text(
                "miscellaneous-field",
                &[("name", "ossia:export-warning")],
                &warning.diagnostic.message,
            )?;
        }
        if score.lead_in_ms > 0 {
            xml.text(
                "miscellaneous-field",
                &[("name", "ossia:playback-lead-in-ms")],
                &score.lead_in_ms.to_string(),
            )?;
        }
        xml.end("miscellaneous")?;
    }
    xml.end("identification")?;

    xml.start("part-list", &[])?;
    for (i, part) in score.parts.iter().enumerate() {
        xml.start("score-part", &[("id", &format!("P{}", i + 1))])?;
        xml.value("part-name", &part.name)?;
        if let Some(program) = part.midi_program {
            let id = format!("P{}-I1", i + 1);
            let name = ossia_types::gm_program_name(program).ok_or_else(invalid_events)?;
            xml.score_instrument(&id, name)?;
            xml.start("midi-instrument", &[("id", &id)])?;
            xml.value("midi-program", program + 1)?;
            xml.end("midi-instrument")?;
        } else {
            super::unpitched::write_instruments(&mut xml, i + 1, part)?;
        }
        xml.end("score-part")?;
    }
    xml.end("part-list")?;

    for (i, part) in score.parts.iter().enumerate() {
        xml.start("part", &[("id", &format!("P{}", i + 1))])?;
        let mut voice_number = 0;
        let mut slur_base = 0;
        let mut tracks = Vec::new();
        let mut voice_bases = Vec::new();
        for (staff_index, staff) in part.staves.iter().enumerate() {
            voice_bases.push(voice_number);
            for voice in &staff.voices {
                voice_number += 1;
                tracks.push((staff_index + 1, voice_number, slur_base, voice));
                slur_base += usize::from(
                    voice
                        .notes
                        .values()
                        .chain(voice.graces.values().flatten().map(|(_, note)| note))
                        .chain(
                            voice
                                .after_graces
                                .values()
                                .flatten()
                                .map(|(_, _, note)| note),
                        )
                        .flat_map(|note| &note.slurs)
                        .map(|(number, _, _)| *number)
                        .max()
                        .unwrap_or(0),
                );
            }
        }
        if slur_base > 16 {
            return Err(AppError::unsupported(
                "MusicXML export does not support this many distinct slurs in one part",
            ));
        }
        let grouped_rests = multi_measure_rests(part, score);
        for (index, measure) in score.measures.iter().enumerate() {
            check()?;
            if xml.0.get_ref().len() as u64 > super::MAX_NOTATION_BYTES {
                return Err(failure("output-limit", "MusicXML output exceeds 32 MiB"));
            }
            let number = if measure.fragment == 0 {
                measure.number.to_string()
            } else {
                format!("{}.{}", measure.number, measure.fragment)
            };
            if measure.implicit {
                xml.start("measure", &[("number", &number), ("implicit", "yes")])?;
            } else {
                xml.start("measure", &[("number", &number)])?;
            }
            if let Some(attribute) = score.layout.breaks.get(&measure.from) {
                xml.empty("print", &[(attribute, "yes")])?;
            }
            write_barline(&mut xml, &measure.left, true)?;
            write_attributes(
                &mut xml,
                part,
                measure.from,
                (index == 0).then_some(score.divisions),
                score.meters.get(&measure.from),
                grouped_rests[index],
            )?;

            let offsets: BTreeSet<_> = part
                .staves
                .iter()
                .flat_map(|staff| {
                    let range = (measure.from + 1)..measure.to;
                    staff
                        .clefs
                        .range(range.clone())
                        .map(|(&time, _)| time)
                        .chain(staff.keys.range(range.clone()).map(|(&time, _)| time))
                        .chain(staff.transpositions.range(range).map(|(&time, _)| time))
                        .chain(
                            staff
                                .tablature
                                .range((measure.from + 1)..measure.to)
                                .map(|(&time, _)| time),
                        )
                })
                .chain(
                    score
                        .meters
                        .range((measure.from + 1)..measure.to)
                        .map(|(&time, _)| time),
                )
                .collect();
            let mut cursor = measure.from;
            for time in offsets {
                seek(&mut xml, "forward", time - cursor, None)?;
                write_attributes(&mut xml, part, time, None, score.meters.get(&time), 0)?;
                cursor = time;
            }
            seek(&mut xml, "backup", cursor - measure.from, None)?;

            if i == 0 {
                // Internal barlines belong to the next measure. Only the
                // final measure also owns its right endpoint.
                let upper = if index + 1 == score.measures.len() {
                    Included(measure.to)
                } else {
                    Excluded(measure.to)
                };
                for (&time, marks) in score.layout.marks.range((Included(measure.from), upper)) {
                    for mark in marks {
                        xml.start("direction", &[("placement", "above")])?;
                        xml.start("direction-type", &[])?;
                        match mark {
                            ScoreMark::Rehearsal(text) => xml.value("rehearsal", text)?,
                            ScoreMark::Coda => xml.empty("coda", &[])?,
                            ScoreMark::Segno => xml.empty("segno", &[])?,
                        }
                        xml.end("direction-type")?;
                        emit_offset(&mut xml, time - measure.from)?;
                        xml.end("direction")?;
                    }
                }
                for (&time, tempo) in score.tempo.range(measure.from..measure.to) {
                    write_tempo(&mut xml, tempo, time - measure.from)?;
                }
            }
            let active_tracks: Vec<_> = tracks
                .iter()
                .copied()
                .filter(|&(.., voice)| voice.notes.range(measure.from..measure.to).next().is_some())
                .collect();
            let mut inline_octaves = vec![Vec::new(); active_tracks.len()];
            for (staff_index, staff) in part.staves.iter().enumerate() {
                let staff_number = staff_index + 1;
                let changes = staff.octaves.changes(measure);
                if !changes.is_empty() {
                    let carrier = active_tracks
                        .iter()
                        .position(|&(home_staff, ..)| home_staff == staff_number);
                    let mut fallback = Vec::new();
                    for change in changes {
                        let fits_carrier = carrier.is_some_and(|idx| {
                            let voice = active_tracks[idx].3;
                            !voice.notes.range(..change.0).next_back().is_some_and(
                                |(&start, note)| {
                                    start < change.0 && change.0 < start + note.duration
                                },
                            )
                        });
                        if fits_carrier {
                            inline_octaves[carrier.unwrap()].push(change);
                        } else {
                            fallback.push(change);
                        }
                    }
                    Octaves::write_fallback(&mut xml, measure, staff_number, &fallback)?;
                }
                for (time, voice, target, direction) in
                    staff.directions.iter().filter(|(time, _, _, _)| {
                        (measure.from..measure.to).contains(time)
                            || (*time == measure.to && index + 1 == score.measures.len())
                    })
                {
                    write_direction(
                        &mut xml,
                        direction,
                        time - measure.from,
                        *target,
                        voice.map(|voice| voice_bases[staff_index] + voice),
                    )?;
                }
            }
            for (&time, chords) in part.harmonies.range(measure.from..measure.to) {
                for (staff, chord) in chords {
                    write_harmony(&mut xml, chord, time - measure.from, *staff)?;
                }
            }

            if active_tracks.is_empty() {
                seek(&mut xml, "forward", measure.to - measure.from, None)?;
            }
            for (track_index, &(home_staff, voice_number, slur_base, voice)) in
                active_tracks.iter().enumerate()
            {
                let track = NoteTrack {
                    part: i + 1,
                    voice: voice_number,
                    slur_base,
                };
                let mut cursor = measure.from;
                let mut octaves = inline_octaves[track_index].iter().copied().peekable();
                if track_index > 0 {
                    seek(&mut xml, "backup", measure.to - measure.from, None)?;
                }
                for (&time, note) in voice.notes.range(measure.from..measure.to) {
                    while let Some(&(oct_time, start, shift)) =
                        octaves.peek().filter(|&&(t, _, _)| t <= time)
                    {
                        octaves.next();
                        seek(
                            &mut xml,
                            "forward",
                            oct_time - cursor,
                            Some((voice_number, voice.staff_at(cursor, 0, home_staff))),
                        )?;
                        cursor = oct_time;
                        Octaves::write_change(&mut xml, start, shift, home_staff)?;
                    }
                    seek(
                        &mut xml,
                        "forward",
                        time - cursor,
                        Some((voice_number, voice.staff_at(cursor, 0, home_staff))),
                    )?;
                    if let Some(group) = voice.graces.get(&time) {
                        for (grace, note) in group {
                            let staff = voice.staff_at(time, *grace, home_staff);
                            let clef = part.staves[staff - 1]
                                .clefs
                                .range(..=time)
                                .next_back()
                                .map(|(_, clef)| clef);
                            write_note_group(&mut xml, note, track, staff, clef)?;
                        }
                    }
                    let staff = voice.staff_at(time, 0, home_staff);
                    let clef = part.staves[staff - 1]
                        .clefs
                        .range(..=time)
                        .next_back()
                        .map(|(_, clef)| clef);
                    write_note_group(&mut xml, note, track, staff, clef)?;
                    cursor = time + note.duration;
                    if let Some(group) = voice.after_graces.get(&cursor) {
                        for (at, grace, ornament) in group {
                            let staff = voice.staff_at(*at, *grace, home_staff);
                            let clef = part.staves[staff - 1]
                                .clefs
                                .range(..=*at)
                                .next_back()
                                .map(|(_, clef)| clef);
                            write_note_group(&mut xml, ornament, track, staff, clef)?;
                        }
                    }
                }
                for (oct_time, start, shift) in octaves {
                    seek(
                        &mut xml,
                        "forward",
                        oct_time - cursor,
                        Some((voice_number, voice.staff_at(cursor, 0, home_staff))),
                    )?;
                    cursor = oct_time;
                    Octaves::write_change(&mut xml, start, shift, home_staff)?;
                }
                seek(
                    &mut xml,
                    "forward",
                    measure.to - cursor,
                    Some((voice_number, voice.staff_at(cursor, 0, home_staff))),
                )?;
            }
            // A trailing forward has no note to anchor the part end. Give
            // readers an explicit end time for offset dynamics and wedges.
            if index + 1 == score.measures.len()
                && measure.right.repeat.is_none()
                && measure.right.ending.is_none()
                && (active_tracks.is_empty()
                    || active_tracks.last().is_some_and(|(.., voice)| {
                        voice
                            .notes
                            .last_key_value()
                            .is_none_or(|(start, note)| start + note.duration < measure.to)
                    }))
            {
                xml.start("barline", &[("location", "right")])?;
                xml.value("bar-style", "regular")?;
                xml.end("barline")?;
            } else {
                write_barline(&mut xml, &measure.right, false)?;
            }
            xml.end("measure")?;
        }
        xml.end("part")?;
    }
    xml.end("score-partwise")?;
    Ok(xml.0.into_inner())
}

fn multi_measure_rests(part: &Part, score: &Score) -> Vec<usize> {
    let measures = &score.measures;
    let mut counts = vec![0; measures.len()];
    let [staff] = part.staves.as_slice() else {
        return counts;
    };
    let [voice] = staff.voices.as_slice() else {
        return counts;
    };
    let mut from = None;
    for (i, measure) in measures.iter().enumerate() {
        let boundary = score
            .meters
            .range(measure.from..measure.to)
            .next()
            .is_some()
            || score.layout.breaks.contains_key(&measure.from)
            || score
                .layout
                .marks
                .range(measure.from..measure.to)
                .next()
                .is_some()
            || measure.left.repeat.is_some()
            || measure.left.ending.is_some()
            || staff.keys.range(measure.from..measure.to).next().is_some()
            || staff.clefs.range(measure.from..measure.to).next().is_some()
            || part
                .harmonies
                .range(measure.from..measure.to)
                .next()
                .is_some();
        let rest = voice
            .notes
            .get(&measure.from)
            .is_some_and(|note| note.measure_rest && note.articulations.is_empty())
            && !measure.implicit
            && measure.right.repeat.is_none()
            && measure.right.ending.is_none();
        if (!rest || boundary) && from.is_some() {
            let start = from.take().unwrap();
            if i - start > 1 {
                counts[start] = i - start;
            }
        }
        if rest && from.is_none() {
            from = Some(i);
        }
    }
    if let Some(start) = from {
        if measures.len() - start > 1 {
            counts[start] = measures.len() - start;
        }
    }
    counts
}

fn write_barline(xml: &mut Xml, bar: &Barline, left: bool) -> Result<()> {
    if bar.repeat.is_none() && bar.ending.is_none() {
        return Ok(());
    }
    xml.start(
        "barline",
        &[("location", if left { "left" } else { "right" })],
    )?;
    if let Some(passes) = &bar.ending {
        let kind = if left {
            "start"
        } else if bar.repeat.is_some() {
            "stop"
        } else {
            "discontinue"
        };
        let numbers = passes
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",");
        xml.empty("ending", &[("number", &numbers), ("type", kind)])?;
    }
    if let Some(times) = bar.repeat {
        if left {
            xml.empty("repeat", &[("direction", "forward")])?;
        } else if bar.ending.is_none() || times != 2 {
            xml.empty(
                "repeat",
                &[("direction", "backward"), ("times", &times.to_string())],
            )?;
        } else {
            xml.empty("repeat", &[("direction", "backward")])?;
        }
    }
    xml.end("barline")
}

pub(super) fn seek(
    xml: &mut Xml,
    element: &str,
    duration: Tick,
    track: Option<(usize, usize)>,
) -> Result<()> {
    if duration < 0 {
        return Err(invalid_events());
    }
    if duration > 0 {
        xml.start(element, &[])?;
        xml.value("duration", duration)?;
        if let Some((voice, staff)) = track {
            xml.value("voice", voice)?;
            xml.value("staff", staff)?;
        }
        xml.end(element)?;
    }
    Ok(())
}

pub(super) fn emit_offset(xml: &mut Xml, offset: Tick) -> Result<()> {
    if offset != 0 {
        xml.value("offset", offset)?;
    }
    Ok(())
}

pub(super) struct Xml(Writer<Vec<u8>>);

impl Xml {
    pub(super) fn score_instrument(&mut self, id: &str, name: &str) -> Result<()> {
        self.start("score-instrument", &[("id", id)])?;
        self.value("instrument-name", name)?;
        self.end("score-instrument")
    }

    pub(super) fn start(&mut self, name: &str, attributes: &[(&str, &str)]) -> Result<()> {
        let mut tag = BytesStart::new(name);
        tag.extend_attributes(attributes.iter().copied());
        self.0.write_event(Event::Start(tag)).map_err(io_error)
    }

    pub(super) fn numbered(&mut self, name: &str, number: Option<usize>) -> Result<()> {
        if let Some(number) = number {
            self.start(name, &[("number", &number.to_string())])
        } else {
            self.start(name, &[])
        }
    }

    pub(super) fn end(&mut self, name: &str) -> Result<()> {
        self.0
            .write_event(Event::End(BytesEnd::new(name)))
            .map_err(io_error)
    }

    pub(super) fn empty(&mut self, name: &str, attributes: &[(&str, &str)]) -> Result<()> {
        let mut tag = BytesStart::new(name);
        tag.extend_attributes(attributes.iter().copied());
        self.0.write_event(Event::Empty(tag)).map_err(io_error)
    }

    pub(super) fn value(&mut self, name: &str, value: impl ToString) -> Result<()> {
        self.text(name, &[], &value.to_string())
    }

    pub(super) fn text(
        &mut self,
        name: &str,
        attributes: &[(&str, &str)],
        value: &str,
    ) -> Result<()> {
        if value.chars().any(|c| !matches!(c, '\t' | '\r' | '\n' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}')) {
            return Err(failure("musicxml-text", "notation contains a character forbidden by XML 1.0"));
        }
        self.start(name, attributes)?;
        self.0
            .write_event(Event::Text(BytesText::new(value)))
            .map_err(io_error)?;
        self.end(name)
    }
}
