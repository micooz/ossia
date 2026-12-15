use crate::{
    write_musicxml, write_musicxml_with_pickup, NotationInstrument, QuantizedNote, TimeSignature,
};

#[test]
fn spells_extreme_key_signatures_with_correct_octaves() {
    use crate::{write_musicxml_parts_with_keys, KeySignature, NotationPart};
    let notes = [
        QuantizedNote {
            piano_staff: None,
            staccato: false,
            pitch: 71,
            velocity: 90,
            start_tick: 0,
            end_tick: 480,
        },
        QuantizedNote {
            piano_staff: None,
            staccato: false,
            pitch: 60,
            velocity: 90,
            start_tick: 480,
            end_tick: 960,
        },
    ];
    let meters = [TimeSignature {
        tick: 0,
        numerator: 4,
        denominator: 4,
    }];
    let parts = [NotationPart {
        notes: &notes,
        instrument: NotationInstrument::Piano,
        staves: None,
    }];
    let flats = write_musicxml_parts_with_keys(
        &parts,
        &meters,
        0,
        None,
        &[],
        &[KeySignature {
            tick: 0,
            fifths: -7,
            minor: false,
        }],
    )
    .unwrap();
    assert!(flats.contains("<step>C</step><alter>-1</alter><octave>5</octave>"));
    let sharps = write_musicxml_parts_with_keys(
        &parts,
        &meters,
        0,
        None,
        &[],
        &[KeySignature {
            tick: 0,
            fifths: 7,
            minor: false,
        }],
    )
    .unwrap();
    assert!(sharps.contains("<step>B</step><alter>1</alter><octave>3</octave>"));
}

#[test]
fn equal_simultaneous_pitches_remain_on_both_explicit_staves() {
    use crate::{write_musicxml_parts_with_keys, NotationPart};
    let note = QuantizedNote {
        piano_staff: None,
        staccato: false,
        pitch: 60,
        velocity: 90,
        start_tick: 0,
        end_tick: 480,
    };
    let notes = [note, note];
    let parts = [NotationPart {
        notes: &notes,
        instrument: NotationInstrument::Piano,
        staves: Some(&[0, 1]),
    }];
    let meters = [TimeSignature {
        tick: 0,
        numerator: 4,
        denominator: 4,
    }];
    let xml = write_musicxml_parts_with_keys(&parts, &meters, 0, None, &[], &[]).unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let mut staves: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name("note") && n.children().any(|c| c.has_tag_name("pitch")))
        .map(|n| {
            n.children()
                .find(|c| c.has_tag_name("staff"))
                .unwrap()
                .text()
                .unwrap()
        })
        .collect();
    staves.sort_unstable();
    assert_eq!(staves, ["1", "2"]);
}

#[test]
fn melody_instruments_use_one_staff_and_preserve_pitch_and_program() {
    let notes = [
        QuantizedNote {
            piano_staff: None,
            staccato: false,
            pitch: 60,
            velocity: 80,
            start_tick: 0,
            end_tick: 480,
        },
        QuantizedNote {
            piano_staff: None,
            staccato: false,
            pitch: 64,
            velocity: 80,
            start_tick: 480,
            end_tick: 960,
        },
    ];
    let meters = [TimeSignature {
        tick: 0,
        numerator: 4,
        denominator: 4,
    }];
    for (instrument, name, program, clef) in [
        (NotationInstrument::Flute, "Flute", "74", "G"),
        (NotationInstrument::Piccolo, "Piccolo", "73", "G"),
        (NotationInstrument::Violin, "Violin", "41", "G"),
        (NotationInstrument::Cello, "Cello", "43", "F"),
    ] {
        let xml = write_musicxml_with_pickup(&notes, &meters, 0, instrument).unwrap();
        let doc = roxmltree::Document::parse(&xml).unwrap();
        let text = |tag| {
            doc.descendants()
                .find(|n| n.has_tag_name(tag))
                .and_then(|n| n.text())
        };
        assert_eq!(text("part-name"), Some(name));
        assert_eq!(text("midi-program"), Some(program));
        assert_eq!(text("sign"), Some(clef));
        assert_eq!(
            doc.descendants().filter(|n| n.has_tag_name("clef")).count(),
            1
        );
        assert_eq!(
            doc.descendants()
                .filter(|n| n.has_tag_name("pitch"))
                .count(),
            2
        );
        assert_eq!(
            doc.descendants()
                .filter(|n| n.has_tag_name("backup"))
                .count(),
            0
        );
    }
}

