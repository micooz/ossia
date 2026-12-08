use super::*;
use midly::{
    num::{u15, u28, u4, u7},
    Header, TrackEvent,
};

#[test]
fn retains_onset_order_when_notes_finish_in_another_order() {
    let event = |delta, key, velocity| TrackEvent {
        delta: u28::new(delta),
        kind: TrackEventKind::Midi {
            channel: u4::new(0),
            message: MidiMessage::NoteOn {
                key: u7::new(key),
                vel: u7::new(velocity),
            },
        },
    };
    let file = Smf {
        header: Header::new(Format::SingleTrack, Timing::Metrical(u15::new(480))),
        tracks: vec![vec![
            event(0, 60, 90),
            event(0, 64, 80),
            event(120, 64, 0),
            event(120, 60, 0),
        ]],
    };
    let mut bytes = Vec::new();
    file.write_std(&mut bytes).unwrap();
    let notes = read_performance(&bytes).unwrap().notes;
    assert_eq!(notes.iter().map(|n| n.pitch).collect::<Vec<_>>(), [60, 64]);
    assert_eq!(notes[0].end_seconds, 0.25);
    assert_eq!(notes[1].end_seconds, 0.125);
}

#[test]
fn rejects_unmatched_or_unterminated_notes() {
    let event = |velocity| TrackEvent {
        delta: u28::new(0),
        kind: TrackEventKind::Midi {
            channel: u4::new(0),
            message: MidiMessage::NoteOn {
                key: u7::new(60),
                vel: u7::new(velocity),
            },
        },
    };
    for velocity in [0, 90] {
        let file = Smf {
            header: Header::new(Format::SingleTrack, Timing::Metrical(u15::new(480))),
            tracks: vec![vec![event(velocity)]],
        };
        let mut bytes = Vec::new();
        file.write_std(&mut bytes).unwrap();
        assert!(read_performance(&bytes).is_err());
    }
}
