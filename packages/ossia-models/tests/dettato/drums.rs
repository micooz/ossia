use super::*;

#[test]
fn a_peak_across_a_twenty_second_join_is_decoded_once_per_lane() {
    let mut probabilities = vec![0.; 1005 * 61];
    for (frame, key, score) in [
        (999, 36, 0.8),
        (1000, 36, 0.9),
        (1001, 36, 0.85),
        (1000, 42, 0.7),
        (1003, 36, 0.6),
    ] {
        probabilities[frame * 61 + key - 27] = score;
    }
    let hits = peaks(&probabilities, &probabilities, 61, 27);
    assert_eq!(hits.iter().map(|n| n.key).collect::<Vec<_>>(), [36, 42, 36]);
    assert_eq!(hits[0].on, 20.);
    assert_eq!(hits[0].conf, 0.9);
    assert_eq!(hits[2].on, 20.06);
}

#[test]
fn timpani_cover_the_expected_midi_range() {
    let mut p = [0.; 13];
    p[0] = 0.5;
    p[12] = 1.;
    let notes = peaks(&p, &[0.; 13], 13, 41);
    assert_eq!((notes[0].key, notes[1].key), (41, 53));
    assert_eq!(notes[0].conf, 0.3);
}
