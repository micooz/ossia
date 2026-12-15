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

#[test]
fn compound_grouping_preserves_tempo_pickup_and_subdivisions() {
    // The same dotted-quarter pulse can belong to two, three or four-pulse bars.
    // Vary tempo and lead-in independently of the accent pattern.
    for (step, lead, pickup) in [(24, 10, 0), (42, 72, 0), (30, 22, 1)] {
        for (count, expected) in [(2, 6), (3, 9), (4, 12)] {
            let frame = |i: usize| lead + i * step + i / 6;
            let beats: Vec<_> = (0..=48).map(|i| frame(i) as f64 / 50.0).collect();
            let track = PulseTrack {
                beats: beats.clone(),
                downbeats: beats.iter().skip(pickup).step_by(count).copied().collect(),
            };
            let candidates = PulseCandidates {
                adaptive: track.clone(),
                meter: track.clone(),
                guarded: track,
            };
            let mut view = vec![[-6.0, -6.0]; frame(49)];
            let mut notes = Vec::new();
            for i in 0..48 {
                view[frame(i)][0] = 6.0;
                if i % count == pickup {
                    view[frame(i)][1] = 6.0;
                }
                for sub in 0..3 {
                    let start = beats[i] + (beats[i + 1] - beats[i]) * (sub as f64 / 3.0);
                    notes.push(PerformanceNote {
                        pitch: 60 + sub,
                        velocity: 80,
                        start_seconds: start,
                        end_seconds: start + 0.1,
                    });
                }
            }
            let grid = infer_meter_grid(&candidates, &notes, &vec![view; 7]).unwrap();
            assert_eq!(grid.signatures.len(), 1);
            assert_eq!(
                (grid.signatures[0].numerator, grid.signatures[0].denominator),
                (expected, 8)
            );
            assert_eq!(grid.pickup_quarters, 1.5 * pickup as f64);
            for (i, t) in beats.iter().enumerate() {
                assert!((grid.grid.position(*t).unwrap() - 1.5 * i as f64).abs() < 1e-6);
            }
        }
    }
}

#[test]
fn an_extra_pulse_between_stable_bars_does_not_shift_later_downbeats() {
    for count in [2, 3, 4] {
        let beats: Vec<_> = (0..=count * 16 + 1).map(|i| i as f64 * 0.5).collect();
        let downbeats: Vec<_> = (0..=16)
            .map(|i| beats[i * count + usize::from(i >= 8)])
            .collect();
        let track = PulseTrack {
            beats: beats.clone(),
            downbeats: downbeats.clone(),
        };
        let candidates = PulseCandidates {
            adaptive: track.clone(),
            meter: track.clone(),
            guarded: track,
        };
        let mut view = vec![[-5.0, -5.0]; beats.len() * 25];
        let mut notes = Vec::new();
        for (i, t) in beats.iter().enumerate() {
            view[i * 25][0] = 5.0;
            if downbeats.contains(t) {
                view[i * 25][1] = 5.0;
            }
            notes.push(PerformanceNote {
                pitch: 62,
                velocity: 80,
                start_seconds: *t,
                end_seconds: t + 0.2,
            });
        }
        let views = vec![view; 7];
        if count < 4 {
            let intact = infer_meter_grid(&candidates, &notes, &views).unwrap();
            assert_eq!(
                intact.grid.position(downbeats[8]).unwrap(),
                (8 * count + 1) as f64
            );
        }
        notes.remove(8 * count);
        let result = infer_meter_grid(&candidates, &notes, &views).unwrap();
        assert_eq!(result.signatures.len(), 1);
        for (i, t) in downbeats.iter().enumerate() {
            assert_eq!(result.grid.position(*t).unwrap(), (i * count) as f64);
        }
    }
}

// The decoding path follows the subdivisions. Only the activation views
// and the performed attacks distinguish the main pulse from its divisions.
fn layered_grid(
    division: usize,
    frames: usize,
    lead: usize,
    mixed: bool,
    strong_views: usize,
) -> crate::MeterGrid {
    let mut notes = Vec::new();
    let mut beats = Vec::new();
    let mut views = vec![vec![[-6.0; 2]; (50 * division + lead) * frames]; 7];
    for i in 0..=48 * division + lead {
        let frame = (i + 1) * frames + i / 9;
        let t = frame as f64 / 50.0;
        beats.push(t);
        let main = i >= lead && (i - lead).is_multiple_of(division);
        for (j, view) in views.iter_mut().enumerate() {
            view[frame][0] = if main || j.abs_diff(3) > strong_views / 2 {
                5.0
            } else {
                -4.0
            };
            if main && ((i - lead) / division).is_multiple_of(4) {
                view[frame][1] = 6.0;
            }
        }
        let steps = if mixed && (i / division) % 4 < 2 {
            3
        } else {
            1
        };
        for j in 0..steps {
            let start = t + (j * frames) as f64 / (steps * 50) as f64;
            notes.push(PerformanceNote {
                pitch: 52 + (i % 9 + j) as u8,
                velocity: 80,
                start_seconds: start,
                end_seconds: start + frames as f64 / (steps * 55) as f64,
            });
        }
    }
    let track = PulseTrack {
        downbeats: beats
            .iter()
            .skip(lead)
            .step_by(division * 4)
            .copied()
            .collect(),
        beats,
    };
    infer_meter_grid(
        &PulseCandidates {
            adaptive: track.clone(),
            meter: track.clone(),
            guarded: track,
        },
        &notes,
        &views,
    )
    .unwrap()
}

