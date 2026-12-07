//! Construct a MusicXML score from quantized instrument parts.

mod parts;

pub use parts::{write_musicxml_parts, NotationPart};

use crate::{NotationInstrument, QuantizedNote};
use ossia_types::AppError;
use std::fmt::Write;

const DIVISIONS: u64 = 480;
const MAX_MEASURES: usize = 100_000;

struct Chord {
    start_tick: u64,
    end_tick: u64,
    pitches: Vec<(u8, u64)>,
}

/// A time signature beginning at the given quantized tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub tick: u64,
    pub numerator: u8,
    pub denominator: u8,
}

/// Write quantized piano notes as a two-staff MusicXML score.
///
/// Notes are assigned to staves by pitch and non-overlapping voices are allocated
/// within each staff. Ties preserve notes split across notation durations or bars.
#[cfg(test)]
pub(crate) fn write_musicxml(
    notes: &[QuantizedNote],
    signatures: &[TimeSignature],
) -> Result<String, AppError> {
    write_musicxml_with_pickup(notes, signatures, 0, NotationInstrument::Piano)
}

/// Write a score with an optional shortened first measure, in 480-division ticks.
pub fn write_musicxml_with_pickup(
    notes: &[QuantizedNote],
    signatures: &[TimeSignature],
    pickup_ticks: u64,
    instrument: NotationInstrument,
) -> Result<String, AppError> {
    write_musicxml_with_metadata(notes, signatures, pickup_ticks, instrument, None, &[])
}

/// Write notation with an optional title and grid-derived quarter-note tempos.
pub fn write_musicxml_with_metadata(
    notes: &[QuantizedNote],
    signatures: &[TimeSignature],
    pickup_ticks: u64,
    instrument: NotationInstrument,
    title: Option<&str>,
    tempos: &[(u64, f64)],
) -> Result<String, AppError> {
    write_part(notes, signatures, pickup_ticks, instrument, title, tempos)
}

