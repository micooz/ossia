use super::*;
#[test]
fn tempo_changes_affect_seconds_after_the_change() {
    let tempos = vec![MidiTempo {
        tick: 480,
        microseconds_per_quarter: 1_000_000,
    }];
    assert_eq!(seconds(960, 480, &tempos), 1.5);
}

#[test]
fn midi_inspection_returns_bounded_note_events() {
    let bytes = include_bytes!("../../../../tests/fixtures/inputs/midi-valid.mid");
    let args = MidiNotesArgs {
        path: "test.mid".into(),
        offset: Some(0),
        limit: Some(1),
    };
    let result = inspect(bytes, &args).unwrap();
    assert_eq!(result["notes"].as_array().unwrap().len(), 1);
    assert!(result["notes"][0]["startSeconds"].is_number());
    assert!(result["notes"][0]["pitch"].is_number());
    let invalid = MidiNotesArgs {
        limit: Some(513),
        ..args
    };
    assert!(inspect(bytes, &invalid).is_err());
}
