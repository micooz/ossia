use super::{
    beat_likelihood, local_intervals, meter_probabilities, opening_pulses, ternary_support,
};
use crate::{PerformanceNote, PulseTrack};
fn note(t: f64) -> PerformanceNote {
    PerformanceNote {
        pitch: 48,
        velocity: 80,
        start_seconds: t,
        end_seconds: t + 0.1,
    }
}
#[test]
fn probabilities_and_opening_pulses_remain_consistent() {
    let views = vec![vec![[0.0, 0.0]; 100]; 7];
    let probabilities = meter_probabilities(&views).unwrap();
    assert!(probabilities
        .iter()
        .flatten()
        .all(|p| (*p - 0.5).abs() < 1e-12));
    let beats = opening_pulses(&[1.0, 1.5, 2.0], &[note(0.45)]).unwrap();
    assert_eq!(beats, [0.0, 0.5, 1.0, 1.5, 2.0]);
    assert_eq!(local_intervals(&beats).unwrap(), vec![0.5; 5]);
    let track = PulseTrack {
        beats: beats.clone(),
        downbeats: vec![1.0],
    };
    let likelihood = beat_likelihood(&beats, &track, &[note(1.0)], &probabilities).unwrap();
    assert!(likelihood[2] > likelihood[0]);
    assert_eq!(ternary_support(&beats, &[]).unwrap(), vec![0.0; 5]);
    assert!(meter_probabilities(&views[..6]).is_err());
    assert!(local_intervals(&[1.0, 1.0]).is_err());
}
