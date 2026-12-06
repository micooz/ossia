use super::*;
use ossia_midi_notation::PerformanceNote;
use std::path::PathBuf;

#[test]
fn missing_model_is_reported_before_processing_input() {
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
    assert_eq!(error.code, ErrorCode::RuntimeUnavailable);
}

#[test]
fn synthesized_piano_uses_midi_velocity() {
    let samples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ui/public/audio");
    let make = |velocity| PianoPerformance {
        notes: vec![PerformanceNote {
            pitch: 60,
            velocity,
            start_seconds: 0.0,
            end_seconds: 0.3,
        }],
        pedal: Vec::new(),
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
