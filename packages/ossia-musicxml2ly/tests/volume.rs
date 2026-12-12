use super::*;

#[test]
fn normalized_dynamics_clamp_out_of_range_values_and_reject_nan() {
    for (input, expected) in [(-0.1, 0.0), (0.5, 0.5), (1.2, 1.0)] {
        assert_eq!(Volume::from_velocity_scalar(input).unwrap().0, expected);
    }
    assert!(matches!(
        Volume::from_velocity_scalar(f64::NAN),
        Err(Error::Volume(_))
    ));
}
