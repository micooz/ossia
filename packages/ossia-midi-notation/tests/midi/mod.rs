use crate::read_performance_midi;
use midly::{
    num::{u15, u28, u4, u7},
    Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind,
};

fn melody(programs_and_notes: &[(u8, u8, u8)]) -> Vec<u8> {
    let mut track = Vec::new();
    for &(channel, program, pitch) in programs_and_notes {
        let event = |delta, message| TrackEvent {
            delta: u28::new(delta),
            kind: TrackEventKind::Midi {
                channel: u4::new(channel),
                message,
            },
        };
        track.push(event(
            0,
            MidiMessage::ProgramChange {
                program: u7::new(program),
            },
        ));
        track.push(event(
            0,
            MidiMessage::NoteOn {
                key: u7::new(pitch),
                vel: u7::new(80),
            },
        ));
        track.push(event(
            480,
            MidiMessage::NoteOff {
                key: u7::new(pitch),
                vel: u7::new(0),
            },
        ));
    }
    track.push(TrackEvent {
        delta: u28::new(0),
        kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
    });
    let file = Smf {
        header: Header {
            format: Format::SingleTrack,
            timing: Timing::Metrical(u15::new(480)),
        },
        tracks: vec![track],
    };
    let mut bytes = Vec::new();
    file.write_std(&mut bytes).unwrap();
    bytes
}

#[test]
fn accepts_guitar_and_keeps_multiple_instrument_sources() {
    for program in 24..=31 {
        assert_eq!(
            crate::NotationInstrument::from_program(program).unwrap(),
            crate::NotationInstrument::Guitar(program)
        );
    }
    let guitar = read_performance_midi(&melody(&[(0, 24, 60)])).unwrap();
    assert_eq!(guitar.note_sources[0].program, Some(24));
    let ensemble = read_performance_midi(&melody(&[(0, 0, 60), (1, 73, 60)])).unwrap();
    assert_eq!(ensemble.notes.len(), 2);
    assert_eq!(ensemble.note_sources[0].channel, 0);
    assert_eq!(ensemble.note_sources[1].channel, 1);
}

#[test]
fn programs_follow_attack_order_and_ignore_controller_track_order() {
    let note = &[0, 0x90, 60, 80, 48, 0x80, 60, 0][..];
    let violin = &[0, 0xc0, 40][..];
    let flute = &[0, 0xc0, 73][..];
    let after = &[0, 0x90, 60, 80, 0, 0xc0, 40, 48, 0x80, 60, 0][..];
    let programs = |tracks: &[&[u8]]| {
        let mut bytes = b"MThd\0\0\0\x06\0\x01\0".to_vec();
        bytes.extend([tracks.len() as u8, 0, 48]);
        for track in tracks {
            bytes.extend(b"MTrk");
            bytes.extend((track.len() as u32 + 4).to_be_bytes());
            bytes.extend_from_slice(track);
            bytes.extend([0, 0xff, 0x2f, 0]);
        }
        read_performance_midi(&bytes).unwrap().note_sources[0].program
    };
    assert_eq!(programs(&[note, violin]), Some(40));
    assert_eq!(programs(&[after]), None);
    assert_eq!(programs(&[&[violin, flute, note].concat()]), Some(73));
    assert_eq!(programs(&[&[violin, note].concat()]), Some(40));
    assert_eq!(programs(&[violin, note, flute]), None);
    assert_eq!(programs(&[violin, note, violin]), Some(40));
    assert_eq!(
        programs(&[note, &[flute, violin].concat(), violin]),
        Some(40)
    );
    assert_eq!(programs(&[after, flute]), Some(73));
    assert_eq!(programs(&[&[violin, note].concat(), flute]), Some(40));
}

#[test]
fn recognizes_instruments_and_preserves_channel_program_changes() {
    use crate::NotationInstrument;
    for (program, instrument) in [
        (73, NotationInstrument::Flute),
        (40, NotationInstrument::Violin),
        (42, NotationInstrument::Cello),
    ] {
        let result = read_performance_midi(&melody(&[(2, program, 60)])).unwrap();
        assert_eq!(
            crate::NotationInstrument::from_program(result.note_sources[0].program.unwrap())
                .unwrap(),
            instrument
        );
        assert!(result.instrument_explicit);
        assert_eq!(
            result.note_sources,
            [crate::PerformanceSource {
                track: 0,
                channel: 2,
                program: Some(program)
            }]
        );
        assert_eq!(result.notes[0].end_seconds, 0.5);
    }
    assert!(read_performance_midi(&melody(&[(0, 40, 60), (1, 73, 72)])).is_ok());
    assert!(read_performance_midi(&melody(&[(0, 40, 60), (0, 42, 60)])).is_ok());
    assert!(read_performance_midi(&melody(&[(9, 0, 60)])).is_err());
}