fn write_part(
    notes: &[QuantizedNote],
    signatures: &[TimeSignature],
    pickup_ticks: u64,
    instrument: NotationInstrument,
    title: Option<&str>,
    tempos: &[(u64, f64)],
) -> Result<String, AppError> {
    if let NotationInstrument::Guitar(program) = instrument {
        if !(24..=31).contains(&program) {
            return Err(AppError::invalid("invalid guitar MIDI program"));
        }
    }
    if notes.is_empty() || signatures.is_empty() || signatures[0].tick != 0 {
        return Err(AppError::invalid(
            "a score needs notes and an initial time signature",
        ));
    }
    if signatures
        .iter()
        .any(|s| s.numerator == 0 || !matches!(s.denominator, 1 | 2 | 4 | 8 | 16))
        || signatures.windows(2).any(|s| s[0].tick >= s[1].tick)
        || (pickup_ticks > 0
            && (!pickup_ticks.is_multiple_of(120)
                || pickup_ticks
                    >= u64::from(signatures[0].numerator) * 4 * DIVISIONS
                        / u64::from(signatures[0].denominator)))
        || notes.iter().any(|n| {
            n.pitch > 127
                || n.start_tick >= n.end_tick
                || n.start_tick % 120 != 0
                || n.end_tick % 120 != 0
        })
    {
        return Err(AppError::invalid("invalid quantized piano score"));
    }
    let end = notes.iter().map(|n| n.end_tick).max().unwrap();
    let mut sorted = notes.to_vec();
    sorted.sort_by_key(|note| (note.start_tick, note.pitch, note.end_tick));
    let mut groups: [Vec<Chord>; 2] = [Vec::new(), Vec::new()];
    for note in sorted {
        let staff = usize::from(instrument == NotationInstrument::Piano && note.pitch < 60);
        if let Some(chord) = groups[staff]
            .last_mut()
            .filter(|chord| chord.start_tick == note.start_tick)
        {
            chord.end_tick = chord.end_tick.max(note.end_tick);
            chord.pitches.push((note.pitch, note.end_tick));
            continue;
        }
        groups[staff].push(Chord {
            start_tick: note.start_tick,
            end_tick: note.end_tick,
            pitches: vec![(note.pitch, note.end_tick)],
        });
    }
    let mut voices: [Vec<Vec<Chord>>; 2] = [Vec::new(), Vec::new()];
    for (staff, groups) in groups.into_iter().enumerate() {
        for chord in groups {
            let available = voices[staff].iter().position(|voice| {
                voice
                    .last()
                    .is_none_or(|previous| previous.end_tick <= chord.start_tick)
            });
            let voice = available.unwrap_or_else(|| {
                voices[staff].push(Vec::new());
                voices[staff].len() - 1
            });
            voices[staff][voice].push(chord);
        }
    }
    let other_voice_boundaries: [Vec<Vec<u64>>; 2] = std::array::from_fn(|staff| {
        (0..voices[staff].len().max(1))
            .map(|voice_index| {
                let mut times: Vec<_> = voices[staff]
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| *index != voice_index)
                    .flat_map(|(_, voice)| {
                        voice
                            .iter()
                            .flat_map(|chord| [chord.start_tick, chord.end_tick])
                    })
                    .collect();
                times.sort_unstable();
                times.dedup();
                times
            })
            .collect()
    });

    let (name, program, sound) = match instrument {
        NotationInstrument::Piano => ("Piano", 1, "keyboard.piano"),
        NotationInstrument::Violin => ("Violin", 41, "strings.violin"),
        NotationInstrument::Cello => ("Cello", 43, "strings.cello"),
        NotationInstrument::Flute => ("Flute", 74, "wind.flutes.flute"),
        NotationInstrument::Guitar(program) => ("Guitar", u16::from(program) + 1, "pluck.guitar"),
    };
    let mut xml = if instrument == NotationInstrument::Piano {
        String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<score-partwise version=\"4.0\"><part-list><score-part id=\"P1\"><part-name>Piano</part-name></score-part></part-list><part id=\"P1\">")
    } else {
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<score-partwise version=\"4.0\"><part-list><score-part id=\"P1\"><part-name>{name}</part-name><score-instrument id=\"I1\"><instrument-name>{name}</instrument-name><instrument-sound>{sound}</instrument-sound></score-instrument><midi-instrument id=\"I1\"><midi-channel>1</midi-channel><midi-program>{program}</midi-program></midi-instrument></score-part></part-list><part id=\"P1\">")
    };
    if let Some(title) = title {
        let escaped = title
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&apos;");
        xml = xml.replacen(
            "<part-list>",
            &format!("<work><work-title>{escaped}</work-title></work><part-list>"),
            1,
        );
    }
    let mut start = 0u64;
    let mut index = 0;
    let mut number = 1;
    while start < end {
        if number > MAX_MEASURES {
            return Err(AppError::invalid("too many measures"));
        }
        if index + 1 < signatures.len() && signatures[index + 1].tick == start {
            index += 1;
        }
        let signature = signatures[index];
        let full_measure_len =
            u64::from(signature.numerator) * 4 * DIVISIONS / u64::from(signature.denominator);
        let measure_len = if number == 1 && pickup_ticks > 0 {
            pickup_ticks
        } else {
            full_measure_len
        };
        let stop = start
            .checked_add(measure_len)
            .ok_or_else(|| AppError::invalid("score duration is too large"))?;
        if signatures
            .get(index + 1)
            .is_some_and(|next| next.tick < stop)
        {
            return Err(AppError::invalid(
                "time signature change is not on a barline",
            ));
        }
        let label = if pickup_ticks > 0 { number - 1 } else { number };
        if number == 1 && pickup_ticks > 0 {
            write!(xml, "<measure number=\"{label}\" implicit=\"yes\">").unwrap();
        } else {
            write!(xml, "<measure number=\"{label}\">").unwrap();
        }
        if start == 0 || signature.tick == start {
            write!(xml, "<attributes><divisions>{DIVISIONS}</divisions><time><beats>{}</beats><beat-type>{}</beat-type></time>", signature.numerator, signature.denominator).unwrap();
            if start == 0 {
                if instrument == NotationInstrument::Piano {
                    xml.push_str("<staves>2</staves><clef number=\"1\"><sign>G</sign><line>2</line></clef><clef number=\"2\"><sign>F</sign><line>4</line></clef>");
                } else if instrument == NotationInstrument::Cello {
                    xml.push_str("<clef><sign>F</sign><line>4</line></clef>");
                } else {
                    xml.push_str("<clef><sign>G</sign><line>2</line></clef>");
                }
            }
            xml.push_str("</attributes>");
        }
        for &(tick, bpm) in tempos
            .iter()
            .filter(|(tick, _)| *tick >= start && *tick < stop)
        {
            if !bpm.is_finite() || bpm <= 0.0 {
                return Err(AppError::invalid("invalid notation tempo"));
            }
            // musicxml2ly requires an integer initial tempo.
            let bpm = (bpm.round() as u64).max(1);
            write!(xml, "<direction><direction-type><words></words></direction-type><offset>{}</offset><sound tempo=\"{bpm}\"/></direction>", tick - start).unwrap();
        }
        let mut first_voice = true;
        let staff_count = if instrument == NotationInstrument::Piano {
            2
        } else {
            1
        };
        for (staff, staff_voices) in voices.iter().take(staff_count).enumerate() {
            for (voice_index, boundaries) in other_voice_boundaries[staff].iter().enumerate() {
                if !first_voice {
                    write!(xml, "<backup><duration>{measure_len}</duration></backup>").unwrap();
                }
                first_voice = false;
                let voice = staff * 100 + voice_index + 1;
                let mut cursor = start;
                let mut slices = Vec::new();
                for note in staff_voices.get(voice_index).into_iter().flatten() {
                    if note.end_tick <= start || note.start_tick >= stop {
                        continue;
                    }
                    let note_end = note.end_tick.min(stop);
                    let mut at = note.start_tick.max(start);
                    while at < note_end {
                        let boundary = note
                            .pitches
                            .iter()
                            .filter_map(|(_, end)| (*end > at).then_some(*end))
                            .min()
                            .unwrap()
                            .min(note_end);
                        let remaining = boundary - at;
                        let (duration, kind, dots) = duration_value(remaining);
                        slices.push((note, at, duration, kind, dots));
                        at += duration;
                    }
                }
                // A compound eighth-note meter groups three eighths per beat.
                let beat_ticks = if signature.denominator == 8
                    && signature.numerator >= 6
                    && signature.numerator.is_multiple_of(3)
                {
                    720
                } else {
                    1920 / u64::from(signature.denominator)
                };
                let phase_offset = if number == 1 && pickup_ticks > 0 {
                    full_measure_len - pickup_ticks
                } else {
                    0
                };
                let mut beams = vec![None; slices.len()];
                let mut first = 0;
                while first < slices.len() {
                    let (_, at, duration, kind, _) = slices[first];
                    let phase = at - start + phase_offset;
                    if !matches!(kind, "eighth" | "16th" | "32nd")
                        || phase % beat_ticks + duration > beat_ticks
                    {
                        first += 1;
                        continue;
                    }
                    let mut last = first + 1;
                    while last < slices.len() {
                        let (_, prev_at, prev_duration, _, _) = slices[last - 1];
                        let (_, next_at, next_duration, next_kind, _) = slices[last];
                        let next_phase = next_at - start + phase_offset;
                        if next_at != prev_at + prev_duration
                            || next_phase / beat_ticks != phase / beat_ticks
                            || next_phase % beat_ticks + next_duration > beat_ticks
                            || !matches!(next_kind, "eighth" | "16th" | "32nd")
                        {
                            break;
                        }
                        // musicxml2ly switches between single- and multi-voice
                        // stem directions when another voice enters or exits.
                        // Ending the beam there avoids joining opposite stems.
                        let boundary_index = boundaries.partition_point(|time| *time <= at);
                        if boundaries
                            .get(boundary_index)
                            .is_some_and(|time| *time <= next_at)
                        {
                            break;
                        }
                        last += 1;
                    }
                    if last - first >= 2 {
                        beams[first] = Some("begin");
                        for beam in &mut beams[first + 1..last - 1] {
                            *beam = Some("continue");
                        }
                        beams[last - 1] = Some("end");
                    }
                    first = last;
                }
                for ((note, at, duration, kind, dots), beam) in slices.into_iter().zip(beams) {
                    if at > cursor {
                        write_gap(&mut xml, at - cursor, voice, staff + 1, voice_index != 0);
                    }
                    let tie_in = at > note.start_tick;
                    for (chord_index, &(pitch, pitch_end)) in
                        note.pitches.iter().filter(|(_, end)| *end > at).enumerate()
                    {
                        write_note(
                            &mut xml,
                            pitch,
                            duration,
                            kind,
                            dots,
                            voice,
                            staff + 1,
                            tie_in,
                            at + duration < pitch_end,
                            chord_index != 0,
                            if chord_index == 0 { beam } else { None },
                        );
                    }
                    cursor = at + duration;
                }
                if cursor < stop {
                    write_gap(&mut xml, stop - cursor, voice, staff + 1, voice_index != 0);
                }
            }
        }
        xml.push_str("<barline location=\"right\"><bar-style>regular</bar-style></barline>");
        xml.push_str("</measure>");
        start = stop;
        number += 1;
    }
    if signatures.last().is_some_and(|s| s.tick >= start) {
        return Err(AppError::invalid("time signature is beyond the score"));
    }
    xml.push_str("</part></score-partwise>");
    Ok(xml)
}

