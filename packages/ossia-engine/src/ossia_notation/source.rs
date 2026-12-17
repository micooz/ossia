use super::{PedalPart, PEDAL_TICKS_PER_QUARTER};
use crate::AppError;
use ossia_types::{NotationInstrument, NotationStaff};

pub(crate) fn set_playback_tempos(
    mut source: String,
    tempos: &[(u64, f64)],
    lead_in_ms: u32,
) -> Result<String, AppError> {
    use std::fmt::Write;
    let clef = source.find("\\clef");
    if let Some(clef) = clef {
        source.insert_str(
            clef,
            &format!("\\tempo 4 = {} ", (tempos[0].1.round() as u64).max(1)),
        );
    } else if !source.contains("DrumStaff") {
        return Err(AppError::unsupported(
            "converted notation is missing its clef",
        ));
    }
    let score = source
        .rfind("\\score")
        .ok_or_else(|| AppError::unsupported("converted notation is missing its score"))?;
    let relative = source[score..]
        .find("<<")
        .ok_or_else(|| AppError::unsupported("converted notation is missing its score contents"))?;
    let at = score + relative + 2;
    let mut voice = String::from("\n    \\new Devnull {\n");
    if lead_in_ms > 0 {
        // At LilyPond's initial 60 BPM a grace quarter takes 9/40 s.
        // Devnull delays MIDI without inserting a printed rest or bar.
        writeln!(voice, "      \\grace {{ s4*{lead_in_ms}/225 }}").unwrap();
    }
    for (index, &(tick, bpm)) in tempos.iter().enumerate() {
        let bpm = bpm.round() as u64;
        if bpm == 0 {
            return Err(AppError::invalid("notation tempo is too small"));
        }
        if index == 0 && clef.is_none() {
            // A DrumStaff can use its implicit percussion clef.
            writeln!(voice, "      \\tempo 4 = {bpm}").unwrap();
        } else if index > 0 {
            writeln!(
                voice,
                "      \\once \\omit Score.MetronomeMark \\tempo 4 = {bpm}"
            )
            .unwrap();
        }
        if let Some((next, _)) = tempos.get(index + 1) {
            writeln!(voice, "      s1*{}/1920", next - tick).unwrap();
        } else {
            voice.push_str("      s1*1/1920\n");
        }
    }
    voice.push_str("    }\n");
    let mut result = source;
    result.insert_str(at, &voice);
    Ok(result)
}

