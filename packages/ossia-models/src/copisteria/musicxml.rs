//! Draft MusicXML serialization for benchmarking score reconstruction.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::beams::Beams;
use super::ties::{resolve_ties, Location, TieMark};
use super::xml_direction::{clef, direction};
use super::{EventKind, MeasureState, NotatedEvent, ScoreAssembly, VoiceItem};
use anyhow::{bail, Context, Result};
use num_rational::Ratio;
use std::fmt::Write;

fn gcd(mut a: i64, mut b: i64) -> i64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.abs()
}
fn ticks(value: Ratio<i64>, divisions: i64) -> Result<i64> {
    let value = value * divisions;
    if !value.is_integer() {
        bail!("unsupported MusicXML duration");
    }
    Ok(value.to_integer())
}
fn meter_length(state: &MeasureState) -> Result<Ratio<i64>> {
    if state.time == "other" {
        return Ok(Ratio::from_integer(4));
    }
    let (a, b) = state
        .time
        .split_once('/')
        .context("invalid MusicXML meter")?;
    let a: i64 = a.parse()?;
    let b: i64 = b.parse()?;
    if a <= 0 || b <= 0 {
        bail!("invalid MusicXML meter");
    }
    Ok(Ratio::new(a.checked_mul(4).context("meter overflow")?, b))
}
fn move_cursor(xml: &mut String, value: i64) {
    if value > 0 {
        write!(xml, "<forward><duration>{value}</duration></forward>").unwrap();
    } else if value < 0 {
        write!(xml, "<backup><duration>{}</duration></backup>", -value).unwrap();
    }
}
type NoteNotations<'a> = (
    TieMark,
    &'a [(&'a str, usize)],
    Option<&'a Beams>,
    bool,
    i32,
);