#[test]
fn guitar_uses_octave_clef_and_keeps_sounding_pitch_for_lilypond() {
    let notes = [QuantizedNote {
        piano_staff: None,
        staccato: false,
        pitch: 48,
        velocity: 90,
        start_tick: 0,
        end_tick: 480,
    }];
    let meters = [TimeSignature {
        tick: 0,
        numerator: 4,
        denominator: 4,
    }];
    let xml =
        write_musicxml_with_pickup(&notes, &meters, 0, NotationInstrument::Guitar(24)).unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    assert_eq!(
        doc.descendants()
            .find(|n| n.has_tag_name("clef-octave-change"))
            .and_then(|n| n.text()),
        Some("-1")
    );
    assert_eq!(
        doc.descendants()
            .find(|n| n.has_tag_name("pitch"))
            .unwrap()
            .children()
            .find(|n| n.has_tag_name("octave"))
            .and_then(|n| n.text()),
        Some("3")
    );
}

#[test]
fn pickup_retains_the_full_time_signature_and_shortens_the_first_measure() {
    let notes = [QuantizedNote {
        piano_staff: None,
        staccato: false,
        pitch: 60,
        velocity: 90,
        start_tick: 0,
        end_tick: 960,
    }];
    let meters = [TimeSignature {
        tick: 0,
        numerator: 4,
        denominator: 4,
    }];
    let xml = write_musicxml_with_pickup(&notes, &meters, 480, NotationInstrument::Piano).unwrap();
    let document = roxmltree::Document::parse(&xml).unwrap();
    let measures: Vec<_> = document
        .descendants()
        .filter(|n| n.has_tag_name("measure"))
        .collect();
    assert_eq!(measures.len(), 2);
    assert_eq!(measures[0].attribute("implicit"), Some("yes"));
    assert_eq!(measures[0].attribute("number"), Some("0"));
    assert_eq!(measures[1].attribute("number"), Some("1"));
    assert_eq!(
        document
            .descendants()
            .find(|n| n.has_tag_name("beats"))
            .unwrap()
            .text(),
        Some("4")
    );
    assert_eq!(
        document
            .descendants()
            .find(|n| n.has_tag_name("beat-type"))
            .unwrap()
            .text(),
        Some("4")
    );
    assert_eq!(
        measures[0]
            .descendants()
            .find(|n| n.has_tag_name("duration"))
            .unwrap()
            .text(),
        Some("480")
    );
    assert!(write_musicxml_with_pickup(&notes, &meters, 1920, NotationInstrument::Piano).is_err());
}

#[test]
fn writes_chords_voices_and_ties_with_complete_measures() {
    let note = |pitch, start_tick, end_tick| QuantizedNote {
        piano_staff: None,
        staccato: false,
        pitch,
        velocity: 80,
        start_tick,
        end_tick,
    };
    let notes = [
        note(64, 0, 2400),
        note(67, 0, 2400),
        note(70, 480, 960),
        note(48, 0, 480),
    ];
    let meters = [TimeSignature {
        tick: 0,
        numerator: 4,
        denominator: 4,
    }];
    let xml = write_musicxml(&notes, &meters).unwrap();
    let document = roxmltree::Document::parse(&xml).unwrap();
    let measures: Vec<_> = document
        .descendants()
        .filter(|n| n.has_tag_name("measure"))
        .collect();
    assert_eq!(measures.len(), 2);
    assert_eq!(
        document
            .descendants()
            .filter(|n| n.has_tag_name("chord"))
            .count(),
        2
    );
    assert_eq!(
        document
            .descendants()
            .filter(|n| n.has_tag_name("tie") && n.attribute("type") == Some("start"))
            .count(),
        2
    );
    assert_eq!(
        document
            .descendants()
            .filter(|n| n.has_tag_name("tie") && n.attribute("type") == Some("stop"))
            .count(),
        2
    );
    for measure in measures {
        let mut cursor = 0i64;
        let mut maximum = 0;
        for item in measure.children().filter(|n| n.is_element()) {
            let duration = item
                .children()
                .find(|n| n.has_tag_name("duration"))
                .and_then(|n| n.text())
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(0);
            match item.tag_name().name() {
                "note" if !item.children().any(|n| n.has_tag_name("chord")) => cursor += duration,
                "forward" => cursor += duration,
                "backup" => cursor -= duration,
                _ => {}
            }
            assert!(cursor >= 0);
            maximum = maximum.max(cursor);
        }
        assert_eq!(maximum, 1920);
        assert_eq!(cursor, 1920);
    }
}

#[test]
fn rejects_time_signature_changes_inside_a_measure() {
    let notes = [QuantizedNote {
        piano_staff: None,
        staccato: false,
        pitch: 60,
        velocity: 90,
        start_tick: 0,
        end_tick: 1920,
    }];
    let meters = [
        TimeSignature {
            tick: 0,
            numerator: 4,
            denominator: 4,
        },
        TimeSignature {
            tick: 480,
            numerator: 3,
            denominator: 4,
        },
    ];
    assert!(write_musicxml(&notes, &meters).is_err());
}

