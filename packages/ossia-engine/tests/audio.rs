use super::pitch_step;

#[test]
fn pitch_step_matches_equal_temperament() {
    assert_eq!(pitch_step(69, 69), 1.0);
    assert!((pitch_step(70, 69) - 2f64.powf(1.0 / 12.0)).abs() < 1e-12);
    assert!((pitch_step(81, 69) - 2.0).abs() < 1e-12);
    assert!((pitch_step(57, 69) - 0.5).abs() < 1e-12);
}