fn note(
    xml: &mut String,
    event: &NotatedEvent,
    item: &VoiceItem,
    duration: i64,
    staff: usize,
    voice: usize,
    notations: NoteNotations<'_>,
) -> Result<()> {
    let (tie, slurs, beams, arpeggiate, octave_shift) = notations;
    xml.push_str("<note>");
    if event.grace != "none" {
        if event.grace == "unacc" {
            xml.push_str("<grace slash=\"yes\"/>");
        } else {
            xml.push_str("<grace/>");
        }
    }
    if event.chord {
        xml.push_str("<chord/>");
    }
    match event.kind {
        EventKind::Rest => xml.push_str("<rest/>"),
        EventKind::MeasureRest => xml.push_str("<rest measure=\"yes\"/>"),
        EventKind::Note => {
            let step = event.step.context("note missing pitch")?;
            let octave = event.octave.context("note missing octave")? + octave_shift;
            let alter = tie.alter.unwrap_or(event.alter);
            if !('A'..='G').contains(&step)
                || !(-1..=9).contains(&octave)
                || !(-2..=2).contains(&alter)
            {
                bail!("invalid MusicXML pitch");
            }
            if event.unpitched {
                write!(xml, "<unpitched><display-step>{step}</display-step><display-octave>{octave}</display-octave></unpitched>").unwrap();
            } else {
                write!(xml, "<pitch><step>{step}</step>").unwrap();
                if alter != 0 {
                    write!(xml, "<alter>{alter}</alter>").unwrap();
                }
                write!(xml, "<octave>{octave}</octave></pitch>").unwrap();
            }
        }
    }
    if event.grace == "none" {
        write!(xml, "<duration>{duration}</duration>").unwrap();
    }
    if tie.stop {
        xml.push_str("<tie type=\"stop\"/>");
    }
    if tie.start {
        xml.push_str("<tie type=\"start\"/>");
    }
    write!(xml, "<voice>{voice}</voice>").unwrap();
    if event.kind != EventKind::MeasureRest {
        let kind = match event.note_type.as_str() {
            "long" | "breve" | "whole" | "half" | "quarter" | "eighth" | "16th" | "32nd"
            | "64th" | "128th" => event.note_type.as_str(),
            "256" => "256th",
            "512" => "512th",
            _ => bail!("invalid MusicXML note type"),
        };
        write!(xml, "<type>{kind}</type>").unwrap();
        for _ in 0..event.dots {
            xml.push_str("<dot/>");
        }
        if let Some(accidental) = &event.accidental {
            if ![
                "sharp",
                "flat",
                "natural",
                "double-sharp",
                "flat-flat",
                "natural-sharp",
                "natural-flat",
            ]
            .contains(&accidental.as_str())
            {
                bail!("invalid MusicXML accidental");
            }
            write!(xml, "<accidental>{accidental}</accidental>").unwrap();
        }
        if event.tuplet != "none" && event.tuplet != "other" && event.grace == "none" {
            let (actual, normal) = event
                .tuplet
                .split_once('/')
                .context("invalid MusicXML tuplet")?;
            let actual: u8 = actual.parse()?;
            let normal: u8 = normal.parse()?;
            if actual == 0 || normal == 0 {
                bail!("invalid MusicXML tuplet");
            }
            write!(xml, "<time-modification><actual-notes>{actual}</actual-notes><normal-notes>{normal}</normal-notes></time-modification>").unwrap();
        }
        if let Some(stem) = event.stem.as_deref().or_else(|| beams.and_then(|b| b.stem)) {
            if stem != "up" && stem != "down" {
                bail!("invalid MusicXML stem");
            }
            write!(xml, "<stem>{stem}</stem>").unwrap();
        }
    }
    write!(xml, "<staff>{staff}</staff>").unwrap();
    if let Some(beams) = beams {
        for (number, value) in &beams.marks {
            write!(xml, "<beam number=\"{number}\">{value}</beam>").unwrap();
        }
    }
    let mut articulations = Vec::new();
    let mut techniques = Vec::new();
    let mut ornaments = Vec::new();
    let mut fermata = false;
    for mark in &event.marks {
        match mark.as_str() {
            "artic_stacc" => articulations.push("staccato"),
            "artic_acc" => articulations.push("accent"),
            "artic_ten" => articulations.push("tenuto"),
            "artic_marc" => articulations.push("strong-accent"),
            "artic_stacciss" => articulations.push("staccatissimo"),
            "artic_acc-soft" => articulations.push("soft-accent"),
            "breath" => articulations.push("breath-mark"),
            "caesura" => articulations.push("caesura"),
            "artic_upbow" => techniques.push("up-bow"),
            "artic_dnbow" => techniques.push("down-bow"),
            "artic_harm" => techniques.push("harmonic"),
            "artic_open" => techniques.push("open-string"),
            "artic_stop" => techniques.push("stopped"),
            "artic_snap" => techniques.push("snap-pizzicato"),
            "trill" => ornaments.push("trill-mark"),
            "mordent" => ornaments.push("mordent"),
            "fermata" => fermata = true,
            _ => bail!("invalid MusicXML notation mark"),
        }
    }
    if tie.start
        || tie.stop
        || !slurs.is_empty()
        || arpeggiate
        || item.tuplet_mark.is_some()
        || !articulations.is_empty()
        || !techniques.is_empty()
        || !ornaments.is_empty()
        || fermata
    {
        xml.push_str("<notations>");
        if tie.stop {
            xml.push_str("<tied type=\"stop\"/>");
        }
        if tie.start {
            xml.push_str("<tied type=\"start\"/>");
        }
        for (kind, number) in slurs {
            write!(xml, "<slur type=\"{kind}\" number=\"{number}\"/>").unwrap();
        }
        if arpeggiate {
            xml.push_str("<arpeggiate/>");
        }
        if let Some(mark) = item.tuplet_mark {
            if mark != "start" && mark != "stop" {
                bail!("invalid MusicXML tuplet mark");
            }
            write!(xml, "<tuplet type=\"{mark}\"/>").unwrap();
        }
        for (tag, values) in [
            ("ornaments", ornaments),
            ("articulations", articulations),
            ("technical", techniques),
        ] {
            if !values.is_empty() {
                write!(xml, "<{tag}>").unwrap();
                for value in values {
                    write!(xml, "<{value}/>").unwrap();
                }
                write!(xml, "</{tag}>").unwrap();
            }
        }
        if fermata {
            xml.push_str("<fermata/>");
        }
        xml.push_str("</notations>");
    }
    xml.push_str("</note>");
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/copisteria/musicxml.rs"]
mod tests;

/// Serialize an experimental score; some symbols and layout reconstruction
/// are incomplete and callers must disclose that the result needs review.
pub fn write_musicxml_draft(score: &ScoreAssembly) -> Result<String> {
    if score.parts.is_empty() {
        bail!("cannot write an empty Copisteria score");
    }
    let count = score.parts[0].measures.len();
    let has_endings = score
        .parts
        .iter()
        .flat_map(|p| &p.measures)
        .flat_map(|m| &m.staves)
        .flatten()
        .any(|s| !s.annotations.endings.is_empty());
    if has_endings && score.parts.iter().any(|p| p.measures.len() != count) {
        bail!("Copisteria cannot synchronize repeat endings across misaligned parts");
    }
    let mut endings: Vec<Option<(String, usize)>> = vec![None; count];
    let mut repeat_starts = vec![false; count];
    let mut repeat_ends = vec![false; count];
    if has_endings {
        for part in &score.parts {
            for (index, measure) in part.measures.iter().enumerate() {
                for staff in measure.staves.iter().flatten() {
                    let a = &staff.annotations;
                    repeat_starts[index] |= a.left_repeat;
                    repeat_ends[index] |= a.right_bar.as_deref() == Some("barLine_repeat_end");
                    if let Some(name) = a.endings.first() {
                        if a.endings.len() != 1 {
                            bail!("ambiguous repeat ending numbers");
                        }
                        let value = (
                            name.clone(),
                            a.ending_span.context("missing repeat ending extent")?,
                        );
                        if endings[index].as_ref().is_some_and(|other| *other != value) {
                            bail!("conflicting repeat endings between parts or staves");
                        }
                        endings[index] = Some(value);
                    }
                }
            }
        }
    }
    let ties = resolve_ties(score);
    let slurs = super::slurs::resolve_slurs(score, &ties)?;
    let beams = super::beams::resolve_beams(score);
    let arpeggios = super::arpeggios::resolve_arpeggios(score);
    let spanners = super::spanners::resolve_spanners(score);
    let mut divisions = 1i64;
    for part in &score.parts {
        for measure in &part.measures {
            for staff in measure.staves.iter().flatten() {
                if staff.annotations.multirest {
                    bail!("Copisteria cannot determine the number of measures in a multi-measure rest; use another recognition service");
                }
                if !staff.annotations.endings.is_empty() && staff.annotations.ending_span.is_none()
                {
                    bail!("Copisteria cannot determine the extent of a repeat ending; use another recognition service");
                }
                for denominator in staff
                    .voices
                    .items
                    .values()
                    .flatten()
                    .map(|v| *v.duration.denom())
                    .chain(std::iter::once(*meter_length(&staff.state)?.denom()))
                {
                    divisions = (divisions / gcd(divisions, denominator))
                        .checked_mul(denominator)
                        .context("MusicXML divisions overflow")?;
                    if divisions > 100_000 {
                        bail!("MusicXML divisions exceed limit");
                    }
                }
            }
        }
    }
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><score-partwise version=\"4.0\"><part-list>",
    );
    for i in 0..score.parts.len() {
        write!(
            xml,
            "<score-part id=\"P{}\"><part-name>Part {}</part-name></score-part>",
            i + 1,
            i + 1
        )
        .unwrap();
    }
    xml.push_str("</part-list>");
    for (part_index, part) in score.parts.iter().enumerate() {
        write!(xml, "<part id=\"P{}\">", part_index + 1).unwrap();
        let mut previous: Option<MeasureState> = None;
        let mut previous_clefs: Vec<Option<String>> = Vec::new();
        let mut ending_end: Option<(usize, String)> = None;
        for (measure_index, measure) in part.measures.iter().enumerate() {
            write!(xml, "<measure number=\"{}\">", measure_index + 1).unwrap();
            let reference = measure.staves.iter().flatten().next();
            if reference.is_none()
                && has_endings
                && (endings[measure_index].is_some()
                    || ending_end
                        .as_ref()
                        .is_some_and(|(end, _)| *end == measure_index)
                    || repeat_starts[measure_index]
                    || repeat_ends[measure_index])
            {
                bail!("repeat boundary is missing a staff in an aligned part");
            }
            if let Some(reference) = reference {
                xml.push_str("<attributes>");
                if measure_index == 0 {
                    write!(xml, "<divisions>{divisions}</divisions>").unwrap();
                }
                if previous
                    .as_ref()
                    .is_none_or(|p| p.key != reference.state.key)
                {
                    write!(xml, "<key><fifths>{}</fifths></key>", reference.state.key).unwrap();
                }
                let (beats, beat_type) = reference.state.time.split_once('/').unwrap_or(("4", "4"));
                let _: u32 = beats.parse()?;
                let _: u32 = beat_type.parse()?;
                if previous
                    .as_ref()
                    .is_none_or(|p| p.time != reference.state.time)
                {
                    write!(
                        xml,
                        "<time><beats>{beats}</beats><beat-type>{beat_type}</beat-type></time>"
                    )
                    .unwrap();
                }
                if measure_index == 0 && measure.staves.len() > 1 {
                    write!(xml, "<staves>{}</staves>", measure.staves.len()).unwrap();
                }
                previous_clefs.resize(measure.staves.len(), None);
                for (i, staff) in measure.staves.iter().enumerate() {
                    if let Some(staff) = staff {
                        if previous_clefs[i].as_deref() == Some(staff.state.clef.as_str()) {
                            continue;
                        }
                        let (sign, line, octave) = clef(&staff.state.clef);
                        write!(xml, "<clef number=\"{}\"><sign>{sign}</sign>", i + 1).unwrap();
                        if let Some(line) = line {
                            write!(xml, "<line>{line}</line>").unwrap();
                        }
                        if octave != 0 {
                            write!(xml, "<clef-octave-change>{octave}</clef-octave-change>")
                                .unwrap();
                        }
                        xml.push_str("</clef>");
                        previous_clefs[i] = Some(staff.state.clef.clone());
                    }
                }
                xml.push_str("</attributes>");
                previous = Some(reference.state.clone());
                let left_repeat = reference.annotations.left_repeat
                    || (has_endings && repeat_starts[measure_index]);
                let ending = if has_endings {
                    endings[measure_index].as_ref()
                } else {
                    None
                };
                if left_repeat || ending.is_some() {
                    xml.push_str("<barline location=\"left\">");
                    if left_repeat {
                        xml.push_str("<bar-style>heavy-light</bar-style>");
                    }
                    if let Some((ending, span)) = ending {
                        let span = *span;
                        if span == 0
                            || measure_index + span > part.measures.len()
                            || ending_end.is_some()
                        {
                            bail!("invalid or overlapping repeat ending");
                        }
                        ending_end = Some((measure_index + span - 1, ending.clone()));
                        if ending.is_empty()
                            || !ending
                                .chars()
                                .all(|c| c.is_ascii_digit() || c == ',' || c == '.')
                        {
                            bail!("invalid MusicXML ending");
                        }
                        write!(xml, "<ending number=\"{ending}\" type=\"start\"/>").unwrap();
                    }
                    if left_repeat {
                        xml.push_str("<repeat direction=\"forward\"/>");
                    }
                    xml.push_str("</barline>");
                }
            }
            let mut cursor = 0;
            for (staff_index, staff) in measure.staves.iter().enumerate() {
                let Some(staff) = staff else {
                    continue;
                };
                for (voice_index, (&voice, items)) in staff.voices.items.iter().enumerate() {
                    let voice_number = usize::from(voice) + 4 * staff_index;
                    let mut directions: Vec<_> = if voice_index == 0 {
                        staff.annotations.directions.iter().collect()
                    } else {
                        Vec::new()
                    };
                    directions.sort_by(|a, b| {
                        a.x.total_cmp(&b.x)
                            .then(a.kind.cmp(b.kind))
                            .then(a.value.cmp(&b.value))
                    });
                    let mut direction_index = 0;
                    if cursor != 0 {
                        move_cursor(&mut xml, -cursor);
                        cursor = 0;
                    }
                    for (item_index, item) in items.iter().enumerate() {
                        let position = item
                            .event
                            .and_then(|i| staff.events.get(i))
                            .map(|e| e.x)
                            .or_else(|| {
                                items[item_index + 1..].iter().find_map(|next| {
                                    next.event
                                        .and_then(|i| staff.events.get(i))
                                        .map(|e| e.x - 0.01)
                                })
                            });
                        let chord = item
                            .event
                            .and_then(|i| staff.events.get(i))
                            .is_some_and(|e| e.kind == EventKind::Note && e.chord);
                        if let Some(x) = position.filter(|_| !chord) {
                            while direction_index < directions.len()
                                && directions[direction_index].x <= x + 0.5 * staff.spacing
                            {
                                direction(&mut xml, directions[direction_index], staff_index + 1)?;
                                direction_index += 1;
                            }
                        }
                        let Some(index) = item.event else {
                            let amount = ticks(item.duration, divisions)?;
                            move_cursor(&mut xml, amount);
                            cursor += amount;
                            continue;
                        };
                        let event = staff.events.get(index).context("invalid voice event")?;
                        let location = Location(part_index, measure_index, staff_index, index);
                        let span = spanners.get(&location);
                        if let Some(span) = span {
                            for item in &span.before {
                                direction(&mut xml, item, staff_index + 1)?;
                            }
                        }
                        let duration = if event.kind == EventKind::MeasureRest {
                            ticks(meter_length(&staff.state)?, divisions)?
                        } else {
                            ticks(item.duration, divisions)?
                        };
                        note(
                            &mut xml,
                            event,
                            item,
                            duration,
                            staff_index + 1,
                            voice_number,
                            (
                                ties.get(&Location(part_index, measure_index, staff_index, index))
                                    .copied()
                                    .unwrap_or_default(),
                                slurs
                                    .get(&Location(part_index, measure_index, staff_index, index))
                                    .map(Vec::as_slice)
                                    .unwrap_or_default(),
                                beams.get(&Location(part_index, measure_index, staff_index, index)),
                                arpeggios.contains(&Location(
                                    part_index,
                                    measure_index,
                                    staff_index,
                                    index,
                                )),
                                span.map_or(0, |span| span.octave_shift),
                            ),
                        )?;
                        if let Some(span) = span {
                            for item in &span.after {
                                direction(&mut xml, item, staff_index + 1)?;
                            }
                        }
                        if !event.chord {
                            cursor += duration;
                        }
                    }
                    for d in &directions[direction_index..] {
                        direction(&mut xml, d, staff_index + 1)?;
                    }
                }
            }
            if let Some(reference) = reference {
                let annotations = &reference.annotations;
                let ending = ending_end
                    .as_ref()
                    .filter(|(end, _)| *end == measure_index)
                    .map(|(_, n)| n.clone());
                let repeat_end = annotations.right_bar.as_deref() == Some("barLine_repeat_end")
                    || (has_endings && repeat_ends[measure_index]);
                if annotations.right_bar.is_some() || ending.is_some() || repeat_end {
                    xml.push_str("<barline location=\"right\">");
                    if let Some(right) = &annotations.right_bar {
                        let style = match right.as_str() {
                            "barLine_double" => "light-light",
                            "barLine_final" | "barLine_repeat_end" => "light-heavy",
                            "barLine_dashed" => "dashed",
                            "barLine_dotted" => "dotted",
                            _ => bail!("invalid MusicXML bar line"),
                        };
                        write!(xml, "<bar-style>{style}</bar-style>").unwrap();
                    }
                    if let Some(ending) = ending {
                        write!(xml, "<ending number=\"{ending}\" type=\"stop\"/>").unwrap();
                        ending_end = None;
                    }
                    if repeat_end {
                        xml.push_str("<repeat direction=\"backward\"/>");
                    }
                    xml.push_str("</barline>");
                }
            }
            xml.push_str("</measure>");
        }
        xml.push_str("</part>");
    }
    xml.push_str("</score-partwise>");
    Ok(xml)
}
