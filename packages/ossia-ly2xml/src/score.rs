use super::events::{Clef, Event, Fraction, Id, Key, Metadata, Notation, Pitch, Tick};
use super::harmony::{build_harmonies, Harmonies};
use super::measures::{apply_repeats, measure_grid, split_notes, Measure};
use super::notes::{attach_lyrics, build_voice, Voice};
use super::{invalid_events, unsupported, Result};
use crate::directions::{directions, Direction, Layout, Octaves};
use crate::Check;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Score {
    pub warnings: Vec<ossia_types::MusicXmlDiagnostic>,
    pub layout: Layout,
    pub metadata: Metadata,
    pub lead_in_ms: u32,
    pub divisions: Tick,
    pub meters: BTreeMap<Tick, super::events::TimeSignature>,
    pub measures: Vec<Measure>,
    pub parts: Vec<Part>,
    pub tempo: BTreeMap<Tick, Tempo>,
}

pub(super) struct Tempo {
    pub text: String,
    pub metronome: Option<Metronome>,
}

#[derive(serde::Deserialize)]
pub(super) struct Metronome(
    pub i8,
    pub u8,
    pub String,
    #[serde(default)] pub Option<Fraction>,
);

pub(super) struct Part {
    pub name: String,
    pub midi_program: Option<u8>,
    pub staves: Vec<Staff>,
    pub harmonies: Harmonies,
}

#[derive(Default)]
pub(super) struct Staff {
    pub drum_lines: Option<u8>,
    pub octaves: Octaves,
    pub tablature: BTreeMap<Tick, Vec<Pitch>>,
    pub clefs: BTreeMap<Tick, Clef>,
    pub keys: BTreeMap<Tick, Key>,
    pub time_signature_visibility: BTreeMap<Tick, bool>,
    pub time_signature_symbols: BTreeMap<Tick, String>,
    pub transpositions: BTreeMap<Tick, (i64, i64)>,
    pub voices: Vec<Voice>,
    pub directions: Vec<(Tick, Option<usize>, usize, Direction)>,
}

