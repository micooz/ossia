use super::*;

#[test]
fn offsets_recover_triplet_fractions_and_snap_roundoff_to_binary_beats() {
    for (value, numerator) in [(1.0 / 3.0, 1), (-2.0 / 3.0, -2)] {
        assert_eq!(
            op_frac(value).unwrap(),
            OffsetQL::Fraction {
                numerator,
                denominator: 3
            }
        );
    }
    assert_eq!(op_frac(0.25).unwrap(), OffsetQL::Float(0.25));
    assert_eq!(op_frac(0.5 + 1e-10).unwrap(), OffsetQL::Float(0.5));
}

#[test]
fn non_finite_values_cannot_be_used_as_offsets() {
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(op_frac(value).is_err());
    }
}
