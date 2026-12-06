use super::{
    boundary_strength, meter_weights, persistent_switches, pulse_features, repeated_groups,
    section_weights,
};
use crate::PerformanceNote;

#[test]
fn constant_texture_has_no_periodic_meter_preference() {
    let beats: Vec<_> = (0..40).map(|i| i as f64 * 0.5).collect();
    let notes: Vec<_> = beats
        .iter()
        .map(|time| PerformanceNote {
            pitch: 60,
            velocity: 80,
            start_seconds: time + 0.1,
            end_seconds: time + 0.3,
        })
        .collect();
    let features = pulse_features(&beats, &notes).unwrap();
    assert!(features.iter().flatten().all(|v| v.abs() < 1e-12));
    let (scores, energy) = meter_weights(&beats, &notes, 4.0).unwrap();
    assert!(energy.iter().flatten().all(|v| v.abs() < 1e-12));
    assert!(scores.iter().flatten().all(|v| v.abs() < 1e-12));
    assert!(pulse_features(&[], &notes).is_err());
    assert!(repeated_groups(&[]).is_err());
    assert!(boundary_strength(&beats, &notes)
        .unwrap()
        .iter()
        .all(|v| v.is_finite()));
    assert!(boundary_strength(&[], &notes).is_err());
}

#[test]
fn phrase_switch_requires_persistent_distinct_meter_evidence() {
    let energy: Vec<_> = (0..50)
        .map(|i| if i < 25 { [0.2, 0.2] } else { [0.1, 0.3] })
        .collect();
    let mut novelty = vec![0.0; 50];
    novelty[23] = 0.6;
    novelty[25] = 0.8;
    let (weights, landmarks) = section_weights(&energy, &novelty).unwrap();
    assert_eq!(landmarks, vec![25]);
    assert!(weights[10][1] < 0.0);
    assert!(weights[30][1] > 0.0);
    let (required, arrivals) = persistent_switches(&energy, &landmarks).unwrap();
    assert!(required[25]);
    assert_eq!(arrivals[25], 3);
    assert!(persistent_switches(&energy, &[0]).is_err());
}
