use midly::{MidiMessage, Smf, Timing, TrackEventKind};
use ossia_engine::*;
use std::{fs, path::PathBuf};

fn ensemble_with_pedal() -> Vec<u8> {
    use midly::{
        num::{u15, u28, u4, u7},
        Format, Header, MetaMessage, Smf, Timing, TrackEvent, TrackEventKind,
    };
    let event = |delta, channel, message| TrackEvent {
        delta: u28::new(delta),
        kind: TrackEventKind::Midi {
            channel: u4::new(channel),
            message,
        },
    };
    let track = |channel, program, pedal| {
        let mut events = vec![
            event(
                0,
                channel,
                MidiMessage::ProgramChange {
                    program: u7::new(program),
                },
            ),
            event(
                0,
                channel,
                MidiMessage::NoteOn {
                    key: u7::new(60),
                    vel: u7::new(90),
                },
            ),
        ];
        if pedal {
            events.push(event(
                0,
                channel,
                MidiMessage::NoteOn {
                    key: u7::new(48),
                    vel: u7::new(90),
                },
            ));
            events.push(event(
                240,
                channel,
                MidiMessage::Controller {
                    controller: u7::new(64),
                    value: u7::new(80),
                },
            ));
            events.push(event(
                240,
                channel,
                MidiMessage::NoteOff {
                    key: u7::new(60),
                    vel: u7::new(0),
                },
            ));
            events.push(event(
                0,
                channel,
                MidiMessage::NoteOff {
                    key: u7::new(48),
                    vel: u7::new(0),
                },
            ));
            events.push(event(
                240,
                channel,
                MidiMessage::Controller {
                    controller: u7::new(64),
                    value: u7::new(0),
                },
            ));
        } else {
            events.push(event(
                960,
                channel,
                MidiMessage::NoteOff {
                    key: u7::new(60),
                    vel: u7::new(0),
                },
            ));
        }
        events.push(TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
        });
        events
    };
    let mut bytes = Vec::new();
    Smf {
        header: Header {
            format: Format::Parallel,
            timing: Timing::Metrical(u15::new(480)),
        },
        tracks: vec![track(0, 0, true), track(1, 73, false)],
    }
    .write_std(&mut bytes)
    .unwrap();
    bytes
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with native LilyPond resources"]
fn native_ossia_preserves_ensemble_unisons_programs_and_pedal() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let engine =
        Engine::verify(&root, &work.path().join("scratch"), &RunContext::default()).unwrap();
    let mut context = RunContext::default();
    context.musicxml_converter = Some(ossia_types::MusicXmlConverter::LilyPond);
    let report = engine
        .convert(&ensemble_with_pedal(), InputFormat::Midi, None, &context)
        .unwrap();
    let mut explicit = RunContext::default();
    explicit.musicxml_converter = Some(ossia_types::MusicXmlConverter::LilyPond);
    explicit.midi_notation = Some(MidiNotation::default());
    let explicit_report = engine
        .convert(&ensemble_with_pedal(), InputFormat::Midi, None, &explicit)
        .unwrap();
    assert_eq!(report.source, explicit_report.source);
    assert_eq!(report.losses, explicit_report.losses);
    assert_eq!(
        report.status,
        ImportStatus::NeedsConfirmation,
        "{:?}",
        report.blocking
    );
    assert!(report.losses.iter().any(|loss| loss.contains("half-pedal")));
    let source = report.source.unwrap();
    assert!(source.contains("\\sustainOn") && source.contains("\\sustainOff"));
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let out = work.path().join("musicxml2ly");
    let output = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                point_and_click: true,
            },
            &out,
            &context,
        )
        .unwrap();
    assert!(
        output.format_errors.is_empty(),
        "{:?}",
        output.format_errors
    );
    assert!(!output.pages.is_empty());
    let data = fs::read(out.join(output.midi.as_ref().unwrap().path.clone())).unwrap();
    let parsed = ossia_score::parse_midi(&data).unwrap();
    let pages = output
        .pages
        .iter()
        .map(|page| {
            (
                page.page,
                fs::read_to_string(out.join(&page.artifact.path)).unwrap(),
            )
        })
        .collect::<Vec<_>>();
    let index = ossia_score::build_index(&source);
    let layout = ossia_score::build_layout(
        &index,
        &pages
            .iter()
            .map(|(page, svg)| ossia_score::SvgPage { page: *page, svg })
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let playback =
        ossia_score::build_playback(&index, &layout, &parsed, ContentHash::of(source.as_bytes()))
            .unwrap();
    let mut durations = playback
        .notes
        .iter()
        .map(|note| note.duration_seconds)
        .collect::<Vec<_>>();
    durations.sort_by(f64::total_cmp);
    assert_eq!(durations.len(), 3, "{:?}", playback.notes);
    assert!(
        (durations[0] - 0.75).abs() < 0.01
            && (durations[1] - 0.75).abs() < 0.01
            && (durations[2] - 1.0).abs() < 0.01,
        "{durations:?}"
    );
    let midi = Smf::parse(&data).unwrap();
    let Timing::Metrical(ppqn) = midi.header.timing else {
        panic!("expected PPQN")
    };
    let mut notes = Vec::new();
    let mut controls = Vec::new();
    let mut programs = Vec::new();
    for track in midi.tracks {
        let mut tick = 0u64;
        for event in track {
            tick += u64::from(event.delta.as_int());
            if let TrackEventKind::Midi { channel, message } = event.kind {
                match message {
                    MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => {
                        notes.push((channel.as_int(), key.as_int(), tick))
                    }
                    MidiMessage::ProgramChange { program } => {
                        programs.push((channel.as_int(), program.as_int()))
                    }
                    MidiMessage::Controller { controller, value } if controller.as_int() == 64 => {
                        controls.push((
                            channel.as_int(),
                            tick as f64 / f64::from(ppqn.as_int()),
                            value.as_int() >= 64,
                        ))
                    }
                    _ => {}
                }
            }
        }
    }
    assert_eq!(notes.len(), 3, "{notes:?}");
    assert!(notes.iter().all(|(_, _, tick)| *tick == 0));
    let flute = programs
        .iter()
        .find(|(_, program)| *program == 73)
        .unwrap()
        .0;
    let piano: Vec<_> = notes
        .iter()
        .filter(|(channel, _, _)| *channel != flute)
        .map(|(channel, _, _)| *channel)
        .collect();
    assert_eq!(piano.len(), 2);
    assert_ne!(piano[0], piano[1]);
    assert!(piano
        .iter()
        .all(|channel| programs.contains(&(*channel, 0))));
    for channel in piano {
        let events = controls
            .iter()
            .filter(|(c, _, _)| *c == channel)
            .copied()
            .collect::<Vec<_>>();
        assert_eq!(events, [(channel, 0.5, true), (channel, 1.5, false)]);
    }
    assert_eq!(controls.len(), 4, "{controls:?}");
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT and OSSIA_TEST_MIDI"]
fn native_piano_midi_keeps_sustain_events() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let input = fs::read(std::env::var_os("OSSIA_TEST_MIDI").unwrap()).unwrap();
    let work = tempfile::tempdir().unwrap();
    let mut context = RunContext::default();
    context.musicxml_converter = Some(ossia_types::MusicXmlConverter::LilyPond);
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let report = engine
        .convert(&input, InputFormat::Midi, None, &context)
        .unwrap();
    let source = report.source.unwrap();
    assert!(source.contains("\\sustainOn"), "{:?}", report.losses);
    assert!(source.contains("\\sustainOff"));
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.into_bytes()).unwrap();
    let output = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                point_and_click: true,
            },
            &work.path().join("out"),
            &context,
        )
        .unwrap();
    assert!(
        output.format_errors.is_empty(),
        "{:?}",
        output.format_errors
    );
    assert!(!output.pages.is_empty());
    let midi = fs::read(work.path().join("out").join(output.midi.unwrap().path)).unwrap();
    let pedal = |bytes: &[u8]| {
        let smf = Smf::parse(bytes).unwrap();
        let ppqn = match smf.header.timing {
            Timing::Metrical(n) => f64::from(n.as_int()),
            _ => panic!("SMPTE"),
        };
        let mut changes = Vec::new();
        for track in smf.tracks {
            let mut tick = 0u64;
            for event in track {
                tick += u64::from(event.delta.as_int());
                if let TrackEventKind::Midi {
                    message: MidiMessage::Controller { controller, value },
                    ..
                } = event.kind
                {
                    if controller.as_int() == 64 {
                        changes.push((tick as f64 / ppqn, value.as_int() >= 64));
                    }
                }
            }
        }
        changes.sort_by(|a, b| a.0.total_cmp(&b.0));
        changes
    };
    let before = pedal(&input);
    let after = pedal(&midi);
    assert!(!before.is_empty());
    assert_eq!(before.len(), after.len());
    for (a, b) in before.iter().zip(&after) {
        assert_eq!(a.1, b.1);
        assert!((a.0 - b.0).abs() <= 0.005, "{a:?} {b:?}");
    }
}