fn write_gap(xml: &mut String, mut ticks: u64, voice: usize, staff: usize, hidden: bool) {
    if hidden {
        write!(xml, "<forward><duration>{ticks}</duration><voice>{voice}</voice><staff>{staff}</staff></forward>").unwrap();
        return;
    }
    while ticks > 0 {
        let (duration, kind, dots) = duration_value(ticks);
        write!(
            xml,
            "<note><rest/><duration>{duration}</duration><voice>{voice}</voice><type>{kind}</type>"
        )
        .unwrap();
        for _ in 0..dots {
            xml.push_str("<dot/>");
        }
        write!(xml, "<staff>{staff}</staff></note>").unwrap();
        ticks -= duration;
    }
}

fn duration_value(remaining: u64) -> (u64, &'static str, u8) {
    const VALUES: [(u64, &str, u8); 12] = [
        (2880, "whole", 1),
        (1920, "whole", 0),
        (1440, "half", 1),
        (960, "half", 0),
        (720, "quarter", 1),
        (480, "quarter", 0),
        (360, "eighth", 1),
        (240, "eighth", 0),
        (180, "16th", 1),
        (120, "16th", 0),
        (60, "32nd", 0),
        (1, "1024th", 0),
    ];
    VALUES
        .into_iter()
        .find(|value| value.0 <= remaining)
        .unwrap()
}

