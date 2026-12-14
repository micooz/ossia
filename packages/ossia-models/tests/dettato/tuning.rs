use super::*;
#[test]
fn silence_and_short_inputs_keep_the_original_time_base() {
    for n in [0, 1, 8192, 16000] {
        assert_eq!(tune(&vec![0.; n]).1, 1.);
    }
}

#[test]
fn resampling_preserves_level_and_rejects_frequencies_above_nyquist() {
    let level = resample(&vec![0.25; 4800], 3.);
    assert_eq!(level.len(), 1600);
    assert!(level[32..1568].iter().all(|&s| (s - 0.25).abs() < 1e-5));
    let high: Vec<_> = (0..4800)
        .map(|i| (TAU * 0.25 * i as f64).sin() as f32)
        .collect();
    assert!(resample(&high, 3.)[32..1568].iter().all(|v| v.abs() < 1e-3));
}
