use crate::read_piano_midi;
use midly::{
    num::{u15, u28, u4, u7},
    Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind,
};

#[test]
fn combines_piano_tracks_and_preserves_a_controller_track() {
    let evt = |delta, kind| TrackEvent {
        delta: u28::new(delta),
        kind,
    };
    let channel = u4::new(0);
    let midi = |message| TrackEventKind::Midi { channel, message };
    let note = |pitch| {
        vec![
            evt(
                0,
                midi(MidiMessage::NoteOn {
                    key: u7::new(pitch),
                    vel: u7::new(80),
                }),
            ),
            evt(
                480,
                midi(MidiMessage::NoteOff {
                    key: u7::new(pitch),
                    vel: u7::new(0),
                }),
            ),
            evt(0, TrackEventKind::Meta(MetaMessage::EndOfTrack)),
        ]
    };
    let smf = Smf {
        header: Header {
            format: Format::Parallel,
            timing: Timing::Metrical(u15::new(480)),
        },
        tracks: vec![
            vec![
                evt(
                    0,
                    midi(MidiMessage::Controller {
                        controller: u7::new(64),
                        value: u7::new(127),
                    }),
                ),
                evt(
                    480,
                    midi(MidiMessage::Controller {
                        controller: u7::new(64),
                        value: u7::new(0),
                    }),
                ),
                evt(0, TrackEventKind::Meta(MetaMessage::EndOfTrack)),
            ],
            note(48),
            note(72),
        ],
    };
    let mut bytes = Vec::new();
    smf.write_std(&mut bytes).unwrap();
    let result = read_piano_midi(&bytes).unwrap();
    assert_eq!(result.notes.len(), 2);
    assert_eq!(result.pedal.len(), 2);
    assert_eq!(result.pedal[0].value, 127);
    assert_eq!(result.pedal[1].seconds, 0.5);
}
