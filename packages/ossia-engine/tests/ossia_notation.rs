use super::*;
use ossia_midi_notation::PerformanceNote;
use std::path::PathBuf;

#[test]
fn simultaneous_pedal_changes_keep_the_final_state() {
    let mut events = vec![(0, true), (0, false), (12, true), (24, false)];
    assert!(coalesce_pedal(&mut events));
    assert_eq!(events, [(12, true), (24, false)]);
    let mut events = vec![(0, true), (12, false), (12, true), (24, false)];
    assert!(coalesce_pedal(&mut events));
    assert_eq!(events, [(0, true), (24, false)]);
}

#[test]
fn invalid_midi_is_rejected_without_a_model() {
    let dir = tempfile::tempdir().unwrap();
    let scratch = Scratch::new(dir.path()).unwrap();
    let error = match convert(
        b"invalid MIDI",
        None,
        None,
        &scratch,
        &RunContext::default(),
    ) {
        Ok(_) => panic!("missing model should fail"),
        Err(error) => error,
    };
    assert_ne!(error.code, ErrorCode::RuntimeUnavailable);
}

#[test]
fn notation_without_model_uses_midi_grid_and_reports_uncertainty() {
    use midly::{
        num::{u15, u28, u4, u7},
        Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind,
    };
    let track = vec![
        TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Midi {
                channel: u4::new(0),
                message: MidiMessage::NoteOn {
                    key: u7::new(60),
                    vel: u7::new(80),
                },
            },
        },
        TrackEvent {
            delta: u28::new(480),
            kind: TrackEventKind::Midi {
                channel: u4::new(0),
                message: MidiMessage::NoteOff {
                    key: u7::new(60),
                    vel: u7::new(0),
                },
            },
        },
        TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
        },
    ];
    let mut midi = Vec::new();
    Smf {
        header: Header {
            format: Format::SingleTrack,
            timing: Timing::Metrical(u15::new(480)),
        },
        tracks: vec![track],
    }
    .write_std(&mut midi)
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let scratch = Scratch::new(dir.path()).unwrap();
    let mut context = RunContext::default();
    context.notation_title = Some("A & B".into());
    let result = convert(&midi, None, None, &scratch, &context).unwrap();
    assert!(result.models_used.is_empty());
    let xml = String::from_utf8(result.xml).unwrap();
    assert!(xml.contains("<beats>4</beats>"));
    assert!(xml.contains("<work-title>A &amp; B</work-title>"));
    assert!(xml.contains("<sound tempo=\"120\"/>"));
    assert!(result
        .losses
        .iter()
        .any(|loss| loss.contains("may not match")));

    context.midi_notation = Some(crate::MidiNotation {
        engine: crate::MidiNotationEngine::Ossia,
        beat_source: Some(crate::MidiBeatSource::Midi),
        time_signature: Some(crate::MidiTimeSignature {
            numerator: 3,
            denominator: 4,
        }),
        start_offset_ms: Some(0),
        pickup_sixteenths: Some(4),
    });
    context.beat_this_model_dir = Some(dir.path().join("missing-model"));
    let explicit = convert(&midi, None, None, &scratch, &context).unwrap();
    assert!(explicit.models_used.is_empty());
    let xml = String::from_utf8(explicit.xml).unwrap();
    assert!(xml.contains("<beats>3</beats>"));
    assert!(xml.contains("implicit=\"yes\""));
    assert!(explicit
        .losses
        .iter()
        .any(|loss| loss.contains("fixed time signature")));
    context.midi_notation.as_mut().unwrap().beat_source = Some(crate::MidiBeatSource::BeatThis);
    context.beat_this_model_dir = None;
    assert_eq!(
        convert(&midi, None, None, &scratch, &context)
            .err()
            .unwrap()
            .code,
        ErrorCode::RuntimeUnavailable
    );
    context.midi_notation = None;

    let model_dir = dir.path().join("beat");
    std::fs::create_dir(&model_dir).unwrap();
    for name in [
        ossia_types::BEAT_THIS_LOGMEL_FILE,
        ossia_types::BEAT_THIS_MODEL_FILE,
    ] {
        std::fs::write(model_dir.join(name), b"placeholder").unwrap();
    }
    context.beat_this_model_dir = Some(model_dir);
    let short = convert(&midi, None, None, &scratch, &context).unwrap();
    assert!(short.models_used.is_empty());
    assert!(short.losses.iter().any(|loss| loss.contains("short input")));
}

