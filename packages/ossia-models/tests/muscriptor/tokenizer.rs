use super::*;

#[test]
fn vocab_ranges() {
    assert_eq!(decode_token(0), Some(Event::Pad));
    assert_eq!(decode_token(EOS_ID), Some(Event::Eos));
    assert_eq!(decode_token(2), Some(Event::Unk));
    assert_eq!(decode_token(3), Some(Event::Shift(0)));
    assert_eq!(
        decode_token(3 + MAX_SHIFT_STEPS - 1),
        Some(Event::Shift(1000))
    );
    assert_eq!(decode_token(1004), Some(Event::Pitch(0)));
    assert_eq!(decode_token(1131), Some(Event::Pitch(127)));
    assert_eq!(decode_token(1132), Some(Event::Velocity(0)));
    assert_eq!(decode_token(1133), Some(Event::Velocity(1)));
    assert_eq!(decode_token(1134), Some(Event::Tie));
    assert_eq!(decode_token(1135), Some(Event::Program(0)));
    assert_eq!(decode_token(1264), Some(Event::Program(129)));
    assert_eq!(decode_token(1265), Some(Event::Drum(0)));
    assert_eq!(decode_token(1392), Some(Event::Drum(127)));
    assert_eq!(decode_token(VOCAB_SIZE as u32), None);
}

fn token(event: Event) -> u32 {
    (0..VOCAB_SIZE as u32)
        .find(|&t| decode_token(t) == Some(event))
        .unwrap()
}

#[test]
fn instrument_group_round_trip() {
    for (name, _) in GROUP_NAMES.iter() {
        let program = program_for_instrument(name).unwrap();
        assert_eq!(instrument_for_program(program), *name, "{name}");
    }
    assert_eq!(instrument_for_program(DRUM_PROGRAM), "drums");
    assert_eq!(instrument_for_program(96), "program_96");
    assert_eq!(program_for_instrument("program_97"), Some(97));
    assert_eq!(instrument_class_ids(&["ACOUSTIC_PIANO"]), Ok(vec![0]));
    assert_eq!(instrument_class_ids(&["timp"]), Ok(vec![14]));
    assert!(instrument_class_ids(&["piano"]).is_err()); // ambiguous
    assert!(instrument_class_ids(&["theremin"]).is_err());
}

/// A well-formed chunk: empty tie prologue, one note opened and closed.
#[test]
fn decode_simple_note() {
    let mut decoder = TokenDecoder::new(100);
    let mut out = Vec::new();
    decoder.start_chunk(0.0, Some(5.0), &mut out);
    for t in [
        token(Event::Tie),
        token(Event::Shift(50)),
        token(Event::Program(0)),
        token(Event::Velocity(1)),
        token(Event::Pitch(60)),
        token(Event::Shift(150)),
        token(Event::Velocity(0)),
        token(Event::Pitch(60)),
    ] {
        decoder.push(t, &mut out);
    }
    decoder.finish(&mut out);
    assert_eq!(
        out,
        vec![
            NoteEvent::Start(NoteStart {
                pitch: 60,
                start_time: 0.5,
                index: 0,
                instrument: "acoustic_piano".to_string(),
            }),
            NoteEvent::End {
                end_time: 1.5,
                start_index: 0,
            },
        ]
    );
}

#[test]
fn conditioned_instrument_is_used_when_model_omits_program() {
    let mut decoder = TokenDecoder::new(100).with_default_program(Some(0));
    let mut events = Vec::new();
    decoder.start_chunk(0.0, None, &mut events);
    for event in [
        Event::Tie,
        Event::Shift(149),
        Event::Velocity(1),
        Event::Pitch(60),
        Event::Shift(176),
        Event::Velocity(0),
        Event::Pitch(60),
    ] {
        decoder.push(token(event), &mut events);
    }
    let notes = events_to_notes(&events);
    assert_eq!(notes.len(), 1);
    assert_eq!(
        (notes[0].pitch, notes[0].onset, notes[0].offset),
        (60, 1.49, 1.76)
    );
}

#[test]
fn unlabelled_notes_use_a_unique_later_program() {
    let mut decoder = TokenDecoder::new(100);
    let mut events = Vec::new();
    decoder.start_chunk(0.0, Some(5.0), &mut events);
    for event in [
        Event::Tie,
        Event::Shift(100),
        Event::Velocity(1),
        Event::Pitch(60),
        Event::Shift(150),
        Event::Velocity(0),
        Event::Pitch(60),
    ] {
        decoder.push(token(event), &mut events);
    }
    decoder.start_chunk(5.0, None, &mut events);
    for event in [Event::Program(40), Event::Tie] {
        decoder.push(token(event), &mut events);
    }
    decoder.finish(&mut events);
    assert_eq!(decoder.resolve_instruments(&mut events).unwrap(), 0);
    let notes = events_to_notes(&events);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].program, 40);
}