#[test]
fn accepts_piccolo_program_from_flute_transcription() {
    let result = read_performance_midi(&melody(&[(0, 72, 72)]));
    assert!(result.is_ok());
    assert_eq!(result.unwrap().note_sources[0].program, Some(72));
}

#[test]
fn combines_piano_tracks_and_preserves_a_controller_track() {
    let evt = |delta, kind| TrackEvent {
        delta: u28::new(delta),
        kind,
    };
    let channel = u4::new(0);
    let midi = |message| TrackEventKind::Midi { channel, message };
    let note = |pitch| {
        vec![
            evt(
                0,
                midi(MidiMessage::NoteOn {
                    key: u7::new(pitch),
                    vel: u7::new(80),
                }),
            ),
            evt(
                480,
                midi(MidiMessage::NoteOff {
                    key: u7::new(pitch),
                    vel: u7::new(0),
                }),
            ),
            evt(0, TrackEventKind::Meta(MetaMessage::EndOfTrack)),
        ]
    };
    let smf = Smf {
        header: Header {
            format: Format::Parallel,
            timing: Timing::Metrical(u15::new(480)),
        },
        tracks: vec![
            vec![
                evt(
                    0,
                    midi(MidiMessage::Controller {
                        controller: u7::new(64),
                        value: u7::new(127),
                    }),
                ),
                evt(
                    480,
                    midi(MidiMessage::Controller {
                        controller: u7::new(64),
                        value: u7::new(0),
                    }),
                ),
                evt(
                    0,
                    TrackEventKind::Midi {
                        channel: u4::new(1),
                        message: MidiMessage::Controller {
                            controller: u7::new(64),
                            value: u7::new(127),
                        },
                    },
                ),
                evt(0, TrackEventKind::Meta(MetaMessage::EndOfTrack)),
            ],
            note(48),
            note(72),
        ],
    };
    let mut bytes = Vec::new();
    smf.write_std(&mut bytes).unwrap();
    let result = read_performance_midi(&bytes).unwrap();
    assert_eq!(result.notes.len(), 2);
    assert_eq!(
        result
            .note_sources
            .iter()
            .map(|source| (source.track, source.channel, source.program))
            .collect::<Vec<_>>(),
        [(1, 0, None), (2, 0, None)]
    );
    assert_eq!(result.pedal.len(), 2);
    assert_eq!(result.pedal[0].value, 127);
    assert_eq!(result.pedal[1].seconds, 0.5);
    assert!(result.unmapped_pedal);
}

#[test]
fn overlapping_same_pitch_releases_one_attack_at_a_time() {
    let midi = |delta, message| TrackEvent {
        delta: u28::new(delta),
        kind: TrackEventKind::Midi {
            channel: u4::new(0),
            message,
        },
    };
    let on = MidiMessage::NoteOn {
        key: u7::new(60),
        vel: u7::new(90),
    };
    let off = MidiMessage::NoteOff {
        key: u7::new(60),
        vel: u7::new(0),
    };
    let mut bytes = Vec::new();
    Smf {
        header: Header {
            format: Format::SingleTrack,
            timing: Timing::Metrical(u15::new(480)),
        },
        tracks: vec![vec![
            midi(0, on),
            midi(240, on),
            midi(240, off),
            midi(240, off),
        ]],
    }
    .write_std(&mut bytes)
    .unwrap();
    let result = read_performance_midi(&bytes).unwrap();
    assert_eq!(result.notes.len(), 2);
    assert_eq!(
        (result.notes[0].start_seconds, result.notes[0].end_seconds),
        (0.0, 0.5)
    );
    assert_eq!(
        (result.notes[1].start_seconds, result.notes[1].end_seconds),
        (0.25, 0.75)
    );
}

