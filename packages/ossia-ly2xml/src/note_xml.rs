use super::events::{Clef, Fraction, Sound};
use super::notes::{Head, Note};
use super::write::Xml;
use super::{invalid_events, Result};
use ossia_types::AppError;
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
pub(super) struct NoteTrack {
    pub part: usize,
    pub voice: usize,
    pub slur_base: usize,
}

pub(super) fn write_note_group(
    xml: &mut Xml,
    note: &Note,
    track: NoteTrack,
    staff: usize,
    clef: Option<&Clef>,
) -> Result<()> {
    if note.heads.is_empty() {
        return write_note(xml, note, None, false, track, staff, clef);
    }
    for (index, head) in note.heads.iter().enumerate() {
        write_note(xml, note, Some(head), index != 0, track, staff, clef)?;
    }
    Ok(())
}

fn write_note(
    xml: &mut Xml,
    note: &Note,
    head: Option<&Head>,
    chord: bool,
    track: NoteTrack,
    staff: usize,
    clef: Option<&Clef>,
) -> Result<()> {
    if note.hidden_rest {
        xml.start("note", &[("print-object", "no")])?;
    } else {
        xml.start("note", &[])?;
    }
    if let Some(slash) = note.grace {
        let slash = if slash { "yes" } else { "no" };
        if let Some(percent) = note.steal_previous {
            xml.empty(
                "grace",
                &[
                    ("slash", slash),
                    ("steal-time-previous", &percent.to_string()),
                ],
            )?;
        } else {
            xml.empty("grace", &[("slash", slash)])?;
        }
    }
    if chord {
        xml.empty("chord", &[])?;
    }
    let sound = head.map(|head| &head.sound);
    match sound {
        Some(Sound::Pitch(pitch)) => {
            xml.start("pitch", &[])?;
            xml.value("step", pitch.step()?)?;
            if pitch.2 .0 != 0 {
                match pitch.2 {
                    Fraction(n, 1) => xml.value("alter", n)?,
                    Fraction(n, 2) => xml.value("alter", n as f64 / 2.0)?,
                    _ => return Err(invalid_events()),
                }
            }
            xml.value("octave", pitch.1)?;
            xml.end("pitch")?;
        }
        Some(Sound::Unpitched(sound)) => sound.write_display(xml)?,
        None if note.measure_rest => xml.empty("rest", &[("measure", "yes")])?,
        None => {
            if let Some((step, octave)) = note
                .rest_position
                .and_then(|position| rest_display(position, clef))
            {
                xml.start("rest", &[])?;
                xml.value("display-step", step)?;
                xml.value("display-octave", octave)?;
                xml.end("rest")?;
            } else {
                xml.empty("rest", &[])?;
            }
        }
    }
    if note.grace.is_none() {
        xml.value("duration", note.duration)?;
    }
    let tie_start = head.is_some_and(|head| head.tie_start);
    let tie_stop = head.is_some_and(|head| head.tie_stop);
    ties(xml, "tie", tie_start, tie_stop)?;
    if let Some(Sound::Unpitched(sound)) = sound {
        xml.empty("instrument", &[("id", &sound.instrument_id(track.part))])?;
    }
    xml.value("voice", track.voice)?;
    if !note.measure_rest {
        let kind = duration_type(note.written.1).ok_or_else(|| {
            AppError::unsupported("MusicXML export does not support this written note duration")
        })?;
        xml.value("type", kind)?;
        for _ in 0..note.written.2 {
            xml.empty("dot", &[])?;
        }
    }
    if let Some(head) = head.filter(|head| head.force || head.cautionary) {
        let Sound::Pitch(pitch) = &head.sound else {
            return Err(invalid_events());
        };
        let value = match pitch.2 {
            Fraction(-2, 1) => "flat-flat",
            Fraction(-3, 2) => "three-quarters-flat",
            Fraction(-1, 1) => "flat",
            Fraction(-1, 2) => "quarter-flat",
            Fraction(0, 1) => "natural",
            Fraction(1, 2) => "quarter-sharp",
            Fraction(1, 1) => "sharp",
            Fraction(3, 2) => "three-quarters-sharp",
            Fraction(2, 1) => "double-sharp",
            _ => {
                return Err(AppError::unsupported(
                    "MusicXML export does not support this explicit accidental",
                ))
            }
        };
        let attrs: &[(&str, &str)] = if head.cautionary {
            &[("cautionary", "yes"), ("parentheses", "yes")]
        } else {
            &[]
        };
        xml.text("accidental", attrs, value)?;
    }
    if let Some((actual, normal)) = note.tuplet {
        xml.start("time-modification", &[])?;
        xml.value("actual-notes", actual)?;
        xml.value("normal-notes", normal)?;
        xml.end("time-modification")?;
    }
    if let Some(stem) = note
        .stem
        .filter(|_| !note.heads.is_empty() && note.written.1 > 0)
    {
        xml.value("stem", if stem > 0 { "up" } else { "down" })?;
    }
    let technique = if let Some(Head {
        sound: Sound::Unpitched(sound),
        parenthesized,
        ..
    }) = head
    {
        let attrs: &[(&str, &str)] = if *parenthesized {
            &[("parentheses", "yes")]
        } else {
            &[]
        };
        xml.text("notehead", attrs, sound.notehead)?;
        sound.technique
    } else {
        None
    };
    xml.value("staff", staff)?;
    if !chord {
        for (index, beam) in note.beams.iter().enumerate() {
            xml.text(
                "beam",
                &[("number", &(index + 1).to_string())],
                beam.xml_text(),
            )?;
        }
    }

    let mut articulations = BTreeSet::new();
    if let Some(head) = head {
        articulations.extend(head.articulations.iter().copied());
    }
    if !chord {
        articulations.extend(note.articulations.iter().copied());
    }
    let group_notations = !chord
        && (!note.slurs.is_empty()
            || !note.tuplet_start.is_empty()
            || !note.tuplet_stop.is_empty()
            || note.tremolo.is_some());
    let tab = head.and_then(|head| head.tab.as_ref());
    let arpeggio = note.arpeggio.filter(|_| head.is_some());
    if tie_start
        || tie_stop
        || group_notations
        || !articulations.is_empty()
        || tab.is_some()
        || technique.is_some()
        || arpeggio.is_some()
    {
        xml.start("notations", &[])?;
        ties(xml, "tied", tie_start, tie_stop)?;
        if !chord {
            for &(number, kind, placement) in &note.slurs {
                let num = (track.slur_base + usize::from(number)).to_string();
                let mut attrs = vec![("type", kind), ("number", num.as_str())];
                if kind == "start" {
                    if placement == 1 {
                        attrs.push(("placement", "above"));
                    } else if placement == -1 {
                        attrs.push(("placement", "below"));
                    }
                }
                xml.empty("slur", &attrs)?;
            }
            for bracket in note
                .tuplet_start
                .iter()
                .chain(note.tuplet_stop.iter().rev())
            {
                bracket.write(xml)?;
            }
            if let Some(lines) = note.tremolo {
                xml.start("ornaments", &[])?;
                xml.text("tremolo", &[("type", "single")], &lines.to_string())?;
                xml.end("ornaments")?;
            }
        }
        if !articulations.is_empty() {
            crate::marks::write_marks(xml, articulations)?;
        }
        if let Some((mark, placement)) = technique {
            xml.start("technical", &[])?;
            xml.empty(mark, &[("placement", placement)])?;
            xml.end("technical")?;
        }
        if let Some(tab) = tab {
            xml.start("technical", &[])?;
            xml.value("string", tab.string)?;
            xml.value("fret", tab.fret)?;
            xml.end("technical")?;
        }
        if let Some(direction) = arpeggio {
            let attributes: &[(&str, &str)] = match direction {
                -1 => &[("direction", "down")],
                1 => &[("direction", "up")],
                _ => &[],
            };
            xml.empty("arpeggiate", attributes)?;
        }
        xml.end("notations")?;
    }

    if !chord {
        for lyric in &note.lyrics {
            xml.numbered("lyric", Some(lyric.verse))?;
            if let Some(text) = &lyric.text {
                xml.value("syllabic", lyric.syllabic)?;
                xml.value("text", text)?;
            }
            if let Some(kind) = lyric.extend {
                xml.empty("extend", &[("type", kind)])?;
            }
            xml.end("lyric")?;
        }
    }
    xml.end("note")
}