pub(crate) fn set_instruments_and_pedal(
    mut source: String,
    instruments: &[NotationInstrument],
    pedal: &[PedalPart],
) -> Result<String, AppError> {
    fn pedal_voice(events: &[(u64, bool)], hidden: bool) -> Result<String, AppError> {
        use std::fmt::Write;
        let mut voice = String::from("\n      \\new Voice { ");
        if hidden {
            voice.push_str("\\omit Staff.SustainPedal \\omit Staff.PianoPedalBracket ");
        }
        let mut previous = 0;
        for &(tick, down) in events {
            if tick < previous {
                return Err(AppError::invalid("pedal events are not ordered"));
            }
            if tick > previous {
                write!(voice, "s4*{}/{PEDAL_TICKS_PER_QUARTER} ", tick - previous).unwrap();
            }
            voice.push_str(if down {
                "<>\\sustainOn "
            } else {
                "<>\\sustainOff "
            });
            previous = tick;
        }
        voice.push_str("}\n");
        Ok(voice)
    }
    if instruments.len() != pedal.len() {
        return Err(AppError::invalid("instrument and pedal part counts differ"));
    }
    if instruments.contains(&NotationInstrument::Drums) && !source.contains("DrumStaff") {
        return Err(AppError::unsupported(
            "converted drum part is missing its DrumStaff",
        ));
    }
    if instruments.len() == 1 && pedal[0].events.is_empty() {
        if matches!(
            instruments[0],
            NotationInstrument::Piano | NotationInstrument::Drums
        ) {
            return Ok(source);
        }
        let name = instruments[0].midi_instrument()?;
        if !source.contains("\\clef") {
            return Err(AppError::unsupported(
                "converted melody is missing its clef",
            ));
        }
        return Ok(source.replacen(
            "\\clef",
            &format!("\\set Staff.midiInstrument = \"{name}\" \\clef"),
            1,
        ));
    }
    let mut cursor = source
        .rfind("\\score")
        .ok_or_else(|| AppError::unsupported("converted notation is missing its score"))?;
    if !source[cursor..].contains(".instrumentName") {
        let staff = regex::Regex::new(
            r#"\\new\s+Staff\s*=\s*(?:"[^"]+"|[A-Za-z][A-Za-z0-9_-]*)\s*(?:\\with\s*\{[^{}]*\}\s*)?\{"#,
        )
        .unwrap();
        let tokens = ossia_score::tokenize(&source);
        let mut settings = Vec::new();
        for (&instrument, part_pedal) in instruments.iter().zip(pedal) {
            if instrument.staff() == NotationStaff::Percussion {
                continue;
            }
            for staff_index in 0..instrument.staff_count() {
                let found = staff.find_at(&source, cursor).ok_or_else(|| {
                    AppError::unsupported("converted notation has no identifiable staff")
                })?;
                // Each measure can have its own << ... >>. The pedal must
                // run in parallel with the entire sequential staff body.
                let start = found.end() - 1;
                let first = tokens.partition_point(|token| token.byte_start < start);
                let mut depth = 0;
                let end = tokens[first..]
                    .iter()
                    .find_map(|token| {
                        match token.raw.as_str() {
                            "{" => depth += 1,
                            "}" => depth -= 1,
                            _ => return None,
                        }
                        (depth == 0).then_some(token.byte_end)
                    })
                    .ok_or_else(|| AppError::unsupported("converted staff has no closing brace"))?;
                let insertion = format!(
                    "\n      \\new Voice {{ \\set Staff.midiInstrument = \"{}\" }}{}",
                    instrument.midi_instrument()?,
                    if part_pedal.staves[staff_index] && !part_pedal.events.is_empty() {
                        pedal_voice(&part_pedal.events, staff_index > 0 && part_pedal.staves[0])?
                    } else {
                        String::new()
                    }
                );
                settings.push((start, end, insertion));
                cursor = end;
            }
        }
        for (start, end, insertion) in settings.into_iter().rev() {
            source.insert_str(end, " >>");
            source.insert_str(start, &format!("<<{insertion} "));
        }
        return Ok(source);
    }
    for (&instrument, part_pedal) in instruments.iter().zip(pedal) {
        if instrument.staff() == NotationStaff::Percussion {
            continue;
        }
        let label = instrument.name()?;
        let midi_name = instrument.midi_instrument()?;
        let context = if instrument.staff() == NotationStaff::Grand {
            "PianoStaff"
        } else {
            "Staff"
        };
        let marker = format!("\\set {context}.instrumentName = \"{label}\"");
        let pos = source[cursor..]
            .find(&marker)
            .map(|pos| pos + cursor + marker.len())
            .ok_or_else(|| {
                AppError::unsupported(
                    "converted multi-instrument notation has no identifiable staff",
                )
            })?;
        let setting = format!("\n      \\set {context}.midiInstrument = \"{midi_name}\"");
        source.insert_str(pos, &setting);
        cursor = pos + setting.len();
        if !part_pedal.events.is_empty() {
            if instrument.staff() == NotationStaff::Grand {
                for staff_index in 0..2 {
                    if !part_pedal.staves[staff_index] {
                        continue;
                    }
                    let marker = format!("\\context Staff = \"{}\" <<", staff_index + 1);
                    let at = source[cursor..]
                        .find(&marker)
                        .map(|index| cursor + index + marker.len())
                        .ok_or_else(|| {
                            AppError::unsupported(
                                "converted piano notation has no identifiable staff",
                            )
                        })?;
                    let voice =
                        pedal_voice(&part_pedal.events, staff_index > 0 && part_pedal.staves[0])?;
                    source.insert_str(at, &voice);
                    cursor = at + voice.len();
                }
            } else {
                let voice = pedal_voice(&part_pedal.events, false)?;
                source.insert_str(cursor, &voice);
                cursor += voice.len();
            }
        }
    }
    Ok(source)
}

#[cfg(test)]
#[path = "../../tests/ossia_notation/source.rs"]
mod tests;
