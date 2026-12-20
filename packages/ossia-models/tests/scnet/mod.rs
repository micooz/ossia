use super::*;

#[test]
fn parses_and_validates_stem_lists() {
    assert_eq!(
        parse_stems(r#"["vocals","accompaniment"]"#).unwrap(),
        vec![Stem::Vocals, Stem::Accompaniment]
    );
    assert!(parse_stems("[]").is_err());
    assert!(parse_stems(r#"["vocals","vocals"]"#).is_err());
    assert!(parse_stems(r#"["guitar"]"#).is_err());
}

#[test]
fn separate_with_reconstructs_split_and_accompaniment_linearly() {
    // 1 second stereo signal with distinct L/R tones (zero mean so DC drop doesn't skew check).
    let n = 44_100;
    let left: Vec<f32> = (0..n)
        .map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 44_100.0).sin() * 0.6)
        .collect();
    let right: Vec<f32> = (0..n)
        .map(|i| (2.0 * std::f32::consts::PI * 660.0 * i as f32 / 44_100.0).sin() * 0.4)
        .collect();

    // Mock model: vocals = 0.4 * mix, drums = 0.2 * mix, bass = 0.25 * mix, other = 0.15 * mix.
    let weights = [0.2f32, 0.25, 0.15, 0.4];
    let plane = 4 * BINS * FRAMES;
    let mut progress_steps = Vec::new();
    let stems = [Stem::Vocals, Stem::Accompaniment, Stem::Drums];
    let out = separate_with(
        &[left.clone(), right.clone()],
        &stems,
        |input| {
            let mut y = vec![0.0f32; RAW_SOURCES * plane];
            for (s, &w) in weights.iter().enumerate() {
                for i in 0..plane {
                    y[s * plane + i] = input[i] * w;
                }
            }
            Ok(y)
        },
        |done, total| {
            progress_steps.push((done, total));
            Ok(())
        },
    )
    .unwrap();

    assert_eq!(progress_steps, vec![(0, 1), (1, 1)]);
    assert_eq!(out.len(), 3);
    // Vocals = 0.4 * input, Accompaniment = (0.2 + 0.25 + 0.15) = 0.6 * input, Drums = 0.2 * input.
    let check = |actual: &[f32], expected: &[f32], factor: f32| {
        let max_err = actual
            .iter()
            .zip(expected.iter())
            .map(|(&a, &b)| (a - b * factor).abs())
            .fold(0.0f32, f32::max);
        assert!(max_err < 1e-4, "factor {factor} max_err={max_err}");
    };
    check(&out[0][0], &left, 0.4);
    check(&out[0][1], &right, 0.4);
    check(&out[1][0], &left, 0.6);
    check(&out[1][1], &right, 0.6);
    check(&out[2][0], &left, 0.2);
    check(&out[2][1], &right, 0.2);
}

#[test]
fn segment_starts_cover_short_and_long_inputs() {
    assert_eq!(segment_starts(44_100), vec![0]);
    assert_eq!(segment_starts(SEGMENT), vec![0]);
    let long = segment_starts(SEGMENT + STEP + 100);
    assert_eq!(long, vec![0, STEP, 2 * STEP]);
}
