use super::*;

fn pattern(beats: Vec<f64>, count: usize) -> PulseTrack {
    let downbeats = beats.iter().step_by(count).copied().collect();
    PulseTrack { beats, downbeats }
}

#[test]
fn an_octave_of_tempo_change_alone_does_not_create_pulses() {
    let beats: Vec<_> = (0..=96).map(|i| i as f64 * 0.4).collect();
    let mut sparse = beats.clone();
    sparse.retain(|t| !(9.6..19.2).contains(t) || ((t / 0.4).round() as usize).is_multiple_of(2));
    let primary = pattern(sparse.clone(), 4);
    let dense = pattern(beats.clone(), 4);
    let mut candidates = PulseCandidates {
        adaptive: primary.clone(),
        meter: dense.clone(),
        guarded: dense,
    };
    let views = vec![vec![[5.; 2]; 2000]; 7];
    // Two decoders propose additional beats but there are no performed attacks.
    assert!(propose(&primary, &candidates, &sparse, &views).is_none());
    candidates.guarded = primary.clone();
    assert!(propose(&primary, &candidates, &beats, &views).is_none());
    // A regular slow track is never replaced just for having subdivisions.
    let slow = pattern(beats.iter().step_by(2).copied().collect(), 2);
    candidates.guarded = candidates.meter.clone();
    assert!(propose(&slow, &candidates, &beats, &views).is_none());
}

#[test]
fn discard_unconfirmed_subdivisions_but_never_a_marked_bar() {
    let beats: Vec<_> = (0..=48).map(|i| i as f64 * 0.5).collect();
    let normal = pattern(beats.clone(), 4);
    let mut fast = normal.clone();
    fast.beats.extend((12..24).map(|i| i as f64 * 0.5 + 0.25));
    fast.beats.sort_by(f64::total_cmp);
    let candidates = PulseCandidates {
        adaptive: fast.clone(),
        meter: normal.clone(),
        guarded: normal,
    };
    let views = vec![vec![[-6.; 2]; 1250]; 7];
    assert_eq!(propose(&fast, &candidates, &beats, &views).unwrap(), beats);
    fast.downbeats.push(8.25);
    fast.downbeats.sort_by(f64::total_cmp);
    let protected =
        propose(&fast, &candidates, &beats, &views).unwrap_or_else(|| fast.beats.clone());
    assert!(protected.contains(&8.25));
}

#[test]
fn uniform_triplets_or_a_single_view_cannot_prove_a_turn() {
    let beats: Vec<_> = (0..=100).map(|i| i as f64 * 0.6).collect();
    let times: Vec<_> = (0..=300).map(|i| i as f64 * 0.2).collect();
    let mut views = vec![vec![[-5.; 2]; 3100]; 7];
    for i in 0..100 {
        if (i < 40 && i % 2 == 0) || (i >= 40 && (i - 40) % 3 == 0) {
            views[3][i * 30][1] = 5.;
        }
    }
    assert!(compound_turns(&beats, &times, &views).is_empty());
    let consistent = vec![views[3].clone(); 7];
    assert!(compound_turns(&beats, &beats, &consistent).is_empty());
    assert_eq!(compound_turns(&beats, &times, &consistent), [(40, 2, 3)]);
}