#[test]
fn drum_program_does_not_make_the_only_melodic_program_ambiguous() {
    let mut decoder = TokenDecoder::new(100);
    let mut events = Vec::new();
    decoder.start_chunk(0.0, None, &mut events);
    for event in [
        Event::Tie,
        Event::Velocity(1),
        Event::Pitch(74),
        Event::Program(DRUM_PROGRAM),
        Event::Pitch(36),
        Event::Program(40),
        Event::Pitch(65),
    ] {
        decoder.push(token(event), &mut events);
    }
    let (notes, omitted) = super::super::decoded_notes(decoder, events, 5.).unwrap();
    assert_eq!(omitted, 0);
    assert_eq!(
        notes
            .iter()
            .map(|n| (n.program, n.pitch))
            .collect::<Vec<_>>(),
        [(40, 65), (40, 74), (DRUM_PROGRAM, 36)]
    );
}

#[test]
fn out_of_range_program_cannot_identify_a_part() {
    let mut decoder = TokenDecoder::new(100);
    let mut events = Vec::new();
    decoder.start_chunk(0.0, None, &mut events);
    for event in [
        Event::Tie,
        Event::Program(129),
        Event::Velocity(1),
        Event::Pitch(60),
    ] {
        decoder.push(token(event), &mut events);
    }
    assert!(super::super::decoded_notes(decoder, events, 5.).is_err());
}

#[test]
fn unknown_instrument_with_no_unique_program_fails() {
    let mut decoder = TokenDecoder::new(100);
    let mut events = Vec::new();
    decoder.start_chunk(0.0, None, &mut events);
    for event in [
        Event::Tie,
        Event::Velocity(1),
        Event::Pitch(60),
        Event::Shift(20),
        Event::Velocity(0),
        Event::Pitch(60),
        Event::Program(0),
        Event::Program(40),
    ] {
        decoder.push(token(event), &mut events);
    }
    decoder.finish(&mut events);
    assert!(decoder.resolve_instruments(&mut events).is_err());
}

#[test]
fn recovers_new_tied_notes_after_empty_chunk() {
    let mut decoder = TokenDecoder::new(100);
    let mut events = Vec::new();
    decoder.start_chunk(0.0, Some(5.0), &mut events);
    decoder.push(token(Event::Tie), &mut events);
    decoder.start_chunk(5.0, None, &mut events);
    for event in [
        Event::Program(0),
        Event::Pitch(60),
        Event::Tie,
        Event::Shift(50),
        Event::Velocity(0),
        Event::Pitch(60),
    ] {
        decoder.push(token(event), &mut events);
    }
    let notes = events_to_notes(&events);
    assert_eq!(notes.len(), 1);
    assert_eq!(
        (notes[0].pitch, notes[0].onset, notes[0].offset),
        (60, 5.0, 5.5)
    );
}

#[test]
fn unlabelled_sustained_note_matches_program_at_next_boundary() {
    let mut decoder = TokenDecoder::new(100);
    let mut events = Vec::new();
    decoder.start_chunk(0.0, Some(5.0), &mut events);
    for event in [
        Event::Tie,
        Event::Shift(450),
        Event::Velocity(1),
        Event::Pitch(60),
    ] {
        decoder.push(token(event), &mut events);
    }
    decoder.start_chunk(5.0, None, &mut events);
    assert!(decoder.tie_prelude().is_empty());
    for event in [
        Event::Program(0),
        Event::Pitch(60),
        Event::Tie,
        Event::Shift(50),
        Event::Velocity(0),
        Event::Pitch(60),
    ] {
        decoder.push(token(event), &mut events);
    }
    decoder.finish(&mut events);
    decoder.resolve_instruments(&mut events).unwrap();
    let notes = events_to_notes(&events);
    assert_eq!(notes.len(), 1);
    assert_eq!(
        (notes[0].pitch, notes[0].onset, notes[0].offset),
        (60, 4.5, 5.5)
    );
}

#[test]
fn unlabelled_notes_without_any_program_report_an_error() {
    let mut decoder = TokenDecoder::new(100);
    let mut events = Vec::new();
    decoder.start_chunk(0.0, None, &mut events);
    for event in [Event::Tie, Event::Velocity(1), Event::Pitch(60)] {
        decoder.push(token(event), &mut events);
    }
    decoder.finish(&mut events);
    assert!(decoder.resolve_instruments(&mut events).is_err());
}

