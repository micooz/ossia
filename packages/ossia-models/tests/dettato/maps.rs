use super::*;
#[test]
fn hann_crossfade_weights_are_complementary_and_monotone() {
    let weights = overlap_weights();
    assert_eq!(weights.len(), HOP);
    assert!(weights.windows(2).all(|w| w[1] > w[0]));
    for (a, b) in weights.iter().zip(weights.iter().rev()) {
        assert!((a + b - 1.).abs() < 1e-6);
    }
}
