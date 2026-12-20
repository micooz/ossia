use super::*;

#[test]
fn reflect_index_mirrors_edges_without_repeating() {
    let expected: Vec<usize> = (-4..=8).map(|i| reflect_index(i, 4)).collect();
    assert_eq!(expected, vec![2, 3, 2, 1, 0, 1, 2, 3, 2, 1, 0, 1, 2]);
    assert_eq!(reflect_index(-5, 1), 0);
    assert_eq!(reflect_index(5, 1), 0);
}

#[test]
fn rectangular_stft_istft_roundtrips_signal() {
    let plan = StftPlan::rectangular(4096, 1024);
    let len = 10_000;
    let signal: Vec<f64> = (0..len)
        .map(|i| {
            let t = i as f64 / 44_100.0;
            0.5 * (2.0 * std::f64::consts::PI * 440.0 * t).sin()
                + 0.25 * (2.0 * std::f64::consts::PI * 1320.0 * t).cos()
        })
        .collect();
    let (re, im, frames) = plan.stft_centered(&signal);
    assert_eq!(frames, 1 + len / 1024);
    assert_eq!(re.len(), frames * 2049);
    let env = plan.envelope(frames);
    let restored = plan.istft_centered(&re, &im, frames, &env, len);
    let max_err = signal
        .iter()
        .zip(restored.iter())
        .map(|(&a, &b)| (a as f32 - b).abs())
        .fold(0.0f32, f32::max);
    assert!(max_err < 1e-5, "rectangular STFT roundtrip error {max_err}");
}

#[test]
fn hann_stft_istft_roundtrips_signal() {
    let plan = StftPlan::hann_periodic(1024, 256);
    let len = 4096;
    let signal: Vec<f64> = (0..len)
        .map(|i| (i as f64 * 0.07).sin() + 0.3 * (i as f64 * 0.23).cos())
        .collect();
    let (re, im, frames) = plan.stft_centered(&signal);
    let env = plan.envelope(frames);
    let restored = plan.istft_centered(&re, &im, frames, &env, len);
    let max_err = signal
        .iter()
        .zip(restored.iter())
        .map(|(&a, &b)| (a as f32 - b).abs())
        .fold(0.0f32, f32::max);
    assert!(max_err < 1e-5, "hann STFT roundtrip error {max_err}");
}
