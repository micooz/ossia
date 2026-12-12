use super::*;

#[test]
fn separating_accidentals_from_residual_cents_preserves_the_pitch() {
    for (shift, expected) in [
        (-300.0, (-3.0, 0.0)),
        (-200.0, (-2.0, 0.0)),
        (-150.0, (-1.0, -50.0)),
        (-75.0, (-0.5, -25.0)),
        (-25.0, (0.0, -25.0)),
        (25.0, (0.0, 25.0)),
        (75.0, (0.5, 25.0)),
        (220.0, (2.0, 20.0)),
    ] {
        let (alter, cents) = cents_to_alter_and_cents(shift);
        assert_eq!((alter, cents), expected);
        assert_eq!(alter * 100.0 + cents, shift);
    }
}
