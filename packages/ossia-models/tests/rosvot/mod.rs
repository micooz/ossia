use super::{decode, midi};
use midly::{MidiMessage, Smf, TrackEventKind};

#[test]
fn rmvpe_f0_decodes_440hz_and_suppresses_short_glitches() {
    // 440 Hz corresponds to 1200 * log2(440 / 10) = 6551.318 cents -> bin (6551.318 - 1997.379) / 20 = 227.7.
    let n_frames = 30;
    let mut hidden = vec![0.0f32; n_frames * 360];
    for t in 5..20 {
        hidden[t * 360 + 227] = 0.3;
        hidden[t * 360 + 228] = 0.7;
    }
    // Single-frame glitch at frame 25 surrounded by silence should be zeroed.
    hidden[25 * 360 + 228] = 0.9;

    let f0 = decode::rmvpe_hidden_to_f0(&hidden, n_frames);
    assert_eq!(f0[0], 0.0);
    assert!(
        (f0[10] - 440.0).abs() < 3.0,
        "expected ~440 Hz, got {}",
        f0[10]
    );
    assert_eq!(f0[25], 0.0, "short glitch should be suppressed");
}

#[test]
fn regulate_boundary_merges_close_peaks_and_respects_word_boundaries() {
    let mut logits = vec![-10.0f32; 80];
    // Peak at 20 and another close peak at 28 (< min_gap 17) -> merged to midpoint 24.
    logits[20] = 5.0;
    logits[28] = 5.0;
    // Far peak at 55.
    logits[55] = 5.0;

    let mut ref_bd = vec![0i64; 80];
    ref_bd[40] = 1;

    let bd = decode::regulate_boundary(&logits, 0.5, 17, Some(&ref_bd), 8, 80);
    assert_eq!(bd[0], 0);
    assert_eq!(bd[79], 0);
    assert_eq!(bd[24], 1);
    assert_eq!(bd[40], 1);
    assert_eq!(bd[55], 1);
}

#[test]
fn assemble_notes_and_midi_roundtrip_filter_rests() {
    let mut bd = vec![0i64; 60];
    bd[20] = 1;
    bd[40] = 1;
    // 3 segments: [0..20]=rest(0), [20..40]=C4(60), [40..59]=E4(64).
    let n_classes = 89;
    let mut logits = vec![-5.0f32; 3 * n_classes];
    logits[0] = 5.0;
    logits[n_classes + 60] = 5.0;
    logits[2 * n_classes + 64] = 5.0;

    let notes = decode::assemble_notes(&bd, &logits, 3, n_classes, 128, 24_000);
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0].pitch, 60);
    assert_eq!(notes[1].pitch, 64);

    let bytes = midi::encode(&notes);
    let smf = Smf::parse(&bytes).unwrap();
    assert_eq!(smf.tracks.len(), 1);
    let mut active = [0u32; 128];
    let mut pitches = Vec::new();
    for ev in &smf.tracks[0] {
        if let TrackEventKind::Midi { message, .. } = ev.kind {
            match message {
                MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => {
                    pitches.push(key.as_int());
                    active[key.as_int() as usize] += 1;
                }
                MidiMessage::NoteOff { key, .. } | MidiMessage::NoteOn { key, .. } => {
                    active[key.as_int() as usize] -= 1;
                }
                _ => {}
            }
        }
    }
    assert_eq!(pitches, vec![60, 64]);
    assert_eq!(active, [0; 128]);
}
