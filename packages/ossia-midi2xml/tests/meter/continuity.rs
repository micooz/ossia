use super::*;
use crate::PulseTrack;

#[test]
fn brief_meter_returns_need_evidence_inside_the_phrase() {
    for (outer, inner) in [(0, 1), (1, 0), (3, 4), (4, 3)] {
        for length in [3, 4, 8] {
            let mut pulse = 0;
            let mut bars = Vec::new();
            for (template, count) in [(outer, 8), (inner, length), (outer, 9)] {
                for _ in 0..count {
                    bars.push(MeterBar { pulse, template });
                    pulse += METERS[template].0;
                }
            }
            let beats: Vec<_> = (0..pulse).map(|i| i as f64 * 0.5).collect();
            for (acoustic, played) in [(true, false), (false, true), (false, false)] {
                let mut notes = vec![];
                let mut view = vec![[-5.; 2]; pulse * 25];
                for (i, &time) in beats.iter().enumerate() {
                    let bar = bars.iter().any(|b| b.pulse == i);
                    let shared = bars[8].pulse == i || bars[8 + length].pulse == i;
                    view[i * 25] = [5., if shared || (acoustic && bar) { 5. } else { -5. }];
                    notes.push(PerformanceNote {
                        pitch: if bar && played { 42 } else { 64 },
                        velocity: 75,
                        start_seconds: time,
                        end_seconds: time + 0.2,
                    });
                }
                let rejected = unsupported(&bars, &beats, &notes, &vec![view; 7]);
                if acoustic || played || length > 4 {
                    assert!(rejected.is_empty());
                } else {
                    assert_eq!(rejected, [(8, 8 + length)]);
                }
            }
        }
    }
}

#[test]
fn a_real_slowdown_or_a_single_decoder_cannot_fill_a_gap() {
    let beats: Vec<_> = (0..=80).map(|i| i as f64 * 0.4).collect();
    let full = PulseTrack {
        beats: beats.clone(),
        downbeats: vec![],
    };
    for range in [20..44, 20..81, 0..44] {
        let reduced: Vec<_> = beats
            .iter()
            .enumerate()
            .filter(|(i, _)| !range.contains(i) || i % 2 == 0)
            .map(|(_, t)| *t)
            .collect();
        let slow = PulseTrack {
            beats: reduced.clone(),
            downbeats: vec![],
        };
        let mut tracks = PulseCandidates {
            adaptive: slow.clone(),
            meter: full.clone(),
            guarded: slow,
        };
        assert!(fill_gaps(&reduced, &tracks, &beats).is_none());
        tracks.guarded = full.clone();
        assert!(fill_gaps(&reduced, &tracks, &reduced).is_none());
        if range.start == 0 || range.end == 81 {
            assert!(fill_gaps(&reduced, &tracks, &beats).is_none());
        } else {
            assert_eq!(fill_gaps(&reduced, &tracks, &beats).unwrap(), beats);
        }
    }
}
