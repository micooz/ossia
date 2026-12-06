use super::subdivision_confidence;
use crate::PerformanceNote;
fn notes(divisions: usize) -> Vec<PerformanceNote> {
    (0..12 * divisions)
        .map(|i| {
            let t = i as f64 / divisions as f64;
            PerformanceNote {
                pitch: 60,
                velocity: 80,
                start_seconds: t,
                end_seconds: t + 0.05,
            }
        })
        .collect()
}
#[test]
fn repeated_ternary_and_binary_attacks_vote_in_opposite_directions() {
    let beats: Vec<_> = (0..=12).map(|i| i as f64).collect();
    let ternary = subdivision_confidence(&beats, &notes(6)).unwrap();
    let binary = subdivision_confidence(&beats, &notes(4)).unwrap();
    assert!(ternary[6] > 0.2, "{ternary:?}");
    assert!(binary[6] < -0.2, "{binary:?}");
    assert!(subdivision_confidence(&[0.0, 0.0], &notes(4)).is_err());
}