#[test]
fn double_pulse_with_mixed_halves_and_triplets_stays_in_simple_meter() {
    for frames in [15, 25, 32] {
        for pickup in [0, 1] {
            let result = layered_grid(2, frames, pickup, true, 3);
            assert_eq!(result.signatures.len(), 1);
            let sig = &result.signatures[0];
            assert_eq!((sig.numerator, sig.denominator), (4, 4));
            assert_eq!(result.pickup_quarters, pickup as f64 * 0.5);
            let end = ((97 + pickup) * frames + (96 + pickup) / 9) as f64 / 50.0;
            assert!(
                (result.grid.position(end).unwrap() - 48.0 - result.pickup_quarters).abs() < 1e-6
            );
        }
    }
}

#[test]
fn three_fast_pulses_per_beat_can_share_a_compound_pulse() {
    for frames in [12, 18] {
        let result = layered_grid(3, frames, 0, false, 3);
        let sig = &result.signatures[0];
        assert_eq!((sig.numerator, sig.denominator), (12, 8));
        let end = (145 * frames + 144 / 9) as f64 / 50.0;
        assert!((result.grid.position(end).unwrap() - 72.0).abs() < 1e-6);
    }
}

#[test]
fn one_activation_view_cannot_halve_the_pulse() {
    let result = layered_grid(2, 20, 0, false, 1);
    let end = (97 * 20 + 96 / 9) as f64 / 50.0;
    assert!((result.grid.position(end).unwrap() - 96.0).abs() < 1e-6);
}

#[test]
fn offbeat_attacks_alone_cannot_override_the_notated_pulse() {
    let beats: Vec<_> = (0..=80).map(|i| i as f64 * 0.4).collect();
    let mut notes = Vec::new();
    let mut view = vec![[-6.0; 2]; 1650];
    for (i, &t) in beats.iter().enumerate() {
        if i % 2 == 0 {
            view[i * 20][0] = 5.0;
        }
        if i % 4 == 0 {
            view[i * 20][1] = 5.0;
        }
        if i % 2 == 1 || i % 8 == 0 {
            notes.push(PerformanceNote {
                pitch: 67,
                velocity: 90,
                start_seconds: t,
                end_seconds: t + 0.15,
            });
        }
    }
    let track = PulseTrack {
        downbeats: beats.iter().step_by(4).copied().collect(),
        beats,
    };
    let tracks = PulseCandidates {
        adaptive: track.clone(),
        meter: track.clone(),
        guarded: track,
    };
    let result = infer_meter_grid(&tracks, &notes, &vec![view; 7]).unwrap();
    assert_eq!(result.grid.position(32.0).unwrap(), 80.0);
}

#[test]
fn recurring_straight_beats_and_triplet_runs_can_share_a_simple_bar() {
    let beats: Vec<_> = (0..=48).map(|i| i as f64 * 0.6).collect();
    let mut notes = Vec::new();
    let mut view = vec![[-6.0; 2]; 1500];
    for (i, &t) in beats.iter().enumerate() {
        view[i * 30][0] = 6.0;
        if i % 4 == 0 {
            view[i * 30][1] = 6.0;
        }
        let slots = if i % 4 < 2 { 2 } else { 3 };
        for j in 0..slots {
            let start = t + 0.6 * j as f64 / slots as f64;
            notes.push(PerformanceNote {
                pitch: 68 + j as u8,
                velocity: 84,
                start_seconds: start,
                end_seconds: start + 0.5 / slots as f64,
            });
        }
    }
    let track = PulseTrack {
        downbeats: beats.iter().step_by(4).copied().collect(),
        beats,
    };
    let tracks = PulseCandidates {
        adaptive: track.clone(),
        meter: track.clone(),
        guarded: track,
    };
    let result = infer_meter_grid(&tracks, &notes, &vec![view; 7]).unwrap();
    assert_eq!(result.signatures.len(), 1);
    assert_eq!(
        (
            result.signatures[0].numerator,
            result.signatures[0].denominator
        ),
        (4, 4)
    );
}

#[test]
fn a_slower_decoder_cannot_explain_strong_barlines_between_its_beats() {
    for (division, count) in [(2, 3), (3, 4)] {
        let beats: Vec<_> = (0..=96).map(|i| i as f64 * 0.32).collect();
        let mut view = vec![[-6.0; 2]; 1600];
        let mut notes = Vec::new();
        for (i, &time) in beats.iter().enumerate() {
            view[i * 16][0] = 5.0;
            if i % count == 0 {
                view[i * 16][1] = 5.0;
            }
            notes.push(PerformanceNote {
                pitch: 70 + (i % 3) as u8,
                velocity: 85,
                start_seconds: time,
                end_seconds: time + 0.27,
            });
        }
        let slow = PulseTrack {
            beats: beats.iter().step_by(division).copied().collect(),
            downbeats: beats.iter().step_by(division * 2).copied().collect(),
        };
        let fast = PulseTrack {
            downbeats: beats.iter().step_by(count).copied().collect(),
            beats,
        };
        let candidates = PulseCandidates {
            adaptive: slow.clone(),
            meter: fast,
            guarded: slow,
        };
        let grid = infer_meter_grid(&candidates, &notes, &vec![view.clone(); 7]).unwrap();
        assert_eq!(grid.signatures[0].numerator as usize, count);
        assert_eq!(grid.signatures[0].denominator, 4);
        assert!((grid.grid.position(30.72).unwrap() - 96.0).abs() < 1e-6);

        // Keep the same candidate labels and MIDI, but remove model
        // support for the intervening barlines. The slower interpretation
        // is equally plausible and must not be displaced by attack density.
        for (i, frame) in view.iter_mut().step_by(16).enumerate() {
            frame[1] = if i.is_multiple_of(division * 2) {
                5.0
            } else {
                -6.0
            };
        }
        let unchanged = infer_meter_grid(&candidates, &notes, &vec![view; 7]).unwrap();
        let expected = if division == 2 { (2, 4) } else { (6, 8) };
        let sig = &unchanged.signatures[0];
        assert_eq!((sig.numerator, sig.denominator), expected);
        assert!((unchanged.grid.position(30.72).unwrap() - 48.0).abs() < 1e-6);
    }
}

