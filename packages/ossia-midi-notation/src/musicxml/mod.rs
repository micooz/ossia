//! Construct a MusicXML score from quantized instrument parts.

mod drums;
mod parts;
mod triplets;
mod voices;

pub use parts::{write_musicxml_parts, write_musicxml_parts_with_keys, NotationPart};

use crate::{NotationInstrument, QuantizedNote};
use ossia_types::{AppError, NotationStaff};
use std::fmt::Write;

const DIVISIONS: u64 = 480;
const MAX_MEASURES: usize = 100_000;

struct Chord {
    start_tick: u64,
    end_tick: u64,
    pitches: Vec<(u8, u64)>,
    staccato: bool,
    triplet: Option<triplets::Triplet>,
}

/// A time signature beginning at the given quantized tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub tick: u64,
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub(crate) fn beat_ticks(self) -> u64 {
        if self.denominator == 8 && self.numerator >= 6 && self.numerator.is_multiple_of(3) {
            720
        } else {
            1920 / u64::from(self.denominator)
        }
    }
}

/// A key signature beginning at a bar boundary in 480-division ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySignature {
    pub tick: u64,
    pub fifths: i8,
    pub minor: bool,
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
    write_musicxml_parts(
        &[NotationPart {
            notes,
            instrument,
            staves: None,
        }],
        signatures,
        pickup_ticks,
        title,
        tempos,
    )
}

