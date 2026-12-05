use midly::{MidiMessage, Smf, Timing, TrackEventKind};
use ossia_engine::*;
use std::{fs, path::PathBuf};

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT and OSSIA_TEST_MIDI"]
fn native_piano_midi_keeps_sustain_events() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let input = fs::read(std::env::var_os("OSSIA_TEST_MIDI").unwrap()).unwrap();
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::default();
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