#[test]
fn different_performance_tempos_recover_the_same_written_half_beats_and_triplets() {
    for step in [15, 24, 30] {
        let mut view = vec![[-5.0; 2]; 66 * step];
        let mut notes = Vec::new();
        let mut beats = Vec::new();
        let mut expected = Vec::new();
        for i in 0..=64 {
            let frame = (i + 1) * step;
            beats.push(frame as f64 / 50.0);
            if i % 2 == 0 {
                view[frame][0] = 5.0;
            }
            if i % 8 == 0 {
                view[frame][1] = 5.0;
            }
            if i == 64 {
                break;
            }
            let slots = if i % 8 < 4 { 1 } else { 3 };
            for j in 0..slots {
                let onset = (frame + j * step / slots) as f64 / 50.0;
                let duration = step as f64 / (50 * slots) as f64;
                notes.push(PerformanceNote {
                    pitch: 68 + (i % 4 + j) as u8,
                    velocity: 84,
                    start_seconds: onset,
                    end_seconds: onset + 0.95 * duration,
                });
                expected.push(((i * 240 + j * 240 / slots) as u64, (240 / slots) as u64));
            }
        }
        let track = PulseTrack {
            downbeats: beats.iter().step_by(8).copied().collect(),
            beats,
        };
        let tracks = PulseCandidates {
            adaptive: track.clone(),
            meter: track.clone(),
            guarded: track,
        };
        let result = infer_meter_grid(&tracks, &notes, &vec![view; 7]).unwrap();
        let (quantized, _) = crate::quantize_piano_performance(
            &result.grid,
            &notes,
            &[],
            None,
            &result.signatures,
            0,
        )
        .unwrap();
        let mut actual: Vec<_> = quantized
            .notes
            .iter()
            .map(|n| (n.start_tick, n.end_tick - n.start_tick))
            .collect();
        actual.sort_unstable();
        assert_eq!(actual, expected);
    }
}

#[test]
fn alternating_downbeats_distinguish_four_from_two_without_changing_the_pulse() {
    for (frames, pickup) in [(16, 0), (25, 1), (48, 0)] {
        let beats: Vec<_> = (0..=64 + pickup)
            .map(|i| (i * frames + i / 5) as f64 / 50.0)
            .collect();
        let track = PulseTrack {
            beats: beats.clone(),
            downbeats: beats.iter().skip(pickup).step_by(2).copied().collect(),
        };
        let candidates = PulseCandidates {
            adaptive: track.clone(),
            meter: track.clone(),
            guarded: track,
        };
        for (chords, contrast, expected) in [
            (true, true, 4),
            (true, false, 2),
            (false, true, 2),
            (false, false, 2),
        ] {
            let mut view = vec![[-6.0; 2]; 68 * frames];
            let mut notes = Vec::new();
            for (i, &t) in beats.iter().enumerate() {
                let frame = i * frames + i / 5;
                let phase = (i + 4 - pickup) % 4;
                view[frame][0] = 5.0;
                if phase % 2 == 0 {
                    view[frame][1] = if contrast && phase == 2 { 1.0 } else { 2.0 };
                }
                let size = if chords && phase == 0 { 3 } else { 1 };
                for j in 0..size {
                    notes.push(PerformanceNote {
                        pitch: 60 + 4 * j,
                        velocity: 70,
                        start_seconds: t + 0.005 * f64::from(j),
                        end_seconds: t + 0.25,
                    });
                }
            }
            let result = infer_meter_grid(&candidates, &notes, &vec![view; 7]).unwrap();
            assert_eq!(result.signatures.len(), 1);
            assert_eq!(result.signatures[0].numerator, expected);
            assert_eq!(result.signatures[0].denominator, 4);
            assert_eq!(result.pickup_quarters, pickup as f64);
            for (i, &t) in beats.iter().enumerate() {
                assert!((result.grid.position(t).unwrap() - i as f64).abs() < 1e-6);
            }
        }
    }
}

#[test]
fn recurring_chord_accents_recover_a_pulse_that_drifted_into_subdivisions() {
    for (count, division, pickup) in [(3, 2, 1), (4, 2, 0), (2, 3, 1), (3, 3, 0)] {
        let steps = count * 10 + pickup;
        let mut notes = vec![];
        let mut times = vec![0.1];
        for i in 0..steps {
            let start = times[i];
            let duration = 0.58 + i as f64 * 0.003;
            times.push(start + duration);
            for k in 0..division {
                let size = if k != 0 {
                    1
                } else if i % count == pickup {
                    4
                } else {
                    2
                };
                let t = start + duration * k as f64 / division as f64;
                for j in 0..size {
                    notes.push(PerformanceNote {
                        pitch: 55 + 5 * j,
                        velocity: 70,
                        start_seconds: t + 0.003 * f64::from(j),
                        end_seconds: t + 0.1,
                    });
                }
            }
        }
        let mut view = vec![[-5.0; 2]; (times[steps] * 50.0) as usize + 20];
        for &t in &times {
            view[(t * 50.0).round() as usize][0] = 5.0;
        }
        let mut drift = times[..steps / 2].to_vec();
        for pair in times[steps / 2..].windows(2) {
            drift.extend([pair[0], (pair[0] + pair[1]) / 2.0]);
        }
        let track = PulseTrack {
            downbeats: drift.iter().step_by(2).copied().collect(),
            beats: drift,
        };
        let candidates = PulseCandidates {
            adaptive: track.clone(),
            meter: track,
            guarded: PulseTrack {
                beats: times.clone(),
                downbeats: vec![],
            },
        };
        let grid = infer_meter_grid(&candidates, &notes, &vec![view; 7]).unwrap();
        let unit = division as f64 / 2.0;
        assert_eq!(grid.signatures.len(), 1);
        let sig = grid.signatures[0];
        assert_eq!(
            (sig.numerator, sig.denominator),
            if division == 2 {
                (count as u8, 4)
            } else {
                (3 * count as u8, 8)
            }
        );
        assert_eq!(grid.pickup_quarters, pickup as f64 * unit);
        assert!((grid.grid.position(times[steps]).unwrap() - steps as f64 * unit).abs() < 1e-6);
    }
}