#[test]
fn notation_preserves_midi_key_signature_and_flat_spelling() {
    use midly::{
        num::{u15, u28, u4, u7},
        Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind,
    };
    let event = |delta, kind| TrackEvent {
        delta: u28::new(delta),
        kind,
    };
    let note = |message| TrackEventKind::Midi {
        channel: u4::new(0),
        message,
    };
    let mut midi = Vec::new();
    Smf {
        header: Header {
            format: Format::Parallel,
            timing: Timing::Metrical(u15::new(480)),
        },
        tracks: vec![
            vec![event(0, TrackEventKind::Meta(MetaMessage::EndOfTrack))],
            vec![
                event(
                    0,
                    TrackEventKind::Meta(MetaMessage::KeySignature(-3, false)),
                ),
                event(
                    0,
                    note(MidiMessage::NoteOn {
                        key: u7::new(70),
                        vel: u7::new(90),
                    }),
                ),
                event(
                    480,
                    note(MidiMessage::NoteOff {
                        key: u7::new(70),
                        vel: u7::new(0),
                    }),
                ),
                event(0, TrackEventKind::Meta(MetaMessage::EndOfTrack)),
            ],
        ],
    }
    .write_std(&mut midi)
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let scratch = Scratch::new(dir.path()).unwrap();
    let result = convert(&midi, None, None, &scratch, &RunContext::default()).unwrap();
    let xml = String::from_utf8(result.xml).unwrap();
    assert!(xml.contains("<fifths>-3</fifths>"), "{xml}");
    assert!(xml.contains("<step>B</step><alter>-1</alter>"), "{xml}");
}

#[test]
fn notation_preserves_bar_aligned_midi_key_changes() {
    use midly::{
        num::{u15, u28, u4, u7},
        Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind,
    };
    let event = |delta, kind| TrackEvent {
        delta: u28::new(delta),
        kind,
    };
    let note = |message| TrackEventKind::Midi {
        channel: u4::new(0),
        message,
    };
    let mut midi = Vec::new();
    Smf {
        header: Header {
            format: Format::SingleTrack,
            timing: Timing::Metrical(u15::new(480)),
        },
        tracks: vec![vec![
            event(
                0,
                TrackEventKind::Meta(MetaMessage::TimeSignature(1, 2, 24, 8)),
            ),
            event(0, TrackEventKind::Meta(MetaMessage::KeySignature(0, false))),
            event(
                0,
                note(MidiMessage::NoteOn {
                    key: u7::new(60),
                    vel: u7::new(90),
                }),
            ),
            event(
                480,
                note(MidiMessage::NoteOff {
                    key: u7::new(60),
                    vel: u7::new(0),
                }),
            ),
            event(
                0,
                TrackEventKind::Meta(MetaMessage::KeySignature(-1, false)),
            ),
            event(
                0,
                note(MidiMessage::NoteOn {
                    key: u7::new(70),
                    vel: u7::new(90),
                }),
            ),
            event(
                480,
                note(MidiMessage::NoteOff {
                    key: u7::new(70),
                    vel: u7::new(0),
                }),
            ),
        ]],
    }
    .write_std(&mut midi)
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let scratch = Scratch::new(dir.path()).unwrap();
    let result = convert(&midi, None, None, &scratch, &RunContext::default()).unwrap();
    let xml = String::from_utf8(result.xml).unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let fifths: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name("fifths"))
        .filter_map(|n| n.text())
        .collect();
    assert_eq!(fifths, ["0", "-1"]);
    assert!(xml.contains("<step>B</step><alter>-1</alter>"));
    assert!(!result
        .losses
        .iter()
        .any(|loss| loss.contains("key signatures")));
}

#[test]
fn named_piano_hands_share_one_part_even_when_ranges_overlap() {
    use midly::{
        num::{u15, u28, u4, u7},
        Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind,
    };
    let event = |delta, kind| TrackEvent {
        delta: u28::new(delta),
        kind,
    };
    let hand = |name: &'static [u8], channel, pitch| {
        vec![
            event(0, TrackEventKind::Meta(MetaMessage::TrackName(name))),
            event(
                0,
                TrackEventKind::Midi {
                    channel: u4::new(channel),
                    message: MidiMessage::NoteOn {
                        key: u7::new(pitch),
                        vel: u7::new(90),
                    },
                },
            ),
            event(
                480,
                TrackEventKind::Midi {
                    channel: u4::new(channel),
                    message: MidiMessage::NoteOff {
                        key: u7::new(pitch),
                        vel: u7::new(0),
                    },
                },
            ),
            event(0, TrackEventKind::Meta(MetaMessage::EndOfTrack)),
        ]
    };
    let mut midi = Vec::new();
    Smf {
        header: Header {
            format: Format::Parallel,
            timing: Timing::Metrical(u15::new(480)),
        },
        tracks: vec![hand(b"upper", 0, 60), hand(b"lower", 1, 64)],
    }
    .write_std(&mut midi)
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let scratch = Scratch::new(dir.path()).unwrap();
    let result = convert(&midi, None, None, &scratch, &RunContext::default()).unwrap();
    let xml = String::from_utf8(result.xml).unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    assert_eq!(
        doc.descendants().filter(|n| n.has_tag_name("part")).count(),
        1
    );
    for (pitch, staff) in [("C", "1"), ("E", "2")] {
        let note = doc
            .descendants()
            .find(|n| {
                n.has_tag_name("note")
                    && n.descendants()
                        .any(|d| d.has_tag_name("step") && d.text() == Some(pitch))
            })
            .unwrap();
        assert_eq!(
            note.children()
                .find(|n| n.has_tag_name("staff"))
                .and_then(|n| n.text()),
            Some(staff)
        );
    }
}