#[test]
fn simultaneous_notes_of_different_lengths_share_a_voice_and_tie_independently() {
    let notes = [
        QuantizedNote {
            piano_staff: None,
            staccato: false,
            pitch: 60,
            velocity: 80,
            start_tick: 0,
            end_tick: 960,
        },
        QuantizedNote {
            piano_staff: None,
            staccato: false,
            pitch: 64,
            velocity: 80,
            start_tick: 0,
            end_tick: 480,
        },
        QuantizedNote {
            piano_staff: None,
            staccato: false,
            pitch: 67,
            velocity: 80,
            start_tick: 480,
            end_tick: 960,
        },
    ];
    let xml = write_musicxml(
        &notes,
        &[TimeSignature {
            tick: 0,
            numerator: 4,
            denominator: 4,
        }],
    )
    .unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let notes: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name("note") && n.children().any(|n| n.has_tag_name("pitch")))
        .collect();
    assert_eq!(notes.len(), 4);
    assert_eq!(
        notes
            .iter()
            .filter(|n| n.children().any(|n| n.has_tag_name("chord")))
            .count(),
        1
    );
    let starts: Vec<_> = notes
        .iter()
        .filter(|n| {
            n.children()
                .any(|n| n.has_tag_name("tie") && n.attribute("type") == Some("start"))
        })
        .collect();
    assert_eq!(starts.len(), 1);
    assert_eq!(
        starts[0]
            .descendants()
            .find(|n| n.has_tag_name("step"))
            .unwrap()
            .text(),
        Some("C")
    );
    assert_eq!(
        notes
            .iter()
            .filter(|n| n
                .children()
                .any(|n| n.has_tag_name("tie") && n.attribute("type") == Some("stop")))
            .count(),
        1
    );
}

#[test]
fn beams_short_notes_within_each_beat_and_breaks_at_rests() {
    let notes: Vec<_> = [0, 120, 240, 360, 480, 600, 840]
        .into_iter()
        .enumerate()
        .map(|(i, start_tick)| QuantizedNote {
            piano_staff: None,
            staccato: false,
            pitch: 60 + i as u8,
            velocity: 80,
            start_tick,
            end_tick: start_tick + 120,
        })
        .collect();
    let meters = [TimeSignature {
        tick: 0,
        numerator: 4,
        denominator: 4,
    }];
    let xml = write_musicxml(&notes, &meters).unwrap();
    let document = roxmltree::Document::parse(&xml).unwrap();
    let values: Vec<_> = document
        .descendants()
        .filter(|n| n.has_tag_name("note") && n.children().any(|c| c.has_tag_name("pitch")))
        .map(|n| {
            n.children()
                .find(|c| c.has_tag_name("beam"))
                .and_then(|b| b.text())
        })
        .collect();
    assert_eq!(
        values,
        [
            Some("begin"),
            Some("continue"),
            Some("continue"),
            Some("end"),
            Some("begin"),
            Some("end"),
            None
        ]
    );
}

#[test]
fn beam_breaks_when_an_overlapping_voice_ends() {
    let note = |pitch, start_tick, end_tick| QuantizedNote {
        piano_staff: None,
        staccato: false,
        pitch,
        velocity: 80,
        start_tick,
        end_tick,
    };
    let notes = [
        note(60, 0, 240),
        note(67, 120, 360),
        note(62, 240, 360),
        note(64, 360, 480),
    ];
    let xml = write_musicxml(
        &notes,
        &[TimeSignature {
            tick: 0,
            numerator: 4,
            denominator: 4,
        }],
    )
    .unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    for step in ["D", "E"] {
        let n = doc
            .descendants()
            .find(|n| {
                n.has_tag_name("note")
                    && n.descendants()
                        .any(|e| e.has_tag_name("step") && e.text() == Some(step))
            })
            .unwrap();
        assert!(n.children().all(|e| !e.has_tag_name("beam")));
    }
}

#[test]
fn staccato_is_written_once_per_complete_chord_and_never_on_tied_fragments() {
    let note = |pitch, end_tick, staccato| QuantizedNote {
        piano_staff: None,
        pitch,
        start_tick: 0,
        end_tick,
        velocity: 80,
        staccato,
    };
    let bars = [TimeSignature {
        tick: 0,
        numerator: 2,
        denominator: 4,
    }];
    let chord = [note(60, 240, true), note(64, 240, true)];
    let xml = write_musicxml(&chord, &bars).unwrap();
    let document = roxmltree::Document::parse(&xml).unwrap();
    let marks: Vec<_> = document
        .descendants()
        .filter(|n| n.has_tag_name("staccato"))
        .collect();
    assert_eq!(marks.len(), 1);
    let root = marks[0]
        .ancestors()
        .find(|n| n.has_tag_name("note"))
        .unwrap();
    assert!(!root.children().any(|n| n.has_tag_name("chord")));
    for other in [note(64, 240, false), note(64, 480, true)] {
        assert!(!write_musicxml(&[chord[0], other], &bars)
            .unwrap()
            .contains("staccato"));
    }
    let split = write_musicxml(&[note(60, 1200, true)], &bars).unwrap();
    assert!(split.contains("<tied "));
    assert!(!split.contains("staccato"));
}