#[test]
fn an_isolated_early_downbeat_cannot_erase_a_pickup() {
    for count in 2..=4 {
        let beats: Vec<_> = (0..=16 * count + 1).map(|i| i as f64 * 0.5).collect();
        let mut downbeats = vec![0.0];
        downbeats.extend(beats.iter().skip(1).step_by(count).copied());
        let mut view = vec![[-6.0; 2]; 25 * beats.len()];
        let mut notes = vec![];
        for (i, &t) in beats.iter().enumerate() {
            view[25 * i][0] = 6.0;
            if i % count == 1 {
                view[25 * i][1] = 6.0;
            }
            notes.push(PerformanceNote {
                pitch: 60,
                velocity: 80,
                start_seconds: t,
                end_seconds: t + 0.2,
            });
        }
        let track = PulseTrack { beats, downbeats };
        let candidates = PulseCandidates {
            adaptive: track.clone(),
            meter: track.clone(),
            guarded: track,
        };
        let meter = infer_meter_grid(&candidates, &notes, &vec![view; 7]).unwrap();
        assert_eq!(meter.pickup_quarters, 1.0);
        assert_eq!(meter.signatures[0].numerator, count as u8);
    }
}

#[test]
fn recurring_bass_and_velocity_disambiguate_bar_and_pulse_level_together() {
    // All subdivisions look like equally good beats to the model. A bass entry
    // marks each bar, and played accents separate beats from subdivisions.
    for (division, count, pickup) in [(2, 3, 1), (2, 4, 2), (3, 2, 1), (3, 3, 0), (1, 4, 1)] {
        for step in [12, 18] {
            let n = division * (count * 12 + pickup);
            let frame = |i: usize| 30 + step * i + i / 5;
            let beats: Vec<_> = (0..=n).map(|i| frame(i) as f64 / 50.0).collect();
            let mut view = vec![[-5.0; 2]; frame(n + 1)];
            let mut notes = Vec::new();
            for (i, &t) in beats.iter().enumerate() {
                let main = i % division == 0;
                let bar = i % (division * count) == pickup * division;
                view[frame(i)] = [5.0, if bar && i % 5 != 0 { 2.0 } else { -2.0 }];
                notes.push(PerformanceNote {
                    pitch: if bar { 40 } else { 65 },
                    velocity: if main { 86 } else { 48 },
                    start_seconds: t,
                    end_seconds: t + 0.12,
                });
            }
            let track = PulseTrack {
                downbeats: beats.iter().step_by(2).copied().collect(),
                beats: beats.clone(),
            };
            let candidates = PulseCandidates {
                adaptive: track.clone(),
                meter: track.clone(),
                guarded: track,
            };
            let grid = infer_meter_grid(&candidates, &notes, &vec![view; 7]).unwrap();
            let unit = if division == 3 { 1.5 } else { 1.0 };
            let expected = if division == 3 {
                (count as u8 * 3, 8)
            } else {
                (count as u8, 4)
            };
            let sig = grid.signatures[0];
            assert_eq!(
                (sig.numerator, sig.denominator),
                expected,
                "{division} {count} {pickup}"
            );
            assert_eq!(grid.pickup_quarters, pickup as f64 * unit);
            assert!(
                (grid.grid.position(beats[division * count]).unwrap() - count as f64 * unit).abs()
                    < 1e-6
            );
        }
    }
}

#[test]
fn opening_marks_from_agreeing_tracks_outweigh_a_late_phase_bias() {
    for count in 2..=4 {
        let n = count * 24;
        let beats: Vec<_> = (0..=n).map(|i| i as f64 * 0.48).collect();
        let mut view = vec![[-5.0; 2]; 24 * (n + 1)];
        let mut notes = Vec::new();
        for (i, &t) in beats.iter().enumerate() {
            view[i * 24] = [
                5.0,
                if i % count == usize::from(i >= count * 8) {
                    4.0
                } else {
                    -4.0
                },
            ];
            notes.push(PerformanceNote {
                pitch: 60,
                velocity: 72,
                start_seconds: t,
                end_seconds: t + 0.2,
            });
        }
        let track = PulseTrack {
            downbeats: beats.iter().step_by(count).copied().collect(),
            beats: beats.clone(),
        };
        let mut noisy = track.clone();
        noisy.downbeats = beats
            .iter()
            .enumerate()
            .filter(|(i, _)| *i % count == usize::from(*i >= count * 8))
            .map(|(_, t)| *t)
            .collect();
        let candidates = PulseCandidates {
            adaptive: noisy,
            meter: track.clone(),
            guarded: track,
        };
        let grid = infer_meter_grid(&candidates, &notes, &vec![view; 7]).unwrap();
        assert_eq!(grid.pickup_quarters, 0.0);
        assert_eq!(grid.signatures[0].numerator, count as u8);
    }
}

