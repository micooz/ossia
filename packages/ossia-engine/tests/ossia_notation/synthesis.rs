use super::*;
use ossia_midi2xml::PerformanceNote;
use std::path::PathBuf;

fn energy(wav: Vec<u8>) -> f64 {
    let mut reader = hound::WavReader::new(std::io::Cursor::new(wav)).unwrap();
    reader
        .samples::<i16>()
        .map(|sample| f64::from(sample.unwrap()).powi(2))
        .sum()
}

#[test]
fn synthesized_piano_uses_midi_velocity() {
    let samples = tempfile::tempdir().unwrap();
    let path = samples.path();
    let sample =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../resources/audio/salamander/C4.ogg");
    std::fs::copy(sample, path.join("key.ogg")).unwrap();
    let manifest = path.join("manifest.json");
    std::fs::write(
        &manifest,
        r#"{"instruments":{"piano":{"samples":[{"pitch":60,"ogg":"key.ogg"}]}}}"#,
    )
    .unwrap();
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
        note_sources: vec![ossia_midi2xml::PerformanceSource {
            track: 0,
            channel: 0,
            program: Some(0),
        }],
    };
    let render = |velocity| {
        synthesize(&make(velocity), b"test", Some(path), &RunContext::default()).unwrap()
    };
    let soft = render(32);
    // Playback-only recording calibration must not change the input to beat detection.
    std::fs::write(
        manifest,
        r#"{"instruments":{"piano":{"samples":[{"pitch":60,"ogg":"key.ogg","gain":0.8}]}}}"#,
    )
    .unwrap();
    assert!(soft == render(32));
    // Even extreme velocities must keep using the original unscaled center.
    std::fs::write(
        path.join("manifest.json"),
        r#"{"instruments":{"piano":{"pianoVelocities":[48,80,112],"samples":[
          {"pitch":60,"minVelocity":1,"maxVelocity":63,"ogg":"missing-soft.ogg","correlationToNext":0.7},
          {"pitch":60,"minVelocity":64,"maxVelocity":95,"ogg":"key.ogg","gain":0.8,"correlationToNext":0.6},
          {"pitch":60,"minVelocity":96,"maxVelocity":127,"ogg":"missing-loud.ogg"}
        ]}}}"#,
    )
    .unwrap();
    assert!(soft == render(32));
    let ratio = energy(render(96)) / energy(soft);
    assert!((ratio - 9.0).abs() < 0.01);
}

#[test]
fn beat_synthesis_selects_the_drum_bank_and_velocity_layer() {
    use ossia_midi2xml::PerformanceSource;
    let samples = tempfile::tempdir().unwrap();
    let path = samples.path();
    // A single matching sample tests routing without relying on the shipping kit.
    let sample =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../resources/audio/salamander/A1.ogg");
    std::fs::copy(sample, path.join("stroke.ogg")).unwrap();
    let manifest = path.join("manifest.json");
    std::fs::write(
        &manifest,
        r#"{"instruments":{"drums":{"samples":[
            {"pitch":36,"minVelocity":95,"maxVelocity":110,"ogg":"stroke.ogg"}
        ]}}}"#,
    )
    .unwrap();
    let mut performance = Performance {
        notes: vec![PerformanceNote {
            pitch: 36,
            velocity: 100,
            start_seconds: 0.,
            end_seconds: 0.01,
        }],
        pedal: Vec::new(),
        unmapped_pedal: false,
        instrument_explicit: true,
        note_sources: vec![PerformanceSource {
            track: 0,
            channel: ossia_types::GM_PERCUSSION_CHANNEL,
            program: Some(0),
        }],
    };
    let render = |perf: &Performance| synthesize(perf, b"beat", Some(path), &RunContext::default());
    let wav = render(&performance).unwrap();
    assert!(wav.starts_with(b"RIFF"));
    performance.notes[0].velocity = 80;
    assert!(
        render(&performance)
            .unwrap_err()
            .message
            .contains("velocity 80")
    );
    // Without layers the same kit must receive the linear velocity gain.
    std::fs::write(
        manifest,
        r#"{"instruments":{"drums":{"samples":[{"pitch":36,"ogg":"stroke.ogg"}]}}}"#,
    )
    .unwrap();
    let loud = render(&performance).unwrap();
    performance.notes[0].velocity = 20;
    let soft = render(&performance).unwrap();
    assert!(energy(loud) > 8.0 * energy(soft));
    performance.note_sources[0].channel = 0;
    assert!(
        render(&performance)
            .unwrap_err()
            .message
            .contains("piano samples missing")
    );
}

#[test]
fn shipped_kit_synthesizes_distinct_kick_and_snare_for_beat_detection() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../resources/audio");
    let render = |pitch| {
        let performance = Performance {
            notes: vec![PerformanceNote {
                pitch,
                velocity: 100,
                start_seconds: 0.,
                end_seconds: 0.01,
            }],
            note_sources: vec![ossia_midi2xml::PerformanceSource {
                track: 0,
                channel: 9,
                program: None,
            }],
            pedal: vec![],
            unmapped_pedal: false,
            instrument_explicit: true,
        };
        let wav = synthesize(&performance, b"test", Some(&root), &RunContext::default()).unwrap();
        let mut reader = hound::WavReader::new(std::io::Cursor::new(wav)).unwrap();
        let samples = reader
            .samples::<i16>()
            .take(4410)
            .map(Result::unwrap)
            .collect::<Vec<_>>();
        assert!(samples.iter().any(|sample| sample.unsigned_abs() > 128));
        samples
    };
    assert_ne!(render(36), render(38));
}
