use super::{decode, midi};
use midly::{MidiMessage, Smf, TrackEventKind};

#[test]
fn frame_to_time_matches_spotify_window_alignment() {
    assert_eq!(decode::frame_to_time(0), 0.0);
    let t171 = decode::frame_to_time(171);
    let t172 = decode::frame_to_time(172);
    assert!(t171 > 1.98 && t171 < 1.99);
    // Window boundary applies Basic Pitch's MAGIC_ALIGNMENT_OFFSET adjustment.
    assert!(t172 > t171 && t172 - t171 < 256.0 / 22_050.0);
}

#[test]
fn decode_extracts_onset_and_melodia_notes_without_overlaps() {
    let n_frames = 80;
    let mut frames = vec![0.0f32; n_frames * 88];
    let mut onsets = vec![0.0f32; n_frames * 88];

    // Note 1: C4 (MIDI 60 -> bin 39) with clear onset peak at frame 10, sustained through 35.
    let c4 = 60 - 21;
    onsets[9 * 88 + c4] = 0.4;
    onsets[10 * 88 + c4] = 0.9;
    onsets[11 * 88 + c4] = 0.4;
    for t in 10..35 {
        frames[t * 88 + c4] = 0.85;
    }

    // Note 2: G4 (MIDI 67 -> bin 46) with no predicted onset, recovered via melodia_trick.
    let g4 = 67 - 21;
    for t in 45..70 {
        frames[t * 88 + g4] = 0.8;
    }

    let notes = decode::decode(&frames, &onsets, n_frames);
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0].pitch, 60);
    assert_eq!(notes[1].pitch, 67);
    assert!(notes[0].end > notes[0].start);
    assert!(notes[1].start > notes[0].end);

    let bytes = midi::encode(&notes);
    let smf = Smf::parse(&bytes).unwrap();
    assert_eq!(smf.tracks.len(), 1);
    let mut active = [0u32; 128];
    let mut count = 0;
    for ev in &smf.tracks[0] {
        if let TrackEventKind::Midi { message, .. } = ev.kind {
            match message {
                MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => {
                    count += 1;
                    active[key.as_int() as usize] += 1;
                }
                MidiMessage::NoteOff { key, .. } | MidiMessage::NoteOn { key, .. } => {
                    active[key.as_int() as usize] -= 1;
                }
                _ => {}
            }
        }
    }
    assert_eq!(count, 2);
    assert_eq!(active, [0; 128]);
}

#[test]
fn decode_handles_all_zero_frames_without_panicking() {
    let frames = vec![0.0f32; 50 * 88];
    let onsets = vec![0.0f32; 50 * 88];
    assert!(decode::decode(&frames, &onsets, 50).is_empty());
}