#[allow(clippy::too_many_arguments)]
fn write_note(
    xml: &mut String,
    pitch: u8,
    duration: u64,
    kind: &str,
    dots: u8,
    voice: usize,
    staff: usize,
    tie_in: bool,
    tie_out: bool,
    chord_member: bool,
    beam: Option<&str>,
) {
    let (step, alter) = match pitch % 12 {
        0 => ("C", 0),
        1 => ("C", 1),
        2 => ("D", 0),
        3 => ("D", 1),
        4 => ("E", 0),
        5 => ("F", 0),
        6 => ("F", 1),
        7 => ("G", 0),
        8 => ("G", 1),
        9 => ("A", 0),
        10 => ("A", 1),
        _ => ("B", 0),
    };
    xml.push_str("<note>");
    if chord_member {
        xml.push_str("<chord/>");
    }
    write!(xml, "<pitch><step>{step}</step>").unwrap();
    if alter != 0 {
        write!(xml, "<alter>{alter}</alter>").unwrap();
    }
    write!(
        xml,
        "<octave>{}</octave></pitch><duration>{duration}</duration>",
        i16::from(pitch) / 12 - 1
    )
    .unwrap();
    if tie_in {
        xml.push_str("<tie type=\"stop\"/>");
    }
    if tie_out {
        xml.push_str("<tie type=\"start\"/>");
    }
    write!(xml, "<voice>{voice}</voice><type>{kind}</type>").unwrap();
    for _ in 0..dots {
        xml.push_str("<dot/>");
    }
    write!(xml, "<staff>{staff}</staff>").unwrap();
    if let Some(beam) = beam {
        write!(xml, "<beam number=\"1\">{beam}</beam>").unwrap();
    }
    if tie_in || tie_out {
        xml.push_str("<notations>");
        if tie_in {
            xml.push_str("<tied type=\"stop\"/>");
        }
        if tie_out {
            xml.push_str("<tied type=\"start\"/>");
        }
        xml.push_str("</notations>");
    }
    xml.push_str("</note>");
}

#[cfg(test)]
#[path = "../../tests/musicxml/mod.rs"]
mod tests;