#[test]
fn speed_alone_cannot_merge_fast_two_beat_bars() {
    for (frames, contrast, expected) in
        [(9, false, 2), (11, false, 2), (10, true, 2), (24, false, 2)]
    {
        let beats: Vec<_> = (0..=96).map(|i| (i * frames) as f64 / 50.0).collect();
        let mut view = vec![[-6.0; 2]; 97 * frames];
        let mut notes = vec![];
        for (i, &t) in beats.iter().enumerate() {
            view[i * frames] = [5.0, if contrast && i % 2 == 1 { -5.0 } else { 4.0 }];
            notes.push(PerformanceNote {
                pitch: 64,
                velocity: 70,
                start_seconds: t,
                end_seconds: t + 0.09,
            });
        }
        let track = PulseTrack {
            downbeats: beats.iter().step_by(2).copied().collect(),
            beats: beats.clone(),
        };
        let candidates = PulseCandidates {
            adaptive: track.clone(),
            guarded: track.clone(),
            meter: track,
        };
        let grid = infer_meter_grid(&candidates, &notes, &vec![view; 7]).unwrap();
        assert_eq!(grid.signatures[0].numerator, expected);
        assert!((grid.grid.position(beats[60]).unwrap() - 60.0).abs() < 1e-6);
    }
}

#[test]
fn competing_grids_require_both_pulse_and_bar_evidence() {
    let beats: Vec<_> = (0..=64).map(|i| i as f64 * 0.6).collect();
    let mut view = vec![[-5.0; 2]; 65 * 30];
    let notes: Vec<_> = beats
        .iter()
        .enumerate()
        .map(|(i, &t)| {
            view[i * 30] = [5.0, if i % 4 == 0 { 5.0 } else { -5.0 }];
            PerformanceNote {
                pitch: 64,
                velocity: 70,
                start_seconds: t,
                end_seconds: t + 0.22,
            }
        })
        .collect();
    let track = |offset: f64, phase: usize, count: usize| {
        let pulses: Vec<_> = beats
            .iter()
            .enumerate()
            .map(|(i, t)| t + if i % 2 == 1 { offset } else { 0.0 })
            .collect();
        PulseTrack {
            downbeats: pulses.iter().skip(phase).step_by(count).copied().collect(),
            beats: pulses,
        }
    };
    for (guarded, corrected) in [(track(0.0, 0, 4), true), (track(0.10, 0, 4), false)] {
        let candidates = PulseCandidates {
            adaptive: track(0.09, 0, 4),
            meter: track(0.0, 0, 4),
            guarded,
        };
        let grid = infer_meter_grid(&candidates, &notes, &vec![view.clone(); 7]).unwrap();
        let err = (grid.grid.position(beats[1]).unwrap() - 1.0).abs();
        assert_eq!(err < 1e-6, corrected, "{err} {:?}", grid.signatures);
        if corrected {
            assert_eq!(grid.signatures[0].numerator, 4);
        }
    }
    // The note timings are already exact. Re-labelling the same onsets as
    // more frequent bars adds no timing evidence for a meter change.
    let candidates = PulseCandidates {
        adaptive: track(0.0, 0, 4),
        meter: track(0.0, 0, 2),
        guarded: track(0.0, 0, 2),
    };
    let views = vec![view; 7];
    let grid = infer_meter_grid(&candidates, &notes, &views).unwrap();
    assert_eq!(grid.signatures[0].numerator, 4);

    // Two decoders agree on pulses in the lead-in, but both stop before
    // the first attack. Their incomplete paths must not veto a valid grid.
    let early = PulseTrack {
        beats: (0..=64).map(|i| i as f64 * 0.2).collect(),
        downbeats: vec![],
    };
    let candidates = PulseCandidates {
        adaptive: track(0.0, 0, 4),
        meter: early.clone(),
        guarded: early,
    };
    let grid = infer_meter_grid(&candidates, &notes[24..], &views).unwrap();
    assert_eq!(grid.signatures[0].numerator, 4);
}

#[test]
fn written_pulse_follows_sustained_subdivisions_and_preserves_bar_times() {
    // A half-pulse pickup, independent of the written beat unit.
    for (count, frames, divisions, den) in [
        (2, 48, 4, 2),
        (3, 52, 4, 2),
        (4, 44, 4, 2),
        (3, 12, 2, 8),
        (3, 14, 2, 8),
        (3, 48, 1, 4),
        (3, 12, 1, 4),
        (2, 25, 4, 4),
    ] {
        let step = frames as f64 / 50.0;
        let first = 0.8;
        let beats: Vec<_> = (0..=count * 24).map(|i| first + i as f64 * step).collect();
        let track = PulseTrack {
            beats: beats.clone(),
            downbeats: beats.iter().step_by(count).copied().collect(),
        };
        let candidates = PulseCandidates {
            adaptive: track.clone(),
            meter: track.clone(),
            guarded: track,
        };
        let mut view = vec![[-6.0; 2]; 50 + frames * beats.len()];
        let note = |t| PerformanceNote {
            pitch: 64,
            velocity: 65,
            start_seconds: t,
            end_seconds: t + 0.08,
        };
        let mut notes = vec![note(first - step / 2.0)];
        for (i, &t) in beats.iter().enumerate() {
            view[40 + i * frames] = [6.0, if i % count == 0 { 6.0 } else { -6.0 }];
            for j in 0..divisions {
                notes.push(note(t + j as f64 * step / divisions as f64));
            }
        }
        let grid = infer_meter_grid(&candidates, &notes, &vec![view; 7]).unwrap();
        let sig = grid.signatures[0];
        assert_eq!(
            (sig.numerator, sig.denominator),
            (count as u8, den),
            "{count} {frames} {divisions}"
        );
        let unit = 4.0 / f64::from(den);
        assert_eq!(grid.pickup_quarters, unit / 2.0);
        assert!(
            (grid.grid.position(beats[count * 4]).unwrap() - (count as f64 * 4.0 + 0.5) * unit)
                .abs()
                < 1e-6
        );
    }
}

