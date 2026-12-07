use crate::{decode_pulses, PerformanceNote};
#[test]
fn validates_inputs_and_decodes_regular_model_peaks() {
    let raw: Vec<_> = (1..=20).map(|i| i as f64 * 0.5).collect();
    let down: Vec<_> = raw.iter().step_by(4).copied().collect();
    let notes: Vec<_> = raw
        .iter()
        .map(|t| PerformanceNote {
            pitch: 60,
            velocity: 90,
            start_seconds: *t,
            end_seconds: t + 0.2,
        })
        .collect();
    let mut view = vec![[-6.0, -6.0]; 550];
    for (i, t) in raw.iter().enumerate() {
        let frame = (t * 50.0) as usize;
        view[frame][0] = 6.0;
        if i % 4 == 0 {
            view[frame][1] = 6.0;
        }
    }
    let views = vec![view; 7];
    let decoded = decode_pulses(&raw, &down, &views, &notes).unwrap();
    assert!(decoded.adaptive.beats.len() >= 19);
    assert!(decoded.adaptive.beats.windows(2).all(|p| p[0] < p[1]));
    assert!(decoded
        .adaptive
        .downbeats
        .iter()
        .all(|t| decoded.adaptive.beats.contains(t)));
    assert!(decode_pulses(&raw, &down, &views[..6], &notes).is_err());
    let mut reversed = notes.clone();
    reversed.reverse();
    assert!(decode_pulses(&raw, &down, &views, &reversed).is_err());
}
