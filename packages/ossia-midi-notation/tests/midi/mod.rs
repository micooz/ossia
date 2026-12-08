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
fn recognizes_instruments_and_rejects_channel_program_changes() {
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
    assert!(read_performance_midi(&melody(&[(0, 40, 60), (0, 42, 60)])).is_err());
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
