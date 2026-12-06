use ossia_engine::*;
use std::{fs, path::PathBuf};

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT and OSSIA_TEST_MIDI"]
fn music21_converts_and_renders_real_midi() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let input = fs::read(std::env::var_os("OSSIA_TEST_MIDI").unwrap()).unwrap();
    let work = tempfile::tempdir().unwrap();
    let mut context = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    for bpm in [None, Some(134)] {
        context.midi_notation = Some(MidiNotation {
            engine: MidiNotationEngine::Music21,
            tempo_bpm: bpm,
        });
        let report = engine
            .convert(&input, InputFormat::Midi, None, &context)
            .unwrap();
        if let Some(token) = &report.confirmation {
            let mut changed = context.clone();
            changed.midi_notation.as_mut().unwrap().tempo_bpm =
                if bpm.is_some() { None } else { Some(134) };
            assert_eq!(
                engine
                    .convert(&input, InputFormat::Midi, Some(token), &changed)
                    .unwrap_err()
                    .code,
                ErrorCode::Conflict
            );
        }
        assert_ne!(report.status, ImportStatus::Refused);
        assert_eq!(report.midi_notation, context.midi_notation);
        let source = report.source.as_ref().unwrap();
        let snapshot = SourceSnapshot::new(
            "10000000-0000-4000-8000-000000000001".parse().unwrap(),
            source.as_bytes().to_vec(),
        )
        .unwrap();
        let output = engine
            .compile(
                &snapshot,
                &CompileOptions {
                    formats: vec![RenderFormat::Pdf, RenderFormat::Midi],
                    point_and_click: false,
                },
                &work.path().join("out"),
                &context,
            )
            .unwrap();
        assert!(output.pdf.is_some(), "{output:?}");
        assert!(output.midi.is_some(), "{output:?}");
        if bpm == Some(134) {
            let input_midi = ossia_score::parse_midi(&input).unwrap();
            let artifact = output.midi.as_ref().unwrap();
            let result = fs::read(work.path().join("out").join(&artifact.path)).unwrap();
            let output_midi = ossia_score::parse_midi(&result).unwrap();
            let pitches = |midi: &ossia_score::MidiFile| {
                let mut notes: Vec<_> = midi
                    .tracks
                    .iter()
                    .flat_map(|track| &track.notes)
                    .map(|note| note.note)
                    .collect();
                notes.sort_unstable();
                notes
            };
            assert_eq!(pitches(&input_midi), pitches(&output_midi));
        }
        eprintln!(
            "tempo={bpm:?} status={:?} notes={} losses={}",
            report.status,
            report.note_events,
            report.losses.len()
        );
    }
}
