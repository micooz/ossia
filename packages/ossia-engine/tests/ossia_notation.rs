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
    assert!(short.losses.iter().any(|loss| loss.contains("short input")));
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