#[test]
fn first_chunk_prologue_preserves_notes_already_sounding() {
    let mut decoder = TokenDecoder::new(100);
    let mut events = Vec::new();
    decoder.start_chunk(0.0, Some(5.0), &mut events);
    for event in [
        Event::Program(0),
        Event::Pitch(45),
        Event::Pitch(48),
        Event::Tie,
        Event::Shift(45),
        Event::Velocity(0),
        Event::Pitch(45),
        Event::Pitch(48),
    ] {
        decoder.push(token(event), &mut events);
    }
    decoder.finish(&mut events);
    let notes = events_to_notes(&events);
    assert_eq!(notes.len(), 2);
    assert_eq!(
        (notes[0].pitch, notes[0].onset, notes[0].offset),
        (45, 0.0, 0.45)
    );
    assert_eq!(
        (notes[1].pitch, notes[1].onset, notes[1].offset),
        (48, 0.0, 0.45)
    );
}

/// A note sustained through the tie prologue survives into the next
/// chunk; one not in the tie set is closed at the boundary.
#[test]
fn decode_tie_prologue() {
    let mut decoder = TokenDecoder::new(100);
    let mut out = Vec::new();
    decoder.start_chunk(0.0, Some(5.0), &mut out);
    for t in [
        token(Event::Tie),
        token(Event::Program(0)),
        token(Event::Velocity(1)),
        token(Event::Pitch(60)),
        token(Event::Pitch(64)),
    ] {
        decoder.push(t, &mut out);
    }
    assert_eq!(out.len(), 2); // both notes open
    decoder.start_chunk(5.0, None, &mut out);
    for t in [
        token(Event::Program(0)),
        token(Event::Pitch(60)), // only pitch 60 is tied over
        token(Event::Tie),
        token(Event::Shift(100)),
        token(Event::Velocity(0)),
        token(Event::Pitch(60)),
    ] {
        decoder.push(t, &mut out);
    }
    decoder.finish(&mut out);
    assert_eq!(
        &out[2..],
        &[
            // pitch 64 not tied: closed at the 5 s boundary.
            NoteEvent::End {
                end_time: 5.0,
                start_index: 1,
            },
            NoteEvent::End {
                end_time: 6.0,
                start_index: 0,
            },
        ]
    );
}

#[test]
fn forced_prelude_preserves_unfinished_notes() {
    let mut decoder = TokenDecoder::new(100);
    let mut out = Vec::new();
    decoder.start_chunk(0.0, Some(5.0), &mut out);
    for event in [
        Event::Tie,
        Event::Program(0),
        Event::Velocity(1),
        Event::Pitch(60),
    ] {
        decoder.push(token(event), &mut out);
    }
    decoder.start_chunk(5.0, None, &mut out);
    let prelude = decoder.tie_prelude();
    assert_eq!(prelude, vec![1135, 1064, 1134]);
    for t in prelude {
        decoder.push(t as u32, &mut out);
    }
    for event in [Event::Shift(50), Event::Velocity(0), Event::Pitch(60)] {
        decoder.push(token(event), &mut out);
    }
    assert_eq!(events_to_notes(&out)[0].offset, 5.5);
}

#[test]
fn empty_previous_chunk_does_not_force_a_tie_prelude() {
    let mut decoder = TokenDecoder::new(100);
    let mut events = Vec::new();
    decoder.start_chunk(0.0, Some(5.0), &mut events);
    decoder.push(token(Event::Tie), &mut events);
    decoder.start_chunk(5.0, None, &mut events);
    assert!(decoder.tie_prelude().is_empty());
    for event in [
        Event::Program(0),
        Event::Pitch(60),
        Event::Tie,
        Event::Shift(50),
        Event::Velocity(1),
        Event::Pitch(64),
        Event::Shift(100),
        Event::Velocity(0),
        Event::Pitch(64),
    ] {
        decoder.push(token(event), &mut events);
    }
    let notes = events_to_notes(&events);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].onset, 5.5);
    assert_eq!(notes[0].offset, 6.0);
}

/// A chunk whose prologue never emits `tie` (first event is a shift) is
/// malformed: all open notes close at the boundary, the rest is dropped.
#[test]
fn decode_malformed_chunk() {
    let mut decoder = TokenDecoder::new(100);
    let mut out = Vec::new();
    decoder.start_chunk(0.0, Some(5.0), &mut out);
    for t in [
        token(Event::Tie),
        token(Event::Program(40)),
        token(Event::Velocity(1)),
        token(Event::Pitch(70)),
    ] {
        decoder.push(t, &mut out);
    }
    decoder.start_chunk(5.0, None, &mut out);
    decoder.push(token(Event::Shift(10)), &mut out);
    // Note events after the malformed prologue are dropped.
    for t in [
        token(Event::Program(0)),
        token(Event::Velocity(1)),
        token(Event::Pitch(50)),
    ] {
        decoder.push(t, &mut out);
    }
    decoder.finish(&mut out);
    assert_eq!(
        out,
        vec![
            NoteEvent::Start(NoteStart {
                pitch: 70,
                start_time: 0.0,
                index: 0,
                instrument: "violin".to_string(),
            }),
            NoteEvent::End {
                end_time: 5.0,
                start_index: 0,
            },
        ]
    );
}