#[test]
fn recurrent_model_bars_can_recover_coarser_subdivided_pulses() {
    // One decoder follows every subdivision. Even the intervening
    // onsets have clear beat peaks. Only the bar cycle distinguishes them.
    for (division, count, lead) in [(2, 3, 1), (3, 2, 0), (3, 4, 1)] {
        let n = (count * 24 + lead) * division;
        let frames = |i: usize| 10 + i * 14 + i / 7;
        let fast: Vec<_> = (0..=n).map(|i| frames(i) as f64 / 50.0).collect();
        let slow: Vec<_> = fast.iter().step_by(division).copied().collect();
        let wrong = PulseTrack {
            beats: fast.clone(),
            downbeats: fast.iter().step_by(2).copied().collect(),
        };
        let correct = PulseTrack {
            beats: slow.clone(),
            downbeats: slow.iter().skip(lead).step_by(count).copied().collect(),
        };
        let tracks = PulseCandidates {
            adaptive: wrong.clone(),
            guarded: wrong,
            meter: correct,
        };
        let mut view = vec![[-6.; 2]; frames(n) + 8];
        let mut notes = vec![];
        for (i, &t) in fast.iter().enumerate() {
            let bar = i % (division * count) == lead * division;
            view[frames(i)] = [5., if bar { 4. } else { -5. }];
            notes.push(PerformanceNote {
                pitch: if bar { 42 } else { 65 },
                velocity: 70,
                start_seconds: t,
                end_seconds: t + 0.1,
            });
        }
        let grid = infer_meter_grid(&tracks, &notes, &vec![view; 7]).unwrap();
        let sig = grid.signatures[0];
        let unit = if division == 3 { 1.5 } else { 1.0 };
        assert_eq!(
            (sig.numerator, sig.denominator),
            if division == 3 {
                ((count * 3) as u8, 8)
            } else {
                (count as u8, 4)
            }
        );
        assert_eq!(grid.pickup_quarters, lead as f64 * unit);
        assert!((grid.grid.position(slow[12]).unwrap() - 12. * unit).abs() < 1e-6);
    }
}

#[test]
fn a_consistent_decoder_can_restore_displaced_beats_and_a_pickup() {
    for count in 2..=4 {
        for pickup in 0..count {
            let beats: Vec<_> = (0..=24 * count + pickup)
                .map(|i| (i * 25 + 10 + i / 4) as f64 / 50.0)
                .collect();
            let shifted: Vec<_> = beats
                .iter()
                .enumerate()
                .map(|(i, &t)| if i % 3 == 0 { t } else { t + 0.12 })
                .collect();
            let track = PulseTrack {
                beats: beats.clone(),
                downbeats: beats.iter().skip(pickup).step_by(count).copied().collect(),
            };
            let displaced = PulseTrack {
                downbeats: shifted.iter().step_by(4).copied().collect(),
                beats: shifted,
            };
            let mut view = vec![[-6.0; 2]; beats.len() * 26 + 20];
            let notes: Vec<_> = beats
                .iter()
                .enumerate()
                .map(|(i, &t)| {
                    view[i * 25 + 10 + i / 4] = [5., if i % count == pickup { 5. } else { -6. }];
                    PerformanceNote {
                        pitch: 64,
                        velocity: 72,
                        start_seconds: t,
                        end_seconds: t + 0.22,
                    }
                })
                .collect();
            let paths = PulseCandidates {
                adaptive: displaced,
                guarded: track.clone(),
                meter: track,
            };
            let grid = infer_meter_grid(&paths, &notes, &vec![view; 7]).unwrap();
            assert_eq!(grid.signatures[0].numerator, count as u8);
            assert_eq!(grid.pickup_quarters, pickup as f64);
            assert!((grid.grid.position(beats[11]).unwrap() - 11.).abs() < 1e-6);
        }
    }
}

#[test]
fn a_sparse_accompaniment_cannot_erase_intervening_strong_bars() {
    let beats: Vec<_> = (0..=96).map(|i| i as f64 * 0.34).collect();
    let mut view = vec![[-6.0; 2]; 1700];
    let mut notes = vec![];
    for (i, &t) in beats.iter().enumerate() {
        view[17 * i] = [6., if i % 2 == 0 { 6. } else { -6. }];
        if i % 2 == 0 {
            notes.push(PerformanceNote {
                pitch: 60,
                velocity: 70,
                start_seconds: t,
                end_seconds: t + 0.5,
            });
        }
    }
    let primary = PulseTrack {
        beats: beats.clone(),
        downbeats: beats.iter().step_by(2).copied().collect(),
    };
    let slow = PulseTrack {
        beats: beats.iter().step_by(2).copied().collect(),
        downbeats: beats.iter().step_by(4).copied().collect(),
    };
    let candidates = PulseCandidates {
        adaptive: primary,
        meter: slow.clone(),
        guarded: slow,
    };
    let grid = infer_meter_grid(&candidates, &notes, &vec![view; 7]).unwrap();
    assert!((grid.grid.position(beats[32]).unwrap() - 32.).abs() < 1e-6);
}

#[test]
fn shifted_bar_marks_recover_after_a_filled_rest() {
    // A decoder invents a pulse during a pause. Its following bar labels
    // are noisy, while the other two agree for the next phrase.
    for count in [2, 3] {
        for step in [19, 31] {
            let break_at = 12 * count;
            let times: Vec<_> = (0..=count * 28 + 1)
                .map(|i| (i * step) as f64 / 50.0)
                .collect();
            let marks: Vec<_> = (0..=28).map(|i| i * count + usize::from(i >= 12)).collect();
            let downbeats: Vec<_> = marks.iter().map(|&i| times[i]).collect();
            let clean = PulseTrack {
                beats: times.clone(),
                downbeats: downbeats.clone(),
            };
            let mut noisy = clean.clone();
            noisy.downbeats.remove(11);
            noisy.downbeats.remove(12);
            let candidates = PulseCandidates {
                adaptive: noisy,
                guarded: clean.clone(),
                meter: clean,
            };
            let mut view = vec![[-5.0; 2]; times.len() * step + 5];
            let mut notes = Vec::new();
            for (i, &t) in times.iter().enumerate() {
                view[i * step] = [5., if marks.contains(&i) { 5. } else { -5. }];
                if i != break_at {
                    notes.push(PerformanceNote {
                        pitch: 60,
                        velocity: 72,
                        start_seconds: t,
                        end_seconds: t + 0.1,
                    });
                }
            }
            let grid = infer_meter_grid(&candidates, &notes, &vec![view; 7]).unwrap();
            assert_eq!(grid.signatures.len(), 1);
            for (i, &t) in downbeats.iter().enumerate() {
                assert!(
                    (grid.grid.position(t).unwrap() - (i * count) as f64).abs() < 1e-6,
                    "count {count}, bar {i}"
                );
            }
        }
    }
}