pub(super) fn duration_type(log: i8) -> Option<&'static str> {
    let index = usize::try_from(i16::from(log) + 3).ok()?;
    [
        "maxima", "long", "breve", "whole", "half", "quarter", "eighth", "16th", "32nd", "64th",
        "128th", "256th", "512th", "1024th",
    ]
    .get(index)
    .copied()
}

fn rest_display(position: i8, clef: Option<&Clef>) -> Option<(&'static str, i32)> {
    let (glyph, clef_position, _) = clef?;
    let base = match glyph.as_str() {
        "clefs.G" | "clefs.G_change" => 4 * 7 + 4,
        "clefs.F" | "clefs.F_change" => 3 * 7 + 3,
        "clefs.C" | "clefs.C_change" => 4 * 7,
        _ => return None,
    };
    let diatonic = base - i32::from(*clef_position) + i32::from(position);
    let octave = diatonic.div_euclid(7);
    let step = diatonic.rem_euclid(7) as usize;
    (0..=9)
        .contains(&octave)
        .then(|| (["C", "D", "E", "F", "G", "A", "B"][step], octave))
}

fn ties(xml: &mut Xml, element: &str, start: bool, stop: bool) -> Result<()> {
    if stop {
        xml.empty(element, &[("type", "stop")])?;
    }
    if start {
        xml.empty(element, &[("type", "start")])?;
    }
    Ok(())
}
