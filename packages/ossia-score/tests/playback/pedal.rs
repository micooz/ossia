use super::*;
use crate::parse_midi;
use ossia_types::{PlaybackNote, SampleInstrument};

fn midi(tracks: &[&[u8]]) -> MidiFile {
    let mut bytes = b"MThd\0\0\0\x06\0\x01".to_vec();
    bytes.extend((tracks.len() as u16).to_be_bytes());
    bytes.extend(480u16.to_be_bytes());
    for track in tracks {
        bytes.extend(b"MTrk");
        bytes.extend((track.len() as u32).to_be_bytes());
        bytes.extend(*track);
    }
    parse_midi(&bytes).unwrap()
}

fn note(pitch: u8, channel: u8, start: f64, duration: f64) -> Attack {
    (
        PlaybackNote {
            expression: None,
            piano_delay_seconds: None,
            piano_balance_gain: None,
            piano_sustain_seconds: None,
            unpitched: None,
            velocity: None,
            pitch,
            start_seconds: start,
            duration_seconds: duration,
            part_id: "piano".into(),
            instrument: SampleInstrument::Piano,
            tremolo: None,
            ornament_anchor: None,
        },
        0,
        0,
        channel,
    )
}

#[test]
fn sustain_is_shared_by_channel_and_repeated_notes_release_earlier() {
    let controls = [0, 0xb0, 64, 127, 0x87, 0x40, 0xb0, 64, 0, 0, 0xff, 0x2f, 0];
    let other_track = [0, 0xff, 0x2f, 0];
    let midi = midi(&[&controls, &other_track]);
    let mut notes = vec![
        note(60, 0, 0., 0.25),
        note(60, 0, 0.5, 0.25),
        note(64, 0, 0., 0.25),
        note(64, 1, 0., 0.25),
    ];
    notes[0].2 = 1;
    apply(&mut notes, &midi, 480);
    assert_eq!(
        notes
            .iter()
            .map(|n| n.0.duration_seconds)
            .collect::<Vec<_>>(),
        vec![0.5, 0.5, 1.0, 0.25]
    );
}

#[test]
fn same_tick_controls_and_missing_release_obey_tempo_and_end() {
    let track = [
        0, 0xb0, 64, 127, 0x83, 0x60, 0xff, 0x51, 3, 3, 0xd0, 0x90, 0x83, 0x60, 0xb0, 64, 0, 0,
        0xb0, 64, 127, 0x83, 0x60, 0xff, 0x2f, 0,
    ];
    let midi = midi(&[&track]);
    let mut notes = vec![note(60, 0, 0., 0.25), note(62, 0, 0.5, 0.25)];
    apply(&mut notes, &midi, 480);
    assert_eq!(notes[0].0.duration_seconds, 0.75);
    assert_eq!(notes[1].0.duration_seconds, 0.5);
}
