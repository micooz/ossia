use super::{corroborated_count_changes, stable_count_changes};

#[test]
fn requires_stable_counts_and_independent_change_evidence() {
    let beats: Vec<_> = (0..100).map(|i| i as f64).collect();
    let mut downbeats: Vec<_> = (0..=24).step_by(3).map(|i| i as f64).collect();
    downbeats.extend((28..=60).step_by(4).map(|i| i as f64));
    let candidates = stable_count_changes(&beats, &downbeats, 8).unwrap();
    assert_eq!(candidates, vec![24, 28]);
    let mut evidence = vec![0.0; beats.len()];
    assert!(corroborated_count_changes(&candidates, &evidence)
        .unwrap()
        .is_empty());
    evidence[25] = 0.46;
    assert_eq!(
        corroborated_count_changes(&candidates, &evidence).unwrap(),
        vec![24]
    );
}

#[test]
fn keeps_the_adaptive_candidate_without_compound_evidence() {
    use super::{choose_pulses, PulseChoice};
    use crate::{PerformanceNote, PulseCandidates, PulseTrack};
    let beats: Vec<_> = (0..=16).map(|i| i as f64 * 0.5).collect();
    let notes: Vec<_> = beats
        .iter()
        .map(|time| PerformanceNote {
            pitch: 60,
            velocity: 80,
            start_seconds: *time,
            end_seconds: time + 0.1,
        })
        .collect();
    let track = PulseTrack {
        beats,
        downbeats: vec![],
    };
    let candidates = PulseCandidates {
        adaptive: track.clone(),
        meter: track.clone(),
        guarded: track,
    };
    assert_eq!(
        choose_pulses(&candidates, &notes).unwrap(),
        (PulseChoice::Adaptive, false)
    );
    let empty = PulseTrack {
        beats: vec![],
        downbeats: vec![],
    };
    let invalid = PulseCandidates {
        adaptive: empty.clone(),
        meter: empty.clone(),
        guarded: empty,
    };
    assert!(choose_pulses(&invalid, &notes).is_err());
}

#[test]
fn selects_slower_compound_candidate_when_fast_pulses_are_subdivisions() {
    use super::{choose_pulses, PulseChoice};
    use crate::{PerformanceNote, PulseCandidates, PulseTrack};
    let fast: Vec<_> = (0..=72).map(|i| i as f64 * 0.2).collect();
    let slow: Vec<_> = fast.iter().step_by(3).copied().collect();
    let notes: Vec<_> = fast
        .iter()
        .map(|time| PerformanceNote {
            pitch: 60,
            velocity: 80,
            start_seconds: *time,
            end_seconds: time + 0.1,
        })
        .collect();
    let fast_track = PulseTrack {
        beats: fast,
        downbeats: vec![],
    };
    let candidates = PulseCandidates {
        adaptive: fast_track.clone(),
        meter: PulseTrack {
            beats: slow,
            downbeats: vec![],
        },
        guarded: fast_track,
    };
    assert_eq!(
        choose_pulses(&candidates, &notes).unwrap(),
        (PulseChoice::Meter, true)
    );
    let mut misaligned = candidates;
    for beat in &mut misaligned.meter.beats {
        *beat += 0.1;
    }
    assert_eq!(
        choose_pulses(&misaligned, &notes).unwrap(),
        (PulseChoice::Adaptive, false)
    );
}

#[test]
fn repairs_missing_beats_only_when_two_decoders_agree() {
    use super::{binary_choice, PulseChoice};
    use crate::{PulseCandidates, PulseTrack};
    let beats: Vec<_> = (0..=48).map(|i| i as f64 * 0.5).collect();
    let complete = PulseTrack {
        downbeats: beats.iter().step_by(4).copied().collect(),
        beats,
    };
    let mut candidates = PulseCandidates {
        adaptive: complete.clone(),
        guarded: complete.clone(),
        meter: complete,
    };
    candidates.adaptive.beats.remove(33);
    assert_eq!(binary_choice(&candidates), PulseChoice::Adaptive);
    candidates.adaptive.beats.remove(17);
    candidates.adaptive.beats.remove(9);
    assert_eq!(binary_choice(&candidates), PulseChoice::Guarded);
    candidates.meter.beats.remove(17);
    assert_eq!(binary_choice(&candidates), PulseChoice::Adaptive);
}

#[test]
fn does_not_replace_a_sustained_tempo_change_with_a_denser_grid() {
    use super::{binary_choice, PulseChoice};
    use crate::{PulseCandidates, PulseTrack};
    let beats: Vec<_> = (0..=64).map(|i| 0.4 * i as f64).collect();
    let regular = PulseTrack {
        downbeats: beats.iter().step_by(4).copied().collect(),
        beats,
    };
    let mut changing = regular.clone();
    changing.beats = regular
        .beats
        .iter()
        .enumerate()
        .filter_map(|(i, &t)| ((i <= 44 && i != 7 && i != 15) || i % 2 == 0).then_some(t))
        .collect();
    let candidates = PulseCandidates {
        adaptive: changing,
        meter: regular.clone(),
        guarded: regular,
    };
    assert_eq!(binary_choice(&candidates), PulseChoice::Adaptive);
}