#[test]
fn recurring_bass_accents_can_change_grouping_without_a_texture_break() {
    for (first, middle) in [(3, 4), (4, 3), (3, 2)] {
        let mut marks = vec![];
        let mut n = 1;
        for count in [first, middle, first] {
            for _ in 0..10 {
                marks.push(n);
                n += count;
            }
        }
        marks.push(n);
        let times: Vec<_> = (0..=n).map(|i| (i * 24 + i / 4) as f64 / 50.0).collect();
        let mut view = vec![[-5.0; 2]; times.len() * 26];
        let mut notes = vec![];
        for (i, &t) in times.iter().enumerate() {
            let bar = marks.contains(&i);
            view[i * 24 + i / 4] = [5., if bar { 3. } else { -4. }];
            notes.push(PerformanceNote {
                pitch: if bar { 40 + (i % 6) as u8 } else { 68 },
                velocity: if bar { 91 } else { 70 },
                start_seconds: t,
                end_seconds: t + 0.2,
            });
        }
        let track = PulseTrack {
            beats: times.clone(),
            downbeats: marks.iter().map(|&i| times[i]).collect(),
        };
        let candidates = PulseCandidates {
            adaptive: track.clone(),
            meter: track.clone(),
            guarded: track,
        };
        let grid = infer_meter_grid(&candidates, &notes, &vec![view; 7]).unwrap();
        let changes: Vec<_> = grid
            .signatures
            .iter()
            .map(|s| (s.tick, s.numerator as usize))
            .collect();
        assert_eq!(
            changes,
            [
                (0, first),
                (marks[10] as u64 * 480, middle),
                (marks[20] as u64 * 480, first)
            ]
        );
        assert_eq!(grid.pickup_quarters, 1.);
    }
}

#[test]
fn a_missing_interior_pulse_before_a_change_does_not_move_the_pickup() {
    let beats: Vec<_> = (0..=101).map(|i| 0.2 + 0.48 * i as f64).collect();
    let mut marks: Vec<_> = (1..49).step_by(4).collect();
    marks.extend((49..=101).step_by(3));
    let mut view = vec![[-5.; 2]; beats.len() * 25];
    let mut notes = vec![];
    for (i, &t) in beats.iter().enumerate() {
        let bar = marks.contains(&i);
        view[10 + i * 24] = [if i == 31 { -5. } else { 5. }, if bar { 4. } else { -4. }];
        if i != 31 {
            notes.push(PerformanceNote {
                pitch: if bar { 44 } else { 72 },
                velocity: 65,
                start_seconds: t,
                end_seconds: t + 0.1,
            });
        }
    }
    let complete = PulseTrack {
        beats: beats.clone(),
        downbeats: marks.iter().map(|&i| beats[i]).collect(),
    };
    let mut missed = complete.clone();
    missed.beats.remove(31);
    let tracks = PulseCandidates {
        adaptive: missed,
        meter: complete.clone(),
        guarded: complete,
    };
    let grid = infer_meter_grid(&tracks, &notes, &vec![view; 7]).unwrap();
    assert_eq!(grid.signatures.len(), 2);
    assert_eq!(grid.signatures[0].numerator, 4);
    assert_eq!(grid.signatures[1].tick, 49 * 480);
    assert_eq!(grid.pickup_quarters, 1.);
    for i in marks {
        assert!((grid.grid.position(beats[i]).unwrap() - i as f64).abs() < 1e-6);
    }
}

#[test]
fn a_local_half_speed_run_recovers_between_two_agreeing_phrases() {
    for count in [2, 3, 4] {
        let steps = 40 * count;
        let frames = |i: usize| 10 + i * 21 + i / 5;
        let beats: Vec<_> = (0..=steps).map(|i| frames(i) as f64 / 50.0).collect();
        let mut view = vec![[-5.0; 2]; frames(steps) + 20];
        let mut notes = vec![];
        for (i, &t) in beats.iter().enumerate() {
            view[frames(i)] = [5., if i % count == 0 { 5. } else { -5. }];
            notes.push(PerformanceNote {
                pitch: 62,
                velocity: 75,
                start_seconds: t,
                end_seconds: t + 0.1,
            });
        }
        let full = PulseTrack {
            beats: beats.clone(),
            downbeats: beats.iter().step_by(count).copied().collect(),
        };
        let mut thin = full.clone();
        thin.beats = beats
            .iter()
            .enumerate()
            .filter(|(j, _)| !(12 * count..24 * count).contains(j) || j % 2 == 0)
            .map(|(_, t)| *t)
            .collect();
        thin.downbeats.retain(|d| thin.beats.contains(d));
        let tracks = PulseCandidates {
            adaptive: thin,
            meter: full.clone(),
            guarded: full,
        };
        let grid = infer_meter_grid(&tracks, &notes, &vec![view; 7]).unwrap();
        assert_eq!(grid.signatures.len(), 1);
        assert_eq!(grid.signatures[0].numerator, count as u8);
        for (i, &t) in beats.iter().enumerate() {
            assert!(
                (grid.grid.position(t).unwrap() - i as f64).abs() < 1e-6,
                "count {count}, pulse {i}"
            );
        }
    }
}

