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

#[test]
fn alternating_compound_accents_need_repetition_and_agreement() {
    use super::paired_accents;
    let beats: Vec<_> = (0..32).map(|i| i as f64 * 0.5).collect();
    let mut views = vec![vec![[-5.0, -5.0]; 800]; 7];
    // Every second dotted-quarter is a plausible bar start in every view.
    for view in &mut views {
        for i in (0..32).step_by(2) {
            view[i * 25][1] = 5.0;
        }
    }
    assert!(!paired_accents(&beats, &views));
    for i in (2..32).step_by(4) {
        views[0][i * 25][1] = -5.0;
    }
    assert!(!paired_accents(&beats, &views));
    views[1] = views[0].clone();
    assert!(paired_accents(&beats, &views));
    assert!(!paired_accents(&beats[..12], &views));
    // An equally clear opposing accent prevents a global regrouping.
    for i in (0..32).step_by(4) {
        views[2][i * 25][1] = -5.0;
    }
    assert!(!paired_accents(&beats, &views));
}