fn equal_triplet(start: u64, step: u64) -> [QuantizedNote; 3] {
    std::array::from_fn(|i| QuantizedNote {
        piano_staff: None,
        pitch: 64 + i as u8,
        velocity: 80,
        staccato: false,
        start_tick: start + i as u64 * step,
        end_tick: start + (i as u64 + 1) * step,
    })
}

#[test]
fn complete_triplets_write_exact_spans_note_types_and_one_bracket_per_group() {
    let mut notes = equal_triplet(0, 160).to_vec();
    notes.extend(equal_triplet(480, 80));
    notes.extend(equal_triplet(720, 40));
    notes.push(QuantizedNote {
        pitch: 72,
        ..notes[0]
    });
    let xml = write_musicxml(
        &notes,
        &[TimeSignature {
            tick: 0,
            numerator: 2,
            denominator: 4,
        }],
    )
    .unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let mut types = Vec::new();
    let mut positions = Vec::new();
    for note in doc
        .descendants()
        .filter(|n| n.has_tag_name("note") && n.children().any(|c| c.has_tag_name("pitch")))
    {
        let value = |name: &str| {
            note.descendants()
                .find(|n| n.has_tag_name(name))
                .unwrap()
                .text()
                .unwrap()
        };
        assert_eq!(value("actual-notes"), "3");
        assert_eq!(value("normal-notes"), "2");
        types.push((value("type"), value("duration")));
        for n in note.descendants().filter(|n| n.has_tag_name("tuplet")) {
            assert!(!note.children().any(|c| c.has_tag_name("chord")));
            positions.push(n.attribute("type").unwrap());
        }
    }
    assert_eq!(
        types,
        [
            [("eighth", "160"); 4].as_slice(),
            &[("16th", "80"); 3],
            &[("32nd", "40"); 3]
        ]
        .concat()
    );
    assert_eq!(positions, ["start", "stop"].repeat(3));
}

#[test]
fn incomplete_mixed_or_bar_crossing_triplets_are_rejected() {
    let meter = [TimeSignature {
        tick: 0,
        numerator: 1,
        denominator: 4,
    }];
    let notes = equal_triplet(0, 160);
    assert!(write_musicxml(&notes[..2], &meter).is_err());
    assert!(write_musicxml(&equal_triplet(240, 160), &meter).is_err());
    let mut mixed = notes.to_vec();
    mixed.push(QuantizedNote {
        pitch: 72,
        end_tick: 120,
        ..notes[0]
    });
    assert!(write_musicxml(&mixed, &meter).is_err());
    let mut broken = notes;
    broken[1].start_tick += 1;
    assert!(write_musicxml(&broken, &meter).is_err());
}

#[test]
fn generic_gm_programs_keep_names_programs_and_concert_pitch() {
    let note = QuantizedNote {
        pitch: 60,
        velocity: 100,
        start_tick: 0,
        end_tick: 480,
        piano_staff: None,
        staccato: false,
    };
    let meter = TimeSignature {
        tick: 0,
        numerator: 4,
        denominator: 4,
    };
    for program in 1..=127 {
        let instrument = NotationInstrument::from_program(program).unwrap();
        let xml = write_musicxml_with_pickup(&[note], &[meter], 0, instrument).unwrap();
        let doc = roxmltree::Document::parse(&xml).unwrap();
        let text = |tag| {
            doc.descendants()
                .find(|n| n.has_tag_name(tag))
                .unwrap()
                .text()
                .unwrap()
        };
        assert_eq!(text("midi-program").parse::<u8>().unwrap(), program + 1);
        assert_eq!(text("part-name"), instrument.name().unwrap());
        assert_eq!(text("step"), "C");
        assert_eq!(text("octave"), "4");
        assert_eq!(
            doc.descendants().filter(|n| n.has_tag_name("clef")).count(),
            1
        );
        if let NotationInstrument::GeneralMidi(_) = instrument {
            assert_eq!(
                Some(text("part-name")),
                ossia_types::gm_program_name(program)
            );
            assert!(!xml.contains("<instrument-sound>"));
        }
    }
    for invalid in [
        NotationInstrument::GeneralMidi(128),
        NotationInstrument::Guitar(23),
    ] {
        assert!(write_musicxml_with_pickup(&[note], &[meter], 0, invalid).is_err());
    }
}