#[test]
fn key_events_preserve_changes_and_report_conflicts_across_tracks() {
    let key = |delta, fifths| TrackEvent {
        delta: u28::new(delta),
        kind: TrackEventKind::Meta(MetaMessage::KeySignature(fifths, false)),
    };
    let encode = |tracks| {
        let mut bytes = Vec::new();
        Smf {
            header: Header {
                format: Format::Parallel,
                timing: Timing::Metrical(u15::new(480)),
            },
            tracks,
        }
        .write_std(&mut bytes)
        .unwrap();
        bytes
    };
    assert_eq!(
        crate::midi_key_signatures(&encode(vec![vec![key(0, -3)], vec![key(0, -3)]])).unwrap(),
        crate::MidiKeySignatures {
            ticks_per_quarter: 480,
            events: vec![(0, -3, false)],
            has_conflicts: false
        }
    );
    assert_eq!(
        crate::midi_key_signatures(&encode(vec![vec![key(0, -3)], vec![key(0, 2)]])).unwrap(),
        crate::MidiKeySignatures {
            ticks_per_quarter: 480,
            events: vec![],
            has_conflicts: true
        }
    );
    assert_eq!(
        crate::midi_key_signatures(&encode(vec![vec![key(0, -3), key(480, 2)]])).unwrap(),
        crate::MidiKeySignatures {
            ticks_per_quarter: 480,
            events: vec![(0, -3, false), (480, 2, false)],
            has_conflicts: false
        }
    );
    assert!(crate::midi_key_signatures(&encode(vec![vec![key(0, 8)]])).is_err());
}

#[test]
fn unnamed_or_multi_instrument_tracks_are_not_inferred_as_hands() {
    let bytes = melody(&[(0, 0, 60), (1, 0, 64)]);
    let performance = read_performance_midi(&bytes).unwrap();
    assert_eq!(
        crate::midi_named_piano_hands(&bytes, &performance).unwrap(),
        None
    );
}

#[test]
fn channel_ten_uses_the_kit_and_preserves_source_timing() {
    let performance =
        read_performance_midi(&melody(&[(0, 0, 36), (9, 0, 36), (9, 0, 38)])).unwrap();
    assert_eq!(performance.notes.len(), 3);
    assert_eq!(performance.notes[1].start_seconds, 0.5);
    assert_eq!(performance.notes[1].velocity, 80);
    assert_eq!(performance.note_sources[1].channel, 9);
}

#[test]
fn drum_selection_precedes_channel_validation_and_keeps_elapsed_time() {
    use ossia_types::PartSelection;
    let bytes = melody(&[
        (0, 100, 36),
        (0, 22, 65),
        (9, 0, 36),
        (9, 0, 90),
        (3, 73, 76),
    ]);
    let (drums, losses) =
        crate::read_selected_performance_midi(&bytes, PartSelection::Drums).unwrap();
    assert_eq!(drums.notes.len(), 1);
    assert_eq!(drums.notes[0].start_seconds, 1.0);
    assert_eq!(
        drums.note_sources[0].instrument().unwrap(),
        crate::NotationInstrument::Drums
    );
    assert!(losses.iter().any(|s| s.contains("MIDI key 90")));
    assert!(!losses.iter().any(|s| s.contains("programs")));
    let (mixed, losses) =
        crate::read_selected_performance_midi(&bytes, PartSelection::All).unwrap();
    assert_eq!(
        mixed.notes.iter().map(|n| n.pitch).collect::<Vec<_>>(),
        [36, 65, 36, 76]
    );
    assert!(!losses.iter().any(|s| s.contains("channel 1 ")));
    assert!(
        crate::read_selected_performance_midi(&melody(&[(0, 0, 36)]), PartSelection::Drums)
            .unwrap_err()
            .message
            .contains("No MIDI notes match")
    );
}

#[test]
fn drum_kit_changes_are_reported_without_assuming_melodic_programs() {
    let (performance, losses) = crate::read_selected_performance_midi(
        &melody(&[(9, 0, 36), (9, 25, 38), (9, 40, 42)]),
        ossia_types::PartSelection::All,
    )
    .unwrap();
    assert_eq!(performance.notes.len(), 3);
    assert!(losses
        .iter()
        .any(|loss| loss.contains("kit programs") && loss.contains("25") && loss.contains("40")));
}

#[test]
fn transcription_omissions_reach_import_confirmation() {
    let input = melody(&[(9, 0, 42)]);
    let mut smf = Smf::parse(&input).unwrap();
    let marker = format!("{}3", ossia_types::MUSCRIPTOR_OMITTED_NOTES);
    smf.tracks[0].insert(
        0,
        TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(MetaMessage::Text(marker.as_bytes())),
        },
    );
    let mut bytes = vec![];
    smf.write_std(&mut bytes).unwrap();
    for selection in [
        ossia_types::PartSelection::Drums,
        ossia_types::PartSelection::All,
    ] {
        let (performance, losses) =
            crate::read_selected_performance_midi(&bytes, selection).unwrap();
        assert_eq!(performance.notes.len(), 1);
        assert!(losses.iter().any(|s| s.contains("omitted 3 pitched notes")));
    }
}