#[test]
fn synthesized_piano_uses_midi_velocity() {
    let samples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ui/public/audio");
    let make = |velocity| Performance {
        notes: vec![PerformanceNote {
            pitch: 60,
            velocity,
            start_seconds: 0.0,
            end_seconds: 0.3,
        }],
        pedal: Vec::new(),
        unmapped_pedal: false,
        instrument_explicit: true,
        note_sources: Vec::new(),
    };
    let loud = synthesize(&make(127), b"test", Some(&samples), &RunContext::default()).unwrap();
    let soft = synthesize(&make(32), b"test", Some(&samples), &RunContext::default()).unwrap();
    let energy = |wav: Vec<u8>| {
        let mut reader = hound::WavReader::new(std::io::Cursor::new(wav)).unwrap();
        reader
            .samples::<i16>()
            .map(|sample| f64::from(sample.unwrap()).powi(2))
            .sum::<f64>()
    };
    assert!(energy(loud) > 8.0 * energy(soft));
}

#[test]
fn beat_worker_output_uses_shared_wire_contract() {
    let output = ossia_types::BeatThisOutput {
        activations: ossia_types::BeatThisActivations {
            frames: 2,
            views: vec![vec![[0.25, -0.5]; 2]; ossia_types::BEAT_THIS_SCALES.len()],
        },
        beats: vec![0.02],
        downbeats: vec![0.02],
    };
    let bytes = serde_json::to_vec(&output).unwrap();
    let decoded: ossia_types::BeatThisOutput = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        decoded.activations.views.len(),
        ossia_types::BEAT_THIS_SCALES.len()
    );
    assert_eq!(
        decoded.activations.views[ossia_types::BEAT_THIS_NORMAL_VIEW][1],
        [0.25, -0.5]
    );
    assert_eq!(decoded.beats, [0.02]);
    assert_eq!(decoded.downbeats, [0.02]);
    assert_eq!(
        ossia_types::BEAT_THIS_SCALES[ossia_types::BEAT_THIS_NORMAL_VIEW],
        1.0
    );
}

#[test]
fn piano_pedal_reaches_both_staves_with_beam_settings() {
    let source = r#"\score { << \new PianoStaff <<
        \new Staff = Upper \with { \autoBeamOff } { << { c'1 } >> << { d'1 } >> }
        \new Staff = Lower \with { \autoBeamOff } { << { c1 } >> << { d1 } >> }
    >> >> }"#;
    let result = set_instruments_and_pedal(
        source.into(),
        &[NotationInstrument::Piano],
        &[PedalPart {
            events: vec![(0, true), (8 * PEDAL_TICKS_PER_QUARTER, false)],
            staves: [true, true],
        }],
    )
    .unwrap();
    for staff in result.split("\\new Staff = ").skip(1) {
        assert!(staff.contains("\\autoBeamOff"));
        assert!(staff.contains("acoustic grand"));
        assert!(staff.contains("{ <<") && staff.contains(">> } >>"));
        assert!(staff.find("\\sustainOff").unwrap() < staff.find("{ <<").unwrap());
        assert_eq!(staff.matches("\\sustainOn").count(), 1);
        assert_eq!(staff.matches("\\sustainOff").count(), 1);
    }
    assert_eq!(result.matches("\\omit Staff.SustainPedal").count(), 1);
}

#[test]
fn midi_grid_preserves_regular_piano_rests() {
    use midly::{
        Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind,
    };
    let mut track = Vec::new();
    for pitch in [60_u8, 62, 64] {
        for velocity in [80_u8, 0] {
            track.push(TrackEvent {
                delta: if track.is_empty() {
                    0.into()
                } else {
                    120.into()
                },
                kind: TrackEventKind::Midi {
                    channel: 0.into(),
                    message: MidiMessage::NoteOn {
                        key: pitch.into(),
                        vel: velocity.into(),
                    },
                },
            });
        }
    }
    track.push(TrackEvent {
        delta: 0.into(),
        kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
    });
    let mut midi = Vec::new();
    Smf {
        header: Header {
            format: Format::SingleTrack,
            timing: Timing::Metrical(480.into()),
        },
        tracks: vec![track],
    }
    .write_std(&mut midi)
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let scratch = Scratch::new(dir.path()).unwrap();
    let result = convert(&midi, None, None, &scratch, &RunContext::default()).unwrap();
    assert!(!result
        .losses
        .iter()
        .any(|loss| loss.contains("piano note endings")));
    let xml = String::from_utf8(result.xml).unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let durations: Vec<_> = doc
        .descendants()
        .filter(|node| {
            node.has_tag_name("note") && node.children().any(|n| n.has_tag_name("pitch"))
        })
        .map(|node| {
            node.children()
                .find(|n| n.has_tag_name("duration"))
                .unwrap()
                .text()
                .unwrap()
        })
        .collect();
    assert_eq!(durations, ["120"; 3]);
}
