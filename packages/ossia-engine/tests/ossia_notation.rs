use super::*;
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
        part_selection: None,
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

fn band_midi(program: u8) -> Vec<u8> {
    use midly::{
        Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind,
    };
    let event = |delta: u32, kind| TrackEvent {
        delta: delta.into(),
        kind,
    };
    let message = |delta, channel: u8, message| {
        event(
            delta,
            TrackEventKind::Midi {
                channel: channel.into(),
                message,
            },
        )
    };
    let note = |delta, channel, pitch: u8, velocity: u8| {
        message(
            delta,
            channel,
            MidiMessage::NoteOn {
                key: pitch.into(),
                vel: velocity.into(),
            },
        )
    };
    let end = event(0, TrackEventKind::Meta(MetaMessage::EndOfTrack));
    let mut bytes = Vec::new();
    Smf {
        header: Header {
            format: Format::Parallel,
            timing: Timing::Metrical(480.into()),
        },
        tracks: vec![
            vec![
                event(0, TrackEventKind::Meta(MetaMessage::Tempo(600_000.into()))),
                message(
                    0,
                    0,
                    MidiMessage::ProgramChange {
                        program: program.into(),
                    },
                ),
                note(0, 0, 36, 100),
                note(480, 0, 36, 0),
                end,
            ],
            vec![
                message(
                    0,
                    9,
                    MidiMessage::Controller {
                        controller: 64.into(),
                        value: 127.into(),
                    },
                ),
                note(480, 9, 36, 100),
                note(10, 9, 36, 0),
                note(470, 9, 38, 100),
                end,
            ],
            vec![
                note(480, 9, 42, 100),
                note(240, 9, 42, 100),
                note(240, 9, 42, 100),
                note(0, 9, 42, 100),
                note(240, 9, 90, 100),
                end,
            ],
        ],
    }
    .write_std(&mut bytes)
    .unwrap();
    bytes
}

#[test]
fn mixed_kit_and_piano_share_the_grid_while_hitting_the_same_key() {
    let dir = tempfile::tempdir().unwrap();
    let scratch = Scratch::new(dir.path()).unwrap();
    let result = convert(&band_midi(0), None, None, &scratch, &RunContext::default()).unwrap();
    assert_eq!(
        result.instruments,
        [NotationInstrument::Piano, NotationInstrument::Drums]
    );
    assert!(result.pedal.iter().all(|p| p.events.is_empty()));
    assert!(result.losses.iter().any(|s| s.contains("MIDI key 90")));
    assert!(result.losses.iter().any(|s| s.contains("1 duplicate drum")));
    assert!(!result.losses.iter().any(|s| s.contains("default piano")));
    assert_eq!(result.tempos, [(0, 100.)]);
    let xml = String::from_utf8(result.xml).unwrap();
    assert_eq!(xml.matches("<unpitched>").count(), 5);
    assert_eq!(xml.matches("<pitch>").count(), 1);
    assert!(xml.contains("<midi-unpitched>37</midi-unpitched>"));
    assert!(xml.contains("<instrument id=\"P2-D36\"/>"));
}

#[test]
fn transcribed_drums_only_keep_the_original_grid_and_do_not_infer_dynamics() {
    let dir = tempfile::tempdir().unwrap();
    let scratch = Scratch::new(dir.path()).unwrap();
    let mut context = RunContext::default();
    context.midi_notation = Some(crate::MidiNotation {
        part_selection: Some(ossia_types::PartSelection::Drums),
        beat_source: Some(MidiBeatSource::Midi),
        ..Default::default()
    });
    let result = convert(
        &band_midi(100),
        Some(b"no model needed for midi timing"),
        None,
        &scratch,
        &context,
    )
    .unwrap();
    assert_eq!(result.instruments, [NotationInstrument::Drums]);
    assert_eq!(result.tempos, [(0, 100.)]);
    let xml = String::from_utf8(result.xml).unwrap();
    assert!(xml.contains("<rest/><duration>480</duration><voice>1</voice>"));
    assert!(!xml.contains("<pitch>"));
    assert!(!xml.contains("<accent/>"));
    assert!(!xml.contains("parentheses="));
    assert!(result.losses.iter().any(|s| s.contains("synthetic")));
    assert!(result.losses.iter().any(|s| s.contains("Hi-Hat (42) × 4")));
    assert!(!result.losses.iter().any(|s| s.contains("programs")));
    context.midi_notation.as_mut().unwrap().beat_source = Some(MidiBeatSource::BeatThis);
    assert_eq!(
        convert(&band_midi(100), None, None, &scratch, &context)
            .err()
            .unwrap()
            .code,
        ErrorCode::RuntimeUnavailable
    );
}