#[test]
fn competing_half_and_third_rate_passages_share_a_bar_clock() {
    for count in 2..=4 {
        for step in [15, 22] {
            let len = 72 * count;
            let frame = |i: usize| 15 + i * step + i / 7;
            let beats: Vec<_> = (0..=len).map(|i| frame(i) as f64 / 50.).collect();
            let mut view = vec![[-6.; 2]; frame(len) + 10];
            let notes: Vec<_> = beats
                .iter()
                .enumerate()
                .map(|(i, &t)| {
                    view[frame(i)] = [5., if i % count == 0 { 5. } else { -5. }];
                    PerformanceNote {
                        pitch: 60,
                        velocity: 73,
                        start_seconds: t,
                        end_seconds: t + 0.12,
                    }
                })
                .collect();
            let complete = PulseTrack {
                downbeats: beats.iter().step_by(count).copied().collect(),
                beats: beats.clone(),
            };
            let mut partial = complete.clone();
            partial.beats = beats
                .iter()
                .enumerate()
                .filter_map(|(i, &t)| {
                    let stride = if (12 * count..24 * count).contains(&i) {
                        2
                    } else if (24 * count..36 * count).contains(&i) {
                        3
                    } else {
                        1
                    };
                    (i % stride == 0).then_some(t)
                })
                .collect();
            partial.downbeats.retain(|d| partial.beats.contains(d));
            let tracks = PulseCandidates {
                adaptive: partial,
                meter: complete.clone(),
                guarded: complete,
            };
            let grid = infer_meter_grid(&tracks, &notes, &vec![view; 7]).unwrap();
            assert_eq!(grid.signatures.len(), 1);
            for (i, &time) in beats.iter().enumerate() {
                assert!(
                    (grid.grid.position(time).unwrap() - i as f64).abs() < 1e-6,
                    "beat {i}, count {count}"
                );
            }
        }
    }
}

#[test]
fn model_phase_and_played_subdivisions_support_a_compound_meter_change() {
    for (a, b) in [(2, 3), (3, 2)] {
        let pivot = a * 16;
        let n = pivot + 18 * b;
        let beats: Vec<_> = (0..=n).map(|i| i as f64 * 0.6).collect();
        let mut notes = vec![];
        let mut view = vec![[-5.0; 2]; 30 * (n + 2)];
        for (i, &t) in beats.iter().enumerate() {
            let bar = if i < pivot {
                i % a == 0
            } else {
                (i - pivot) % b == 0
            };
            view[i * 30] = [5., if bar { 5. } else { -5. }];
            for j in 0..3 {
                let start = t + 0.2 * j as f64;
                notes.push(PerformanceNote {
                    pitch: 64 + j,
                    velocity: 70,
                    start_seconds: start,
                    end_seconds: start + 0.1,
                });
            }
        }
        // One decoder keeps imposing the opening grouping throughout.
        let mut labels = PulseTrack {
            downbeats: beats.iter().step_by(a).copied().collect(),
            beats: beats.clone(),
        };
        let adaptive = labels.clone();
        labels.downbeats = beats
            .iter()
            .enumerate()
            .filter(|(i, _)| {
                if *i < pivot {
                    i % a == 0
                } else {
                    (i - pivot) % b == 0
                }
            })
            .map(|(_, t)| *t)
            .collect();
        let tracks = PulseCandidates {
            adaptive,
            meter: labels.clone(),
            guarded: labels,
        };
        let grid = infer_meter_grid(&tracks, &notes, &vec![view; 7]).unwrap();
        assert_eq!(
            grid.signatures
                .iter()
                .map(|s| (s.tick, s.numerator, s.denominator))
                .collect::<Vec<_>>(),
            [
                (0, (a * 3) as u8, 8),
                ((pivot * 720) as u64, (b * 3) as u8, 8)
            ]
        );
    }
}

#[test]
fn subdivision_changes_require_a_shared_written_clock() {
    for (left, right) in [(2, 3), (3, 2)] {
        for keep_tempo in [true, false] {
            let mut frames = vec![10usize];
            for i in 0..64 {
                let div = if i < 32 { left } else { right };
                let gap = if keep_tempo { 12 * div } else { 30 };
                frames.push(frames[i] + gap);
            }
            let beats: Vec<_> = frames.iter().map(|&f| f as f64 / 50.).collect();
            let mut view = vec![[-5.; 2]; frames[64] + 10];
            let mut notes = vec![];
            for (i, &t) in beats.iter().enumerate() {
                let div = if i < 32 { left } else { right };
                view[frames[i]] = [5., if i % 2 == 0 { 5. } else { -5. }];
                if i == 64 {
                    break;
                }
                for j in 0..div {
                    let s = t + (beats[i + 1] - t) * j as f64 / div as f64;
                    notes.push(PerformanceNote {
                        start_seconds: s,
                        end_seconds: s + 0.1,
                        pitch: 60 + j as u8,
                        velocity: 70,
                    });
                }
            }
            let path = PulseTrack {
                beats: beats.clone(),
                downbeats: beats.iter().step_by(2).copied().collect(),
            };
            let tracks = PulseCandidates {
                adaptive: path.clone(),
                guarded: path.clone(),
                meter: path,
            };
            let grid = infer_meter_grid(&tracks, &notes, &vec![view; 7]).unwrap();
            if keep_tempo {
                let expected = |n| if n == 2 { (2, 4) } else { (6, 8) };
                assert_eq!(
                    grid.signatures
                        .iter()
                        .map(|s| (s.numerator, s.denominator))
                        .collect::<Vec<_>>(),
                    [expected(left), expected(right)]
                );
                assert_eq!(grid.signatures[1].tick, 32 * left as u64 * 240);
                assert!((grid.grid.position(beats[64]).unwrap() - 80.).abs() < 1e-6);
            } else {
                assert_eq!(grid.signatures.len(), 1);
            }
        }
    }
}
