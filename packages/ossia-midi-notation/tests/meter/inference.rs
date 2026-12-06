use super::infer_meter_grid;
use crate::{PerformanceNote, PulseCandidates, PulseTrack};
#[test]
fn stable_quarter_pulses_form_a_regular_four_four_grid() {
    let beats: Vec<_> = (0..33).map(|i| i as f64 * 0.5).collect();
    let downbeats: Vec<_> = beats.iter().step_by(4).copied().collect();
    let track = PulseTrack {
        beats: beats.clone(),
        downbeats,
    };
    let candidates = PulseCandidates {
        adaptive: track.clone(),
        meter: track.clone(),
        guarded: track,
    };
    let notes: Vec<_> = beats
        .iter()
        .take(32)
        .map(|t| PerformanceNote {
            pitch: 60,
            velocity: 80,
            start_seconds: *t,
            end_seconds: t + 0.25,
        })
        .collect();
    let mut view = vec![[-5.0, -5.0]; 850];
    for (i, t) in beats.iter().enumerate() {
        let frame = (t * 50.0) as usize;
        view[frame][0] = 5.0;
        if i % 4 == 0 {
            view[frame][1] = 5.0;
        }
    }
    let grid = infer_meter_grid(&candidates, &notes, &vec![view; 7]).unwrap();
    assert_eq!(
        (grid.signatures[0].numerator, grid.signatures[0].denominator),
        (4, 4)
    );
    assert!((grid.grid.position(2.0).unwrap() - 4.0).abs() < 1e-9);
    assert_eq!(grid.pickup_quarters, 0.0);
}