/// Overlapping same-pitch notes are trimmed at the next onset and the
/// minimum note duration is enforced.
#[test]
fn note_cleanup() {
    let events = vec![
        NoteEvent::Start(NoteStart {
            pitch: 60,
            start_time: 0.0,
            index: 0,
            instrument: "acoustic_piano".to_string(),
        }),
        NoteEvent::Start(NoteStart {
            pitch: 60,
            start_time: 1.0,
            index: 1,
            instrument: "acoustic_piano".to_string(),
        }),
        NoteEvent::End {
            end_time: 2.0,
            start_index: 0, // overlaps the second onset
        },
        NoteEvent::End {
            end_time: 1.0, // zero length: extended to the minimum
            start_index: 1,
        },
    ];
    let notes = events_to_notes(&events);
    assert_eq!(notes.len(), 2);
    assert_eq!((notes[0].onset, notes[0].offset), (0.0, 1.0));
    assert_eq!(
        (notes[1].onset, notes[1].offset),
        (1.0, 1.0 + MINIMUM_NOTE_DURATION_SEC)
    );
}

/// Resolve loosely-typed instrument tokens to conditioning class ids.
/// Matching is case-insensitive; a non-exact token may be a substring that
/// matches exactly one group name.
fn instrument_class_ids(names: &[impl AsRef<str>]) -> std::result::Result<Vec<u32>, String> {
    let mut ids = Vec::with_capacity(names.len());
    for name in names {
        let t = name.as_ref().trim().to_lowercase();
        if let Some((_, gid)) = GROUP_NAMES.iter().find(|(n, _)| *n == t) {
            ids.push(*gid);
            continue;
        }
        let hits: Vec<&(&str, u32)> = GROUP_NAMES.iter().filter(|(n, _)| n.contains(&t)).collect();
        match hits.as_slice() {
            [(_, gid)] => ids.push(*gid),
            [] => {
                let valid: Vec<&str> = GROUP_NAMES.iter().map(|(n, _)| *n).collect();
                return Err(format!(
                    "unknown instrument name {t:?}; valid names: {}",
                    valid.join(", ")
                ));
            }
            _ => {
                let matches: Vec<&str> = hits.iter().map(|(n, _)| *n).collect();
                return Err(format!(
                    "ambiguous instrument name {t:?}: matches {}",
                    matches.join(", ")
                ));
            }
        }
    }
    Ok(ids)
}

#[test]
fn ambiguous_pitches_keep_identified_parts_and_report_omissions_with_or_without_drums() {
    for (programs, drums) in [
        (vec![], vec![42, 36]),
        (vec![(0, 60), (40, 60)], vec![42, 36]),
        (vec![(0, 60), (40, 65)], vec![36]),
        (vec![(0, 60), (40, 65)], vec![]),
    ] {
        let mut decoder = TokenDecoder::new(100);
        let mut events = Vec::new();
        decoder.start_chunk(0.0, None, &mut events);
        for event in [Event::Tie, Event::Velocity(1), Event::Pitch(74)] {
            decoder.push(token(event), &mut events);
        }
        for &(program, pitch) in &programs {
            decoder.push(token(Event::Program(program)), &mut events);
            decoder.push(token(Event::Pitch(pitch)), &mut events);
        }
        for &pitch in &drums {
            decoder.push(token(Event::Drum(pitch)), &mut events);
        }
        let (notes, omitted) = super::super::decoded_notes(decoder, events, 5.).unwrap();
        assert_eq!(omitted, 1);
        assert_eq!(notes.len(), drums.len() + programs.len());
        assert_eq!(notes.iter().filter(|n| n.is_drum).count(), drums.len());
        assert_eq!(
            notes
                .iter()
                .filter(|n| !n.is_drum)
                .map(|n| (n.program, n.pitch))
                .collect::<Vec<_>>(),
            programs
        );
        let bytes = super::super::midi::notes_to_midi_bytes(&notes, omitted);
        let midi = midly::Smf::parse(&bytes).unwrap();
        let report = format!("{}1", ossia_types::MUSCRIPTOR_OMITTED_NOTES);
        assert_eq!(
            midi.tracks[0][0].kind,
            midly::TrackEventKind::Meta(midly::MetaMessage::Text(report.as_bytes()))
        );
    }
}