impl Score {
    pub fn build(
        notation: Notation,
        source: &str,
        check: &Check<'_>,
        omit_unpaired_slurs: bool,
    ) -> Result<Self> {
        let Notation {
            metadata,
            contexts,
            mut events,
            scale,
        } = notation;
        crate::marks::resolve_spacer_ornaments(&contexts, &mut events)?;
        let at_end = events
            .iter()
            .filter(|e| e.kind == "end")
            .collect::<Vec<_>>();
        let [end] = at_end.as_slice() else {
            return Err(unsupported(
                source,
                &[],
                "a score without one complete layout translation",
            ));
        };
        let score_id = end.id;
        let mut meters = BTreeMap::new();
        let mut measures = measure_grid(&events, end.time, scale, source, check, &mut meters)?;
        if measures.is_empty() {
            return Err(unsupported(source, &[], "an empty score"));
        }
        apply_repeats(&mut measures, &events, source)?;

        let mut streams = BTreeMap::<Id, Vec<&Event>>::new();
        for event in &events {
            streams.entry(event.id).or_default().push(event);
        }
        let names = |id| -> Result<String> {
            streams
                .get(&id)
                .into_iter()
                .flatten()
                .find(|event| event.kind == "name")
                .map_or(Ok(String::new()), |event| {
                    let (name,): (String,) = event.fields()?;
                    Ok(name)
                })
        };

        let mut warnings = crate::Warnings::new(source);
        let layout = Layout::read(&events, &measures, &mut warnings)?;
        let mut voices = BTreeMap::new();
        let mut lyrics = BTreeMap::new();
        let mut timed_lines = Vec::new();
        for context in contexts.values() {
            check()?;
            let context_events = streams.get(&context.id).map(Vec::as_slice).unwrap_or(&[]);
            match context.kind.as_str() {
                "Voice" | "TabVoice" | "DrumVoice" => {
                    voices.insert(
                        context.id,
                        build_voice(
                            context_events,
                            scale,
                            source,
                            context.kind == "TabVoice",
                            omit_unpaired_slurs,
                            &mut warnings,
                        )?,
                    );
                }
                "Lyrics" if context_events.iter().any(|e| e.kind == "dynamic") => {
                    timed_lines.push((context.parent, context_events));
                }
                "Lyrics" => {
                    lyrics.insert(context.id, context_events.to_vec());
                }
                // Devnull carries playback skips. The Score listener collects its tempo changes.
                "Devnull" | "Score" | "Staff" | "TabStaff" | "DrumStaff" | "PianoStaff"
                | "GrandStaff" | "StaffGroup" | "ChoirStaff" | "Dynamics" | "NullVoice"
                | "ChordNames" | "FretBoards" => {}
                kind => return Err(unsupported(source, &[], format_args!("the {kind} context"))),
            }
        }

        let mut groups = BTreeMap::<Id, Vec<Id>>::new();
        for staff in contexts
            .values()
            .filter(|c| matches!(c.kind.as_str(), "Staff" | "TabStaff" | "DrumStaff"))
        {
            let parent = contexts.get(&staff.parent).ok_or_else(invalid_events)?;
            let key = if staff.kind != "DrumStaff"
                && matches!(parent.kind.as_str(), "PianoStaff" | "GrandStaff")
            {
                parent.id
            } else {
                staff.id
            };
            groups.entry(key).or_default().push(staff.id);
        }
        if groups.is_empty() {
            return Err(unsupported(
                source,
                &[],
                "a score without a supported staff",
            ));
        }

        attach_lyrics(lyrics, &mut voices, source)?;
        let mut timed_marks = BTreeMap::<Id, Vec<_>>::new();
        for (parent, line) in timed_lines {
            let group = if groups.contains_key(&parent) {
                parent
            } else if parent == score_id && groups.len() == 1 {
                *groups.keys().next().unwrap()
            } else {
                return Err(line[0].fail(source, "dynamics without an identifiable part"));
            };
            timed_marks.entry(group).or_default().extend(
                crate::directions::timed_lyrics(line, source)?
                    .into_iter()
                    .map(|(time, direction)| (time, 1, direction)),
            );
        }

        let mut harmonies = build_harmonies(&contexts, &streams, &groups, end.time, source, check)?;

        let mut parts = Vec::new();
        let mut has_notation = false;
        for (group, staff_ids) in groups {
            let mut staves = Vec::new();
            let mut programs = BTreeSet::new();
            let is_piano = contexts[&group].kind == "PianoStaff";
            let name = names(group)?;
            let name = if name.trim().is_empty() {
                if is_piano {
                    "Piano".into()
                } else if contexts[&group].kind == "DrumStaff" {
                    "Drums".into()
                } else {
                    let label = &contexts[&group].name;
                    if label.is_empty() || label.starts_with('\\') {
                        format!("Part {}", parts.len() + 1)
                    } else {
                        label.clone()
                    }
                }
            } else {
                name
            };
            for (staff_index, &staff_id) in staff_ids.iter().enumerate() {
                let mut staff = Staff {
                    octaves: Octaves::read(
                        streams.get(&staff_id).map_or(&[], Vec::as_slice),
                        end.time,
                        source,
                    )?,
                    ..Default::default()
                };
                for event in streams.get(&staff_id).into_iter().flatten() {
                    match event.kind.as_str() {
                        "drum-lines" => {
                            let (lines,): (u8,) = event.fields()?;
                            if !(1..=5).contains(&lines) || contexts[&staff_id].kind != "DrumStaff"
                            {
                                return Err(invalid_events());
                            }
                            staff.drum_lines = Some(lines);
                        }
                        "clef" => {
                            let clef: Clef = event.fields()?;
                            if contexts[&staff_id].kind == "DrumStaff"
                                && (clef.0 != "clefs.percussion" || clef.1 != 0 || clef.2 != 0)
                            {
                                return Err(event.fail(source, "a nonstandard drum clef"));
                            }
                            if contexts[&staff_id].kind != "DrumStaff"
                                && clef.0 == "clefs.percussion"
                            {
                                return Err(
                                    event.fail(source, "a percussion clef without a drum staff")
                                );
                            }
                            staff.clefs.insert(event.time, clef);
                        }
                        "key" => {
                            let key: Key = event.fields()?;
                            if key_signature(&key).is_none() {
                                return Err(event.fail(source, "a nonstandard key signature"));
                            }
                            staff.keys.insert(event.time, key);
                        }
                        "time-signature-visible" => {
                            #[derive(serde::Deserialize)]
                            struct RawTimeSig(bool, #[serde(default)] String);
                            let RawTimeSig(visible, symbol) = event.fields()?;
                            staff.time_signature_visibility.insert(event.time, visible);
                            if matches!(symbol.as_str(), "common" | "cut") {
                                staff.time_signature_symbols.insert(event.time, symbol);
                            }
                        }
                        "transpose" => {
                            let (diatonic, chromatic): (i64, Fraction) = event.fields()?;
                            let chromatic = chromatic.integer().ok_or_else(|| {
                                event.fail(source, "a microtonal instrument transposition")
                            })?;
                            staff
                                .transpositions
                                .insert(event.time, (diatonic, chromatic));
                        }
                        "tab-tuning" => {
                            let (tuning,): (Vec<Pitch>,) = event.fields()?;
                            if tuning.is_empty()
                                || tuning.len() > u8::MAX as usize
                                || tuning
                                    .iter()
                                    .any(|p| p.chromatic().is_none() || !(0..=9).contains(&p.1))
                            {
                                return Err(event.fail(source, "this tablature tuning"));
                            }
                            staff.tablature.insert(event.time, tuning);
                        }
                        _ => {}
                    }
                }
                if contexts[&staff_id].kind == "TabStaff" && !staff.tablature.contains_key(&0) {
                    return Err(unsupported(
                        source,
                        &[],
                        "a tablature staff without initial tuning",
                    ));
                }
                let mut detached_directions = Vec::new();
                for context in contexts.values().filter(|c| c.parent == staff_id) {
                    if let Some(mut voice) = voices.remove(&context.id) {
                        let context_events =
                            streams.get(&context.id).map(Vec::as_slice).unwrap_or(&[]);
                        // Missing or unknown settings count too. Every sounding
                        // voice in every staff of the part must agree.
                        for event in context_events
                            .iter()
                            .filter(|e| e.kind == "midi-instrument")
                        {
                            let (name,): (String,) = event.fields()?;
                            programs.insert(ossia_types::gm_program_by_name(&name));
                        }
                        for event in context_events.iter().filter(|e| e.kind == "voice-staff") {
                            let (target,): (Id,) = event.fields()?;
                            let index = staff_ids
                                .iter()
                                .position(|&staff| staff == target)
                                .ok_or_else(|| {
                                    event.fail(source, "cross-staff voice changes between parts")
                                })?;
                            voice
                                .staff_changes
                                .insert((event.time, event.grace), index + 1);
                        }
                        let voice_directions = directions(context_events, end.time, &mut warnings)?;
                        let has_written = !voice.notes.is_empty()
                            || !voice.graces.is_empty()
                            || !voice.after_graces.is_empty();
                        if has_written {
                            let number = staff.voices.len() + 1;
                            staff.directions.extend(voice_directions.into_iter().map(
                                |(time, direction)| {
                                    (
                                        time,
                                        Some(number),
                                        voice.staff_at(time, 0, staff_index + 1),
                                        direction,
                                    )
                                },
                            ));
                            split_notes(scale, &measures, &mut voice, source, context_events)?;
                            voice.attach_breaths(context_events, &mut warnings);
                            crate::marks::trill_lines(&mut voice, context_events, &mut warnings)?;
                            has_notation |= !voice.notes.is_empty();
                            staff.voices.push(voice);
                        } else if !voice_directions.is_empty() {
                            detached_directions.push(
                                voice_directions
                                    .into_iter()
                                    .map(|(time, direction)| {
                                        (time, voice.staff_at(time, 0, staff_index + 1), direction)
                                    })
                                    .collect::<Vec<_>>(),
                            );
                        }
                    }
                }
                for group_directions in detached_directions {
                    attach_detached_directions(
                        &mut staff.directions,
                        &staff.voices,
                        &measures,
                        group_directions,
                    );
                }
                staves.push(staff);
            }

            if let Some(marks) = timed_marks.remove(&group) {
                let first = &mut staves[0];
                attach_detached_directions(&mut first.directions, &first.voices, &measures, marks);
            }

            // A separate Dynamics context belongs to the first staff in its group.
            for ctx in contexts
                .values()
                .filter(|c| c.parent == group && c.kind == "Dynamics")
            {
                let group_directions = directions(
                    streams.get(&ctx.id).map(Vec::as_slice).unwrap_or(&[]),
                    end.time,
                    &mut warnings,
                )?
                .into_iter()
                .map(|(time, direction)| (time, 1, direction))
                .collect();
                let first = &mut staves[0];
                attach_detached_directions(
                    &mut first.directions,
                    &first.voices,
                    &measures,
                    group_directions,
                );
            }
            parts.push(Part {
                name,
                midi_program: if programs.len() == 1 {
                    programs.pop_first().flatten()
                } else {
                    None
                },
                staves,
                harmonies: harmonies.remove(&group).unwrap_or_default(),
            });
        }
        if !voices.is_empty() {
            return Err(unsupported(
                source,
                &[],
                "a voice without a supported staff",
            ));
        }
        if !has_notation {
            return Err(unsupported(source, &[], "a score without notes or rests"));
        }

        let tempo = events
            .iter()
            .filter(|e| e.kind == "tempo")
            .map(|event| {
                let (text, beats): (String, Vec<Metronome>) = event.fields()?;
                if event.id != score_id {
                    return Err(invalid_events());
                }
                let mut beats = beats.into_iter();
                let metronome = beats.next();
                if beats.next().is_some()
                    || metronome.as_ref().is_some_and(|beat| {
                        beat.1 > 8
                            || beat.2.is_empty()
                            || beat.3.is_some_and(|rate| rate.0 <= 0 || rate.1 <= 0)
                    })
                {
                    return Err(event.fail(source, "this metronome marking"));
                }
                Ok((event.time, Tempo { text, metronome }))
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            layout,
            warnings: warnings.items,
            metadata,
            lead_in_ms: ossia_score::playback_lead_in_ms(source),
            divisions: scale / 4,
            meters,
            measures,
            parts,
            tempo,
        })
    }
}

fn active_voice_at(voices: &[Voice], measures: &[Measure], time: Tick) -> Option<usize> {
    if voices.is_empty() {
        return None;
    }
    let bar = measures
        .get(measures.partition_point(|m| m.to <= time))
        .or_else(|| measures.last());
    if let Some(bar) = bar {
        if let Some(index) = voices
            .iter()
            .position(|voice| voice.notes.range(bar.from..bar.to).next().is_some())
        {
            return Some(index + 1);
        }
    }
    Some(1)
}

fn attach_detached_directions(
    target: &mut Vec<(Tick, Option<usize>, usize, Direction)>,
    voices: &[Voice],
    measures: &[Measure],
    detached: Vec<(Tick, usize, Direction)>,
) {
    let mut open_wedge = None;
    for (time, staff, direction) in detached {
        let voice = match direction {
            Direction::Wedge("stop") => open_wedge
                .take()
                .unwrap_or_else(|| active_voice_at(voices, measures, time)),
            Direction::Wedge(_) => {
                let chosen = active_voice_at(voices, measures, time);
                open_wedge = Some(chosen);
                chosen
            }
            _ => active_voice_at(voices, measures, time),
        };
        target.push((time, voice, staff, direction));
    }
}

pub(super) fn key_signature((tonic, entries): &Key) -> Option<(i64, &'static str)> {
    let mut accidentals = [0; 7];
    for &(step, alteration) in entries {
        *accidentals.get_mut(step as usize)? = alteration.integer()?;
    }
    let fifths = accidentals.iter().sum::<i64>();
    let order = if fifths < 0 {
        [6, 2, 5, 1, 4, 0, 3]
    } else {
        [3, 0, 4, 1, 5, 2, 6]
    };
    for (i, degree) in order.into_iter().enumerate() {
        let expected = if (i as u64) < fifths.unsigned_abs() {
            fifths.signum()
        } else {
            0
        };
        if accidentals[degree] != expected {
            return None;
        }
    }
    let root = (fifths * 7).rem_euclid(12);
    let offset = (tonic.chromatic()? - root).rem_euclid(12);
    let mode = match offset {
        0 => "major",
        2 => "dorian",
        4 => "phrygian",
        5 => "lydian",
        7 => "mixolydian",
        9 => "minor",
        11 => "locrian",
        _ => return None,
    };
    Some((fifths, mode))
}
