use super::decode::Events;

fn vlq(out: &mut Vec<u8>, mut n: u64) {
    let mut b = vec![(n & 127) as u8];
    n >>= 7;
    while n > 0 {
        b.push((n as u8 & 127) | 128);
        n >>= 7;
    }
    out.extend(b.iter().rev());
}

pub(super) fn encode(events: &Events) -> Vec<u8> {
    let mut messages: Vec<(u64, u8, u8, u8)> = Vec::new();
    for n in &events.notes {
        messages.push(((n.start * 768.) as u64, 0x90, n.pitch, n.velocity));
        messages.push(((n.end * 768.) as u64, 0x90, n.pitch, 0));
    }
    for p in &events.pedals {
        messages.push(((p.0 * 768.) as u64, 0xb0, 64, 127));
        messages.push(((p.1 * 768.) as u64, 0xb0, 64, 0));
    }
    messages.sort_by_key(|m| m.0);
    let mut track = Vec::new();
    let mut last = 0;
    for (tick, status, a, b) in messages {
        vlq(&mut track, tick - last);
        last = tick;
        track.extend_from_slice(&[status, a, b]);
    }
    track.extend_from_slice(&[0, 0xff, 0x2f, 0]);
    let mut out = b"MThd\0\0\0\x06\0\0\0\x01\x01\x80MTrk".to_vec();
    out.extend_from_slice(&(track.len() as u32).to_be_bytes());
    out.extend(track);
    out
}
