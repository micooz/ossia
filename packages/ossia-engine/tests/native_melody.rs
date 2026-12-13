use midly::{
    num::{u15, u24, u28, u4, u7},
    Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind,
};
use ossia_engine::*;
use std::{fs, path::PathBuf};

const RHYTHM: [(u32, u32); 12] = [
    (0, 240),
    (0, 240),
    (240, 960),
    (0, 240),
    (0, 720),
    (0, 480),
    (240, 240),
    (0, 240),
    (0, 480),
    (0, 720),
    (0, 240),
    (0, 960),
];

fn melody(program: u8, pitches: &[u8]) -> Vec<u8> {
    let event = |delta, kind| TrackEvent {
        delta: u28::new(delta),
        kind,
    };
    let message = |message| TrackEventKind::Midi {
        channel: u4::new(0),
        message,
    };
    let mut track = vec![event(
        0,
        message(MidiMessage::ProgramChange {
            program: u7::new(program),
        }),
    )];
    track.insert(
        0,
        event(
            0,
            TrackEventKind::Meta(MetaMessage::Tempo(u24::new(1_000_000))),
        ),
    );
    for (&pitch, &(gap, duration)) in pitches.iter().zip(&RHYTHM) {
        if pitch == pitches[3] {
            track.push(event(
                0,
                TrackEventKind::Meta(MetaMessage::Tempo(u24::new(500_000))),
            ));
        }
        track.push(event(
            gap,
            message(MidiMessage::NoteOn {
                key: u7::new(pitch),
                vel: u7::new(90),
            }),
        ));
        track.push(event(
            duration,
            message(MidiMessage::NoteOff {
                key: u7::new(pitch),
                vel: u7::new(0),
            }),
        ));
    }
    track.push(event(0, TrackEventKind::Meta(MetaMessage::EndOfTrack)));
    let mut bytes = Vec::new();
    Smf {
        header: Header {
            format: Format::SingleTrack,
            timing: Timing::Metrical(u15::new(480)),
        },
        tracks: vec![track],
    }
    .write_std(&mut bytes)
    .unwrap();
    bytes
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with native LilyPond resources"]
fn melody_instruments_convert_render_and_preserve_notes() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let mut context = RunContext::default();
    context.musicxml_converter = Some(ossia_types::MusicXmlConverter::LilyPond);
    context.midi_notation = Some(MidiNotation {
        engine: MidiNotationEngine::Ossia,
        ..Default::default()
    });
    context.notation_title = Some("Test & Title".into());
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    for (name, program, pitches, clef) in [
        (
            "Flute",
            73,
            [72, 74, 76, 77, 79, 81, 79, 77, 76, 74, 72, 71],
            "treble",
        ),
        (
            "Violin",
            40,
            [67, 69, 71, 72, 74, 76, 74, 72, 71, 69, 67, 66],
            "treble",
        ),
        (
            "Cello",
            42,
            [48, 50, 52, 53, 55, 57, 55, 53, 52, 50, 48, 47],
            "bass",
        ),
        (
            "Guitar",
            24,
            [60, 62, 64, 65, 67, 69, 67, 65, 64, 62, 60, 59],
            "treble",
        ),
    ] {
        let report = engine
            .convert(
                &melody(program, &pitches),
                InputFormat::Midi,
                None,
                &context,
            )
            .unwrap();
        assert_eq!(report.status, ImportStatus::NeedsConfirmation);
        assert!(report
            .losses
            .iter()
            .any(|loss| loss.contains("inferred written durations for 2 melody notes")));
        let source = report.source.unwrap();
        assert!(
            ossia_score::build_index(&source).measure_count().is_ok(),
            "{source}"
        );
        assert!(source.contains("Test & Title"), "{source}");
        assert!(source.contains(name), "{name}: {source}");
        assert!(source.contains(clef), "{name}: {source}");
        let snapshot = SourceSnapshot::new(DocumentId::new(), source.into_bytes()).unwrap();
        let output = work.path().join(name);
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
            "{name}: {:?}",
            compiled.format_errors
        );
        assert!(!compiled.pages.is_empty());
        let midi =
            ossia_score::parse_midi(&fs::read(output.join(compiled.midi.unwrap().path)).unwrap())
                .unwrap();
        let ossia_score::MidiDivision::Ppqn { ticks_per_quarter } = midi.division else {
            panic!("expected PPQN")
        };
        assert!(
            midi.tempos
                .iter()
                .any(|t| t.microseconds_per_quarter == 1_000_000),
            "{:?}",
            midi.tempos
        );
        assert!(
            midi.tempos
                .iter()
                .any(|t| t.microseconds_per_quarter == 500_000
                    && t.tick == u64::from(ticks_per_quarter) * 1680 / 480),
            "{:?}",
            midi.tempos
        );
        let mut actual: Vec<_> = midi
            .tracks
            .iter()
            .flat_map(|t| &t.notes)
            .map(|n| (n.note, n.time, n.duration.unwrap()))
            .collect();
        actual.sort_by_key(|n| n.1);
        let beat = u64::from(ticks_per_quarter);
        let mut cursor = 0u64;
        let mut expected: Vec<_> = pitches
            .iter()
            .zip(RHYTHM)
            .map(|(&pitch, (gap, duration))| {
                cursor += u64::from(gap);
                let note = (pitch, cursor * beat / 480, u64::from(duration) * beat / 480);
                cursor += u64::from(duration);
                note
            })
            .collect();
        expected[1].2 += beat / 2;
        expected[5].2 += beat / 2;
        assert_eq!(actual, expected, "{name}");
        assert!(
            midi.tracks
                .iter()
                .flat_map(|t| &t.programs)
                .any(|p| p.program == program),
            "{name}: {:?}",
            midi.tracks
        );
    }
}
