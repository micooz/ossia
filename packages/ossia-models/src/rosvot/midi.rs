//! Standard MIDI encoding for ROSVOT singing voice melody notes.
use super::decode::Note;

fn vlq(out: &mut Vec<u8>, mut n: u64) {
    let mut buf = vec![(n & 127) as u8];
    n >>= 7;
    while n > 0 {
        buf.push((n as u8 & 127) | 128);
        n >>= 7;
    }
    out.extend(buf.iter().rev());
}

/// Encode ROSVOT vocal melody notes at 384 TPQN, 120 BPM (768 ticks/s).
pub(super) fn encode(notes: &[Note]) -> Vec<u8> {
    let mut messages: Vec<(u64, u8, u8, u8, u8)> = Vec::with_capacity(notes.len() * 2);
    for note in notes {
        let start_tick = (note.start.max(0.0) * 768.0).round() as u64;
        let end_tick = ((note.end.max(0.0) * 768.0).round() as u64).max(start_tick + 1);
        let key = note.pitch.min(127);
        let vel = note.velocity.clamp(1, 127);
        messages.push((start_tick, 1, 0x90, key, vel));
        messages.push((end_tick, 0, 0x80, key, 0));
    }
    messages.sort_by_key(|&(tick, order, _, key, _)| (tick, order, key));

    let mut track = Vec::new();
    // Program change 52 (Choir Aahs) or 0: use 52 (Voice/Choir) for vocal melody clarity.
    track.extend_from_slice(&[0x00, 0xc0, 52]);
    let mut last = 0u64;
    for (tick, _, status, a, b) in messages {
        vlq(&mut track, tick - last);
        last = tick;
        track.extend_from_slice(&[status, a, b]);
    }
    track.extend_from_slice(&[0x00, 0xff, 0x2f, 0x00]);

    let mut out = b"MThd\0\0\0\x06\0\0\0\x01\x01\x80MTrk".to_vec();
    out.extend_from_slice(&(track.len() as u32).to_be_bytes());
    out.extend(track);
    out
}
