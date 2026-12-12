use super::{PedalPart, PEDAL_TICKS_PER_QUARTER};
use crate::AppError;
use ossia_midi_notation::NotationInstrument;

pub(crate) fn set_playback_tempos(
    mut source: String,
    tempos: &[(u64, f64)],
) -> Result<String, AppError> {
    use std::fmt::Write;
    let clef = source
        .find("\\clef")
        .ok_or_else(|| AppError::unsupported("converted notation is missing its clef"))?;
    source.insert_str(
        clef,
        &format!("\\tempo 4 = {} ", (tempos[0].1.round() as u64).max(1)),
    );
    let score = source
        .rfind("\\score")
        .ok_or_else(|| AppError::unsupported("converted notation is missing its score"))?;
    let relative = source[score..]
        .find("<<")
        .ok_or_else(|| AppError::unsupported("converted notation is missing its score contents"))?;
    let at = score + relative + 2;
    let mut voice = String::from("\n    \\new Devnull {\n");
    for (index, &(tick, bpm)) in tempos.iter().enumerate() {
        let bpm = bpm.round() as u64;
        if bpm == 0 {
            return Err(AppError::invalid("notation tempo is too small"));
        }
        if index > 0 {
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
    fn names(instrument: NotationInstrument) -> (&'static str, &'static str) {
        match instrument {
            NotationInstrument::Piano => ("Piano", "acoustic grand"),
            NotationInstrument::Violin => ("Violin", "violin"),
            NotationInstrument::Cello => ("Cello", "cello"),
            NotationInstrument::Flute => ("Flute", "flute"),
            NotationInstrument::Piccolo => ("Piccolo", "piccolo"),
            NotationInstrument::Guitar(program) => (
                "Guitar",
                match program {
                    24 => "acoustic guitar (nylon)",
                    25 => "acoustic guitar (steel)",
                    26 => "electric guitar (jazz)",
                    27 => "electric guitar (clean)",
                    28 => "electric guitar (muted)",
                    29 => "overdriven guitar",
                    30 => "distorted guitar",
                    _ => "guitar harmonics",
                },
            ),
        }
    }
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
    if instruments.len() == 1 && pedal[0].events.is_empty() {
        if instruments[0] == NotationInstrument::Piano {
            return Ok(source);
        }
        let (_, name) = names(instruments[0]);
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
            for staff_index in 0..if instrument == NotationInstrument::Piano {
                2
            } else {
                1
            } {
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
                    names(instrument).1,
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
        let (label, midi_name) = names(instrument);
        let context = if instrument == NotationInstrument::Piano {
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
            if instrument == NotationInstrument::Piano {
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
