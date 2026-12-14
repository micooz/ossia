use super::*;

#[test]
fn dense_windows_cover_every_note_without_skipping_simultaneous_attacks() {
    for step in [0., 0.001, 0.02, 0.2] {
        let notes: Vec<_> = (0..1600)
            .map(|i| Note {
                on: i as f32 * step,
                off: i as f32 * step + 0.1,
                key: 60,
                slot: 0,
                conf: 0.8,
            })
            .collect();
        let mut seen = vec![false; notes.len()];
        for (time, start, len) in windows(&notes) {
            assert!((1..=MAX_NOTES).contains(&len));
            for i in start..start + len {
                assert!(notes[i].on >= time && notes[i].on < time + 24.);
                seen[i] = true;
            }
        }
        assert!(seen.iter().all(|&v| v));
    }
    assert_eq!(windows(&[]).count(), 0);
}

#[test]
fn sparse_windows_resume_after_silence() {
    let note = |on| Note {
        on,
        off: on + 0.2,
        key: 64,
        slot: 0,
        conf: 1.,
    };
    let ns = [note(0.), note(23.), note(24.), note(92.)];
    assert_eq!(
        windows(&ns).collect::<Vec<_>>(),
        [(0., 0, 2), (12., 1, 2), (24., 2, 1), (72., 3, 1)]
    );
}