#[test]
fn reads_all_melodic_programs_without_discarding_program_changes() {
    let bytes = melody(
        &(0..=127)
            .map(|program| (0, program, 60))
            .collect::<Vec<_>>(),
    );
    let performance = read_performance_midi(&bytes).unwrap();
    assert_eq!(performance.notes.len(), 128);
    for (program, source) in performance.note_sources.iter().enumerate() {
        assert_eq!(source.program, Some(program as u8));
        assert!(source.instrument().is_ok());
    }
    assert!(crate::NotationInstrument::from_program(128).is_err());
}

#[test]
fn validates_part_selection_before_decoding_midi() {
    use ossia_types::{PartCriteria, PartFilter, PartSelection};
    let selection = PartSelection::Filter(PartFilter {
        include: Some(PartCriteria {
            channels: Some(vec![16]),
            ..Default::default()
        }),
        exclude: None,
    });
    let expected = selection.validate().unwrap_err();
    let error = crate::read_selected_performance_midi(&[], selection).unwrap_err();
    assert_eq!(error.message, expected.message);
}

#[test]
fn filters_resolve_the_program_at_attack_and_keep_the_right_release() {
    use ossia_types::{InstrumentFamily, PartCriteria, PartFilter, PartSelection};
    let input = melody(&[(0, 56, 64), (0, 32, 64), (0, 33, 67)]);
    let mut midi = Smf::parse(&input).unwrap();
    // Trumpet overlaps the same key on bass. Its release must not end the
    // selected bass note, even though a program change precedes both releases.
    let off = midi.tracks[0].remove(2);
    midi.tracks[0][2].delta = 120.into();
    midi.tracks[0].insert(
        4,
        TrackEvent {
            delta: 120.into(),
            ..off
        },
    );
    let mut input = Vec::new();
    midi.write_std(&mut input).unwrap();
    let mut criteria = PartCriteria {
        tracks: Some(vec![0]),
        channels: Some(vec![0]),
        programs: Some(vec![32, 33]),
        families: Some(vec![InstrumentFamily::Bass]),
    };
    let filter = |include| {
        PartSelection::Filter(PartFilter {
            include: Some(include),
            exclude: Some(PartCriteria {
                programs: Some(vec![33]),
                ..Default::default()
            }),
        })
    };
    let (performance, losses) =
        crate::read_selected_performance_midi(&input, filter(criteria.clone())).unwrap();
    assert_eq!(performance.notes.len(), 1);
    assert_eq!(performance.note_sources[0].program, Some(32));
    assert_eq!(performance.notes[0].start_seconds, 0.125);
    assert_eq!(performance.notes[0].end_seconds, 0.75);
    assert!(losses.iter().any(|s| s.contains("excluded 2")));
    criteria.tracks = Some(vec![1]);
    assert!(
        crate::read_selected_performance_midi(&input, filter(criteria))
            .unwrap_err()
            .message
            .contains("No MIDI notes match")
    );
}

#[test]
fn gm_program_lookup_matches_only_complete_midi_instrument_names() {
    use ossia_types::{gm_program_by_name, gm_program_name};
    for program in 0..=127 {
        let name = gm_program_name(program).unwrap();
        assert_eq!(gm_program_by_name(name), Some(program));
        assert_eq!(
            gm_program_by_name(&name.to_ascii_uppercase()),
            Some(program)
        );
    }
    for alias in ["", "piano", "drums", "sax", "alto sax ", " acoustic grand"] {
        assert_eq!(gm_program_by_name(alias), None);
    }
}

#[test]
fn sample_catalog_does_not_confuse_named_banks_and_gm_identity() {
    use ossia_types::{gm_program_name, sample_for_name, sample_for_program, SampleInstrument};
    for (name, bank) in [
        (" UKE ", SampleInstrument::Ukulele),
        ("木吉他", SampleInstrument::Guitar),
        ("VIOLIN", SampleInstrument::Violin),
        ("钢琴", SampleInstrument::Piano),
    ] {
        assert_eq!(sample_for_name(name), Some(bank));
    }
    assert_eq!(sample_for_name("sax"), None);
    for program in 0..=127 {
        let instrument = crate::NotationInstrument::from_program(program).unwrap();
        assert_eq!(instrument.program(), Some(program));
        assert_eq!(
            Some(instrument.midi_instrument().unwrap()),
            gm_program_name(program)
        );
        assert_eq!(instrument.sample(), sample_for_program(program));
    }
    assert_eq!(gm_program_name(32), Some("acoustic bass"));
    assert_eq!(gm_program_name(65), Some("alto sax"));
    assert_eq!(gm_program_name(127), Some("gunshot"));
    assert_eq!(gm_program_name(128), None);
    assert_eq!(sample_for_program(32), None);
    assert_eq!(sample_for_program(25), Some(SampleInstrument::Guitar));
    assert_eq!(sample_for_program(26), None);
}
