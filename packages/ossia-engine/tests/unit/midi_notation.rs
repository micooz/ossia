use super::*;
use midly::{
    num::{u4, u7},
    Format, Header, MidiMessage,
};

fn fixture() -> Vec<u8> {
    let smf = Smf {
        header: Header::new(Format::SingleTrack, Timing::Metrical(480.into())),
        tracks: vec![vec![
            TrackEvent {
                delta: 0.into(),
                kind: TrackEventKind::Meta(MetaMessage::Tempo(500_000.into())),
            },
            TrackEvent {
                delta: 0.into(),
                kind: TrackEventKind::Midi {
                    channel: u4::new(0),
                    message: MidiMessage::NoteOn {
                        key: u7::new(60),
                        vel: u7::new(90),
                    },
                },
            },
            TrackEvent {
                delta: 480.into(),
                kind: TrackEventKind::Meta(MetaMessage::Tempo(1_000_000.into())),
            },
            TrackEvent {
                delta: 480.into(),
                kind: TrackEventKind::Midi {
                    channel: u4::new(0),
                    message: MidiMessage::NoteOff {
                        key: u7::new(60),
                        vel: u7::new(0),
                    },
                },
            },
            TrackEvent {
                delta: 0.into(),
                kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
            },
        ]],
    };
    let mut bytes = Vec::new();
    smf.write_std(&mut bytes).unwrap();
    bytes
}

#[test]
fn rebase_preserves_seconds_across_tempo_changes() {
    let input = fixture();
    let output = rebase_tempo(&input, 120, &RunContext::default()).unwrap();
    let midi = ossia_score::parse_midi(&output).unwrap();
    assert_eq!(midi.tempos.len(), 1);
    assert_eq!(midi.tempos[0].microseconds_per_quarter, 500_000);
    assert_eq!(midi.tracks[0].notes.len(), 1);
    assert_eq!(midi.tracks[0].notes[0].time, 0);
    assert_eq!(midi.tracks[0].notes[0].duration, Some(1440));
}

#[test]
fn missing_tempo_uses_midi_default() {
    let input = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/inputs/midi-valid.mid"
    ));
    let original = ossia_score::parse_midi(input).unwrap();
    assert!(original.tempos.is_empty());
    let output = rebase_tempo(input, 120, &RunContext::default()).unwrap();
    let rebased = ossia_score::parse_midi(&output).unwrap();
    assert_eq!(original.tracks[0].notes, rebased.tracks[0].notes);
    assert_eq!(rebased.tempos[0].microseconds_per_quarter, 500_000);
}

#[test]
fn music21_emits_notated_musicxml() {
    let options = MidiNotation {
        engine: crate::MidiNotationEngine::Music21,
        tempo_bpm: Some(120),
    };
    let output = convert(&fixture(), &options, &RunContext::default()).unwrap();
    let xml = String::from_utf8(output).unwrap();
    assert!(xml.contains("<score-partwise"));
    assert!(xml.contains("<step>C</step>"));
}

#[test]
fn rejects_invalid_tempo() {
    let options = MidiNotation {
        engine: crate::MidiNotationEngine::Music21,
        tempo_bpm: Some(0),
    };
    assert!(convert(&fixture(), &options, &RunContext::default()).is_err());
}