#[test]
fn drumstaff_keeps_its_own_midi_channel_and_implicit_clef() {
    let source = r#"\score { << \new DrumStaff \drummode { bd4 sn hh hh } >> }"#;
    let kit = PedalPart {
        events: vec![],
        staves: [true, false],
    };
    let source =
        set_instruments_and_pedal(source.into(), &[NotationInstrument::Drums], &[kit]).unwrap();
    let source = set_playback_tempos(source, &[(0, 100.), (960, 110.)], 0).unwrap();
    assert!(source.contains("\\tempo 4 = 100"));
    assert!(source.contains("\\tempo 4 = 110"));
    assert!(!source.contains("midiInstrument"));
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with drum-aware converters"]
fn native_drum_midi_round_trip() {
    use crate::{CompileOptions, DocumentId, Engine, InputFormat, RenderFormat, SourceSnapshot};
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let mut context = RunContext::default();
    context.musicxml_converter = Some(ossia_types::MusicXmlConverter::LilyPond);
    let engine = Engine::verify(&root, &dir.path().join("scratch"), &context).unwrap();
    let midi = band_midi(0);
    for selection in [
        ossia_types::PartSelection::All,
        ossia_types::PartSelection::Drums,
    ] {
        context.midi_notation = Some(crate::MidiNotation {
            beat_source: Some(MidiBeatSource::Midi),
            part_selection: Some(selection.clone()),
            ..Default::default()
        });
        for use_ossia in [false, true] {
            let source = if use_ossia {
                let scratch = Scratch::new(dir.path()).unwrap();
                let result = convert(&midi, None, None, &scratch, &context).unwrap();
                let xml = String::from_utf8(result.xml).unwrap();
                let source = ossia_musicxml2ly::convert(&xml, Default::default()).unwrap();
                let source =
                    set_instruments_and_pedal(source, &result.instruments, &result.pedal).unwrap();
                set_playback_tempos(source, &result.tempos, 0).unwrap()
            } else {
                let report = engine
                    .convert(&midi, InputFormat::Midi, None, &context)
                    .unwrap();
                assert!(report.source.is_some(), "{report:?}");
                report.source.unwrap()
            };
            assert!(source.contains("DrumStaff"), "{source}");
            let snapshot =
                SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
            let output = dir.path().join(format!("{selection:?}-{use_ossia}"));
            let compiled = engine
                .compile(
                    &snapshot,
                    &CompileOptions {
                        formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                        point_and_click: true,
                    },
                    &output,
                    &context,
                )
                .unwrap();
            assert!(
                compiled.format_errors.is_empty(),
                "{:?}\n{source}",
                compiled.format_errors
            );
            assert!(!compiled.pages.is_empty());
            let file = ossia_score::parse_midi(
                &fs::read(output.join(compiled.midi.unwrap().path)).unwrap(),
            )
            .unwrap();
            let ossia_score::MidiDivision::Ppqn { ticks_per_quarter } = file.division else {
                panic!("expected metrical MIDI")
            };
            let mut drums = Vec::new();
            let mut others = Vec::new();
            for note in file.tracks.iter().flat_map(|track| &track.notes) {
                if note.channel == 9 {
                    drums.push((note.time * 480 / u64::from(ticks_per_quarter), note.note));
                } else {
                    others.push(note.note);
                }
            }
            drums.sort();
            assert_eq!(
                drums,
                [(480, 36), (480, 42), (720, 42), (960, 38), (960, 42)],
                "{source}"
            );
            if selection == ossia_types::PartSelection::Drums {
                assert!(others.is_empty(), "{source}");
            } else {
                assert_eq!(others, [36], "{source}");
            }
            assert!(
                file.tempos
                    .iter()
                    .any(|t| t.microseconds_per_quarter == 600_000),
                "{source}"
            );
        }
    }
}

// Every part reuses channel 1. The later note on each track checks that
// a different track's program at tick zero cannot take over its identity.
fn ensemble_midi(parts: &[(&'static [u8], u8, u8)]) -> Vec<u8> {
    use midly::{
        Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind,
    };
    let tracks = parts
        .iter()
        .map(|&(name, program, pitch)| {
            let event = |delta: u32, kind| TrackEvent {
                delta: delta.into(),
                kind,
            };
            let channel_event = |delta, message| {
                event(
                    delta,
                    TrackEventKind::Midi {
                        channel: 0.into(),
                        message,
                    },
                )
            };
            let note = |delta, vel: u8| {
                channel_event(
                    delta,
                    MidiMessage::NoteOn {
                        key: pitch.into(),
                        vel: vel.into(),
                    },
                )
            };
            vec![
                event(0, TrackEventKind::Meta(MetaMessage::TrackName(name))),
                channel_event(
                    0,
                    MidiMessage::ProgramChange {
                        program: program.into(),
                    },
                ),
                note(0, 96),
                note(240, 0),
                note(240, 96),
                note(240, 0),
                event(0, TrackEventKind::Meta(MetaMessage::EndOfTrack)),
            ]
        })
        .collect();
    let mut bytes = Vec::new();
    Smf {
        header: Header {
            format: Format::Parallel,
            timing: Timing::Metrical(480.into()),
        },
        tracks,
    }
    .write_std(&mut bytes)
    .unwrap();
    bytes
}

#[test]
fn track_identity_survives_channel_reuse_and_selection() {
    let midi = ensemble_midi(&[
        (b"first", 56, 60),
        (b"second", 56, 60),
        (b"bass", 32, 40),
        (b"acoustic", 25, 50),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let scratch = Scratch::new(dir.path()).unwrap();
    let mut context = RunContext::default();
    let import = |context: &RunContext| convert(&midi, None, None, &scratch, context).unwrap();
    let result = import(&context);
    assert_eq!(
        result
            .instruments
            .iter()
            .map(|i| i.program().unwrap())
            .collect::<Vec<_>>(),
        [56, 56, 32, 25]
    );
    let xml = String::from_utf8(result.xml).unwrap();
    assert_eq!(xml.matches("<pitch>").count(), 8);
    assert_eq!(xml.matches("<part-name>trumpet</part-name>").count(), 2);
    assert!(result.losses.iter().any(|s| s.contains("piano samples")
        && !s.contains("trumpet")
        && s.contains("acoustic bass")
        && !s.contains("guitar")));
    context.midi_notation = Some(
        serde_json::from_str(
            r#"{
                "engine": "ossia",
                "beatSource": "midi",
                "partSelection": {
                    "include": {"tracks": [0,1,2], "channels": [0], "families": ["brass","bass"]},
                    "exclude": {"tracks": [0]}
                }
            }"#,
        )
        .unwrap(),
    );
    let filtered = import(&context);
    assert_eq!(
        filtered
            .instruments
            .iter()
            .map(|i| i.program().unwrap())
            .collect::<Vec<_>>(),
        [56, 32]
    );
    assert_eq!(
        String::from_utf8(filtered.xml)
            .unwrap()
            .matches("<pitch>")
            .count(),
        4
    );
    assert!(filtered.losses.iter().any(|s| s.contains("excluded 4")));
}

#[test]
fn named_hands_can_share_a_channel_without_merging_unrelated_parts() {
    let midi = ensemble_midi(&[
        (b"lower", 0, 64),
        (b"upper", 0, 60),
        (b"keys", 0, 48),
        (b"sax", 65, 70),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let scratch = Scratch::new(dir.path()).unwrap();
    let result = convert(&midi, None, None, &scratch, &RunContext::default()).unwrap();
    assert_eq!(
        result.instruments,
        [
            NotationInstrument::Piano,
            NotationInstrument::Piano,
            NotationInstrument::GeneralMidi(65)
        ]
    );
    let xml = String::from_utf8(result.xml).unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let piano = doc.descendants().find(|n| n.has_tag_name("part")).unwrap();
    for (step, staff) in [("C", "1"), ("E", "2")] {
        assert_eq!(
            piano
                .descendants()
                .filter(|n| n.has_tag_name("note")
                    && n.descendants()
                        .any(|v| v.has_tag_name("step") && v.text() == Some(step))
                    && n.children()
                        .any(|v| v.has_tag_name("staff") && v.text() == Some(staff)))
                .count(),
            2
        );
    }
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT"]
fn native_gm_ensemble_preserves_programs_on_both_routes() {
    use crate::{CompileOptions, DocumentId, Engine, InputFormat, RenderFormat, SourceSnapshot};
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let mut context = RunContext::default();
    context.musicxml_converter = Some(ossia_types::MusicXmlConverter::LilyPond);
    let engine = Engine::verify(&root, &dir.path().join("scratch"), &context).unwrap();
    let midi = ensemble_midi(&[
        (b"bass", 32, 40),
        (b"sax", 65, 69),
        (b"synth", 80, 71),
        (b"trumpet", 56, 62),
    ]);
    for use_ossia in [false, true] {
        let source = if use_ossia {
            let scratch = Scratch::new(dir.path()).unwrap();
            let result = convert(&midi, None, None, &scratch, &context).unwrap();
            let xml = String::from_utf8(result.xml).unwrap();
            let source = ossia_musicxml2ly::convert(&xml, Default::default()).unwrap();
            let source =
                set_instruments_and_pedal(source, &result.instruments, &result.pedal).unwrap();
            set_playback_tempos(source, &result.tempos, 0).unwrap()
        } else {
            engine
                .convert(&midi, InputFormat::Midi, None, &context)
                .unwrap()
                .source
                .unwrap()
        };
        for name in ["acoustic bass", "alto sax", "lead 1 (square)", "trumpet"] {
            assert!(
                source.contains(&format!("midiInstrument = \"{name}\"")),
                "{source}"
            );
        }
        let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
        let output = dir.path().join(format!("ensemble-{use_ossia}"));
        let compiled = engine
            .compile(
                &snapshot,
                &CompileOptions {
                    formats: vec![RenderFormat::Midi],
                    point_and_click: true,
                },
                &output,
                &context,
            )
            .unwrap();
        assert!(compiled.format_errors.is_empty(), "{source}");
        let file =
            ossia_score::parse_midi(&fs::read(output.join(compiled.midi.unwrap().path)).unwrap())
                .unwrap();
        let mut attacks = file
            .tracks
            .iter()
            .flat_map(|t| &t.notes)
            .map(|n| {
                (
                    ossia_score::midi_program_at(&file, n.channel, n.time).unwrap(),
                    n.note,
                )
            })
            .collect::<Vec<_>>();
        attacks.sort();
        assert_eq!(
            attacks,
            [
                (32, 40),
                (32, 40),
                (56, 62),
                (56, 62),
                (65, 69),
                (65, 69),
                (80, 71),
                (80, 71)
            ],
            "{source}"
        );
    }
}

#[test]
fn unrecorded_keys_keep_their_notation_and_report_missing_samples() {
    let dir = tempfile::tempdir().unwrap();
    let scratch = Scratch::new(dir.path()).unwrap();
    let root = dir.path();
    fs::write(
        root.join("manifest.json"),
        r#"{"instruments":{"drums":{"mapping":"exact","samples":[{"pitch":36,"ogg":"kick.ogg"}]}}}"#,
    ).unwrap();
    let mut context = RunContext::default();
    context.beat_this_model_dir = Some(dir.path().join("missing-model"));
    let midi = b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk\0\0\0\x10\0\x99\x24\x50\x60\x99\x27\x50\x60\x99\x3a\x50\0\xff\x2f\0";
    let result = convert(midi, None, Some(root), &scratch, &context).unwrap();
    assert!(result.models_used.is_empty());
    assert!(result
        .losses
        .iter()
        .any(|loss| loss.contains("notation uses MIDI tempo")));
    assert!(!result
        .losses
        .iter()
        .any(|loss| loss.contains("no sample for MIDI key 36")));
    let xml = String::from_utf8(result.xml).unwrap();
    assert_eq!(xml.matches("<unpitched>").count(), 3);
    for key in [39, 58] {
        assert!(
            result
                .losses
                .iter()
                .any(|loss| loss.contains(&format!("no sample for MIDI key {key}"))),
            "{:?}",
            result.losses
        );
    }

    // The original recording needs no synthesis. Explicit requests cannot silently switch grids.
    assert!(
        matches!(convert(midi, Some(b"recording"), Some(root), &scratch, &context), Err(error) if error.code == ErrorCode::RuntimeUnavailable)
    );
    context.midi_notation = Some(crate::MidiNotation {
        beat_source: Some(MidiBeatSource::BeatThis),
        ..Default::default()
    });
    assert!(
        matches!(convert(midi, None, Some(root), &scratch, &context), Err(error) if error.code == ErrorCode::RuntimeUnavailable)
    );
    context.midi_notation.as_mut().unwrap().beat_source = Some(MidiBeatSource::Midi);
    let without_catalog =
        convert(midi, None, Some(&root.join("absent")), &scratch, &context).unwrap();
    assert_eq!(without_catalog.xml, xml.as_bytes());
}

#[test]
fn unavailable_guitar_changes_only_synthesized_auto_beat_detection() {
    // GM nylon guitar, one quarter note and end of track.
    let midi=b"MThd\0\0\0\x06\0\0\0\x01\x01\xe0MTrk\0\0\0\x10\0\xc0\x18\0\x90\x3c\x50\x83\x60\x80\x3c\0\0\xff\x2f\0";
    let dir = tempfile::tempdir().unwrap();
    let scratch = Scratch::new(dir.path()).unwrap();
    let mut context = RunContext::default();
    context.beat_this_model_dir = Some(dir.path().join("uninstalled"));
    context.sound_banks = Some(std::collections::HashMap::from([(
        "guitar",
        Err("download"),
    )]));
    let notation = convert(midi, None, None, &scratch, &context).unwrap();
    assert!(notation.models_used.is_empty());
    assert!(notation
        .losses
        .iter()
        .any(|s| s.contains("download guitar")));
    context.midi_notation = Some(crate::MidiNotation {
        beat_source: Some(MidiBeatSource::BeatThis),
        ..Default::default()
    });
    let error = convert(midi, None, None, &scratch, &context).err().unwrap();
    assert!(error.message.contains("download guitar"));
    // Original recordings skip sample resolution and reach model validation.
    let error = convert(midi, Some(b"wav"), None, &scratch, &context)
        .err()
        .unwrap();
    assert!(error.message.contains("model files"));
}

#[test]
fn automatic_timing_preserves_score_midi_without_overriding_a_recording_or_model_request() {
    // Three bars of quarter notes in 3/4 at 96 ticks per quarter.
    let mut midi =
        b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk\0\0\0\x54\0\xff\x58\x04\x03\x02\x18\x08".to_vec();
    for key in 60..69 {
        midi.extend([0, 0x90, key, 80, 96, 0x80, key, 0]);
    }
    midi.extend([0, 0xff, 0x2f, 0]);
    let dir = tempfile::tempdir().unwrap();
    let scratch = Scratch::new(dir.path()).unwrap();
    let mut context = RunContext::default();
    context.beat_this_model_dir = Some(dir.path().join("missing-model"));
    let result = convert(&midi, None, None, &scratch, &context).unwrap();
    assert!(result.models_used.is_empty());
    assert!(String::from_utf8(result.xml)
        .unwrap()
        .contains("<beats>3</beats>"));
    assert!(!result.losses.iter().any(|s| s.contains("unavailable")));
    assert!(
        matches!(convert(&midi,Some(b"audio"),None,&scratch,&context),Err(e) if e.code==ErrorCode::RuntimeUnavailable)
    );
    context.midi_notation = Some(crate::MidiNotation {
        beat_source: Some(MidiBeatSource::BeatThis),
        ..Default::default()
    });
    assert!(
        matches!(convert(&midi,None,None,&scratch,&context),Err(e) if e.code==ErrorCode::RuntimeUnavailable)
    );
}