fn write_part(
    part: &NotationPart<'_>,
    part_number: usize,
    signatures: &[TimeSignature],
    pickup_ticks: u64,
    tempos: &[(u64, f64)],
    keys: &[KeySignature],
    score_end: u64,
) -> Result<(String, String), AppError> {
    let NotationPart {
        notes,
        instrument,
        staves,
    } = *part;
    let staff_layout = instrument.staff();
    if notes.is_empty() || signatures.is_empty() || signatures[0].tick != 0 {
        return Err(AppError::invalid(
            "a score needs notes and an initial time signature",
        ));
    }
    if keys.iter().any(|key| !(-7..=7).contains(&key.fifths))
        || keys.windows(2).any(|pair| pair[0].tick >= pair[1].tick)
    {
        return Err(AppError::invalid("invalid key signature"));
    }
    if staves.is_some_and(|staves| {
        staff_layout != NotationStaff::Grand
            || staves.len() != notes.len()
            || staves.iter().any(|staff| *staff > 1)
    }) {
        return Err(AppError::invalid("invalid note staff assignment"));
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
                || n.piano_staff.is_some_and(|staff| staff > 1)
        })
    {
        return Err(AppError::invalid("invalid quantized score"));
    }
    let kit = (staff_layout == NotationStaff::Percussion)
        .then(|| drums::Kit::new(part_number, notes))
        .transpose()?;
    let keys = if kit.is_some() { &[][..] } else { keys };
    let voices = if let Some(kit) = &kit {
        kit.voices()?
    } else {
        voices::allocate(notes, instrument, staves)?
    };
    let other_voice_boundaries: [Vec<Vec<u64>>; 2] = std::array::from_fn(|staff| {
        (0..voices[staff].len().max(1))
            .map(|voice_index| {
                // Fixed drum stems can beam across a pedal attack.
                if kit.is_some() {
                    return Vec::new();
                }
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

    let name = instrument.name()?;
    let mut definition =
        format!(r#"<score-part id="P{part_number}"><part-name>{name}</part-name>"#);
    if let Some(kit) = &kit {
        kit.write_instruments(&mut definition)?;
    } else if staff_layout != NotationStaff::Grand {
        // Acoustic piano uses the default GM program on both staves.
        let program = u16::from(
            instrument
                .program()
                .ok_or_else(|| AppError::invalid("missing melodic program"))?,
        ) + 1;
        let sound = instrument
            .musicxml_sound()
            .map(|sound| format!("<instrument-sound>{sound}</instrument-sound>"))
            .unwrap_or_default();
        // Without a source channel in NotationPart, allow the reader to
        // allocate channels rather than forcing every melody onto channel 1.
        write!(definition, r#"<score-instrument id="I{part_number}"><instrument-name>{name}</instrument-name>{sound}</score-instrument><midi-instrument id="I{part_number}"><midi-program>{program}</midi-program></midi-instrument>"#).unwrap();
    }
    definition.push_str("</score-part>");

    let mut xml = format!(r#"<part id="P{part_number}">"#);
    let mut start = 0u64;
    let mut index = 0;
    let mut number = 1;
    while start < score_end {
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
        if keys.iter().any(|key| key.tick > start && key.tick < stop) {
            return Err(AppError::invalid(
                "key signature change is not on a barline",
            ));
        }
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
        let key_change = keys.iter().find(|key| key.tick == start);
        let active_key = keys
            .iter()
            .rev()
            .find(|key| key.tick <= start)
            .map(|key| (key.fifths, key.minor));
        if start == 0 || signature.tick == start || key_change.is_some() {
            write!(xml, "<attributes><divisions>{DIVISIONS}</divisions>").unwrap();
            if let Some(key) = key_change {
                write!(
                    xml,
                    "<key><fifths>{}</fifths><mode>{}</mode></key>",
                    key.fifths,
                    if key.minor { "minor" } else { "major" }
                )
                .unwrap();
            }
            if start == 0 || signature.tick == start {
                write!(
                    xml,
                    "<time><beats>{}</beats><beat-type>{}</beat-type></time>",
                    signature.numerator, signature.denominator
                )
                .unwrap();
            }
            if start == 0 {
                xml.push_str(match staff_layout {
                    NotationStaff::Grand => r#"<staves>2</staves><clef number="1"><sign>G</sign><line>2</line></clef><clef number="2"><sign>F</sign><line>4</line></clef>"#,
                    NotationStaff::Percussion => "<clef><sign>percussion</sign><line>3</line></clef>",
                    NotationStaff::Bass => "<clef><sign>F</sign><line>4</line></clef>",
                    NotationStaff::Guitar => "<clef><sign>G</sign><line>2</line><clef-octave-change>-1</clef-octave-change></clef>",
                    NotationStaff::Treble => "<clef><sign>G</sign><line>2</line></clef>",
                });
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
        let staff_count = instrument.staff_count();
        for (staff, staff_voices) in voices.iter().take(staff_count).enumerate() {
            for (voice_index, boundaries) in other_voice_boundaries[staff].iter().enumerate() {
                if !first_voice {
                    write!(xml, "<backup><duration>{measure_len}</duration></backup>").unwrap();
                }
                first_voice = false;
                let voice = if let Some(kit) = &kit {
                    kit.voice_number(voice_index)
                } else {
                    staff * 100 + voice_index + 1
                };
                let mut cursor = start;
                let mut slices = Vec::new();
                for note in staff_voices.get(voice_index).into_iter().flatten() {
                    if note.end_tick <= start || note.start_tick >= stop {
                        continue;
                    }
                    if let Some(triplet) = note.triplet {
                        if note.end_tick > stop {
                            return Err(AppError::invalid("triplet crosses a barline"));
                        }
                        slices.push((
                            note,
                            note.start_tick,
                            note.end_tick - note.start_tick,
                            triplet.kind,
                            0,
                        ));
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
                let beat_ticks = signature.beat_ticks();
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
                    if !matches!(kind, "eighth" | "16th" | "32nd" | "64th" | "128th")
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
                            || !matches!(next_kind, "eighth" | "16th" | "32nd" | "64th" | "128th")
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
                        write_gap(
                            &mut xml,
                            at - cursor,
                            voice,
                            staff + 1,
                            voice_index != 0 && kit.is_none(),
                        );
                    }
                    if let Some(kit) = &kit {
                        if at != note.start_tick || at + duration != note.end_tick {
                            return Err(AppError::invalid("drum stroke would need a tie"));
                        }
                        kit.write_chord(&mut xml, note, voice, kind, dots, beam)?;
                        cursor = at + duration;
                        continue;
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
                            note.staccato && chord_index == 0,
                            if chord_index == 0 { beam } else { None },
                            active_key,
                            note.triplet,
                        );
                    }
                    cursor = at + duration;
                }
                if cursor < stop {
                    write_gap(
                        &mut xml,
                        stop - cursor,
                        voice,
                        staff + 1,
                        voice_index != 0 && kit.is_none(),
                    );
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
    xml.push_str("</part>");
    Ok((definition, xml))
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
    const VALUES: [(u64, &str, u8); 16] = [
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
        (90, "32nd", 1),
        (60, "32nd", 0),
        (45, "64th", 1),
        (30, "64th", 0),
        (15, "128th", 0),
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
    staccato: bool,
    beam: Option<&str>,
    key: Option<(i8, bool)>,
    triplet: Option<triplets::Triplet>,
) {
    let pitch = i16::from(pitch);
    let fallback = if key.is_some_and(|(fifths, _)| fifths < 0) {
        match pitch % 12 {
            1 => ("D", -1),
            3 => ("E", -1),
            6 => ("G", -1),
            8 => ("A", -1),
            10 => ("B", -1),
            _ => match pitch % 12 {
                0 => ("C", 0),
                2 => ("D", 0),
                4 => ("E", 0),
                5 => ("F", 0),
                7 => ("G", 0),
                9 => ("A", 0),
                _ => ("B", 0),
            },
        }
    } else {
        match pitch % 12 {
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
        }
    };
    let natural = [
        ("C", 0),
        ("D", 2),
        ("E", 4),
        ("F", 5),
        ("G", 7),
        ("A", 9),
        ("B", 11),
    ];
    let (step, alter, base) = key
        .and_then(|(fifths, _)| {
            let order = if fifths < 0 { "BEADGCF" } else { "FCGDAEB" };
            natural.iter().find_map(|&(step, base)| {
                let alter = if order.find(step).unwrap() < fifths.unsigned_abs() as usize {
                    fifths.signum()
                } else {
                    0
                };
                ((base + i16::from(alter)).rem_euclid(12) == pitch % 12)
                    .then_some((step, alter, base))
            })
        })
        .unwrap_or_else(|| {
            let base = natural
                .iter()
                .find(|(name, _)| *name == fallback.0)
                .unwrap()
                .1;
            (fallback.0, fallback.1, base)
        });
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
        (pitch - base - i16::from(alter)) / 12 - 1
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
    if triplet.is_some() {
        xml.push_str("<time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification>");
    }
    write!(xml, "<staff>{staff}</staff>").unwrap();
    if let Some(beam) = beam {
        write!(xml, "<beam number=\"1\">{beam}</beam>").unwrap();
    }
    let edge = triplet.filter(|_| !chord_member).and_then(|t| t.edge);
    if tie_in || tie_out || staccato || edge.is_some() {
        xml.push_str("<notations>");
        if tie_in {
            xml.push_str("<tied type=\"stop\"/>");
        }
        if tie_out {
            xml.push_str("<tied type=\"start\"/>");
        }
        if let Some(edge) = edge {
            write!(xml, "<tuplet type=\"{edge}\"/>").unwrap();
        }
        if staccato && !tie_in && !tie_out {
            xml.push_str("<articulations><staccato/></articulations>");
        }
        xml.push_str("</notations>");
    }
    xml.push_str("</note>");
}

#[cfg(test)]
#[path = "../../tests/musicxml/mod.rs"]
mod tests;
