use super::*;

fn record(id: usize, bar: i64, quarter: i64) -> DuetRecord {
    DuetRecord {
        input_id: id,
        pitch: 60,
        bar,
        fields: [256, quarter, 0, 115, 0, 50, 3, 2, 7, 0, 0],
    }
}

#[test]
fn reconstructs_positions_and_inherits_empty_bars() {
    let score = assemble_score(&[record(0, 0, 1), record(1, 2, 2)]).unwrap();
    assert_eq!(score.notes[0].start_tick, 480);
    assert_eq!(score.notes[1].start_tick, 4800);
    assert_eq!(score.notes[1].duration_tick, 480);
    assert_eq!(score.bars.len(), 3);
    assert_eq!(score.bars[1].length_tick, 1920);
    assert_eq!(score.inherited_bars, 1);
}

#[test]
fn rejects_duplicate_ids_and_invalid_attributes() {
    assert!(assemble_score(&[record(0, 0, 0), record(0, 1, 0)]).is_err());
    let mut invalid = record(0, 0, 0);
    invalid.fields[4] = 2;
    assert!(assemble_score(&[invalid]).is_err());
}

#[test]
fn detects_unisons_that_can_be_lost_during_playback() {
    let mut score = assemble_score(&[record(0, 0, 0), record(1, 0, 0)]).unwrap();
    assert!(score.has_overlapping_unisons());
    score.notes[1].staff = 1;
    assert!(!score.has_overlapping_unisons());
    score.notes[1].staff = 0;
    score.notes[1].start_tick = 480;
    assert!(!score.has_overlapping_unisons());
}

#[test]
fn playback_follows_aligned_performance_onsets_across_tempo_changes() {
    let score = assemble_score(&[
        record(2, 0, 2),
        record(0, 0, 0),
        record(1, 0, 1),
        record(3, 0, 3),
    ])
    .unwrap();
    let notes = performance(&[0., 0.75, 1.5, 2.0]);
    assert_eq!(
        score.playback_tempos(&notes).unwrap(),
        [(0, 80), (960, 120)]
    );
}

fn performance(starts: &[f64]) -> Vec<crate::duet::DuetNote> {
    starts
        .iter()
        .map(|&start_seconds| crate::duet::DuetNote {
            pitch: 60,
            velocity: 80,
            start_seconds,
            end_seconds: start_seconds + 0.2,
        })
        .collect()
}

#[test]
fn median_chord_attacks_ignore_grace_notes_and_small_onset_variations() {
    let mut score = assemble_score(&[
        record(0, 0, 0),
        record(1, 0, 1),
        record(2, 0, 1),
        record(3, 0, 1),
        record(4, 0, 2),
        record(5, 0, 3),
    ])
    .unwrap();
    score.notes[4].grace = true;
    let notes = performance(&[0.1, 0.6, 0.725, 0.74, 1.15, 1.975]);
    assert_eq!(score.playback_tempos(&notes).unwrap(), [(0, 96)]);
}

#[test]
fn opening_rests_and_unmeasurable_chords() {
    let mut score = assemble_score(&[record(0, 0, 1), record(1, 0, 2)]).unwrap();
    let notes = performance(&[1.0, 1.5]);
    assert_eq!(
        score.playback_tempos(&notes).unwrap(),
        [(0, 60), (480, 120)]
    );
    score.notes[1].start_tick = 480;
    assert!(score.playback_tempos(&notes).unwrap().is_empty());
    assert!(score.playback_tempos(&notes[..1]).is_err());
}

#[test]
fn long_performances_do_not_accumulate_integer_tempo_rounding_error() {
    let records: Vec<_> = (0..300)
        .map(|i| record(i, i as i64 / 4, i as i64 % 4))
        .collect();
    let score = assemble_score(&records).unwrap();
    let starts: Vec<_> = (0..300).map(|i| i as f64 * 60.0 / 97.4).collect();
    let tempos = score.playback_tempos(&performance(&starts)).unwrap();
    let mut elapsed = 0.;
    for (i, &target) in starts.iter().enumerate() {
        assert!((elapsed - target).abs() <= 0.030);
        let active = tempos.partition_point(|&(tick, _)| tick <= i as u64 * 480) - 1;
        elapsed += 60. / f64::from(tempos[active].1);
    }
}

#[test]
fn a_nearly_simultaneous_pair_cannot_force_a_tempo_spike() {
    let score = assemble_score(&[
        record(0, 0, 0),
        record(1, 0, 1),
        record(2, 0, 2),
        record(3, 0, 3),
    ])
    .unwrap();
    for starts in [[0., 0.5, 0.501, 1.5], [0., 0.999, 1., 1.5]] {
        let tempos = score.playback_tempos(&performance(&starts)).unwrap();
        assert_eq!(tempos, [(0, 120)]);
    }
}

#[test]
fn a_near_zero_attack_does_not_accelerate_through_empty_beats() {
    let mut score = assemble_score(&[record(0, 0, 2), record(1, 0, 3)]).unwrap();
    let notes = performance(&[0.01, 0.51]);
    assert_eq!(score.align_opening(&notes).unwrap(), 0);
    assert_eq!(score.notes[0].start_tick, 0);
    assert_eq!(score.playback_tempos(&notes).unwrap(), [(0, 120)]);
}

#[test]
fn opening_roll_does_not_shift_subsequent_beats() {
    let mut score = assemble_score(&[
        record(0, 0, 0),
        record(1, 0, 0),
        record(2, 0, 0),
        record(3, 0, 1),
        record(4, 0, 2),
        record(5, 0, 3),
    ])
    .unwrap();
    for delay in [0., 0.25, 1.125, 5.] {
        let starts = [0., 0.09, 0.11, 0.5, 1., 1.5].map(|n| n + delay);
        let notes = performance(&starts);
        assert_eq!(score.align_opening(&notes).unwrap(), (delay * 1000.) as u32);
        assert_eq!(score.playback_tempos(&notes).unwrap(), [(0, 120)]);
    }
}

#[test]
fn an_unrepresentable_final_pause_does_not_retime_the_whole_piece() {
    let score = assemble_score(&[
        record(0, 0, 0),
        record(1, 0, 1),
        record(2, 0, 2),
        record(3, 0, 3),
    ])
    .unwrap();
    let notes = performance(&[0., 0.5, 1., 14.]);
    assert_eq!(
        score.playback_tempos(&notes).unwrap(),
        [(0, 120), (960, 15)]
    );
}

#[test]
fn pickup_trims_only_silent_time_across_staves_and_empty_measures() {
    let mut score = assemble_score(&[record(0, 1, 2), record(1, 1, 3), record(2, 2, 0)]).unwrap();
    score.notes[1].staff = 1;
    let notes = performance(&[0., 0.5, 1.]);
    assert_eq!(score.align_opening(&notes).unwrap(), 0);
    assert_eq!(score.inherited_bars, 0);
    assert_eq!(score.bars.len(), 2);
    assert_eq!(score.bars[0].length_tick, 960);
    assert_eq!(score.bars[1].start_tick, 960);
    for (i, note) in score.notes.iter().enumerate() {
        assert_eq!(note.start_tick, 480 * i as u64);
        assert_eq!(note.duration_tick, 480);
    }
    assert_eq!(score.playback_tempos(&notes).unwrap(), [(0, 120)]);
    let xml = crate::duet::write_musicxml(&score).unwrap();
    assert_eq!(xml.matches("implicit=\"yes\"").count(), 2);
}

#[test]
fn lead_in_and_written_rest_are_not_counted_twice() {
    let mut score = assemble_score(&[record(0, 0, 1), record(1, 0, 2)]).unwrap();
    let notes = performance(&[1., 1.5]);
    assert_eq!(score.align_opening(&notes).unwrap(), 0);
    assert_eq!(score.notes[0].start_tick, 480);
    assert_eq!(
        score.playback_tempos(&notes).unwrap(),
        [(0, 60), (480, 120)]
    );
    let delayed = performance(&[6., 6.5]);
    assert_eq!(score.align_opening(&delayed).unwrap(), 6000);
    assert_eq!(score.notes[0].start_tick, 0);
    assert_eq!(score.playback_tempos(&delayed).unwrap(), [(0, 120)]);
    let mut single = assemble_score(&[record(0, 0, 0)]).unwrap();
    assert_eq!(single.align_opening(&delayed[..1]).unwrap(), 6000);
    assert!(single.playback_tempos(&delayed[..1]).unwrap().is_empty());
}

#[test]
fn sustained_tempo_changes_are_not_treated_as_outliers() {
    let score = assemble_score(
        &(0..10)
            .map(|i| record(i, i as i64 / 4, i as i64 % 4))
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let mut starts = vec![0.];
    for tempo in [60., 60., 60., 208., 208., 208., 72., 72., 72.] {
        starts.push(starts.last().unwrap() + 60. / tempo);
    }
    assert_eq!(
        score.playback_tempos(&performance(&starts)).unwrap(),
        [(0, 60), (1440, 208), (2880, 72)]
    );
}

#[test]
fn local_repairs_are_independent_of_tempo_delay_and_position() {
    let records: Vec<_> = (0..24)
        .map(|i| record(i, i as i64 / 4, i as i64 % 4))
        .collect();
    let score = assemble_score(&records).unwrap();
    for bpm in [32, 73, 119, 179, 250, 318] {
        for delay in [0., 0.47, 4.625] {
            let starts: Vec<_> = (0..24)
                .map(|i| delay + f64::from(i) * 60. / f64::from(bpm))
                .collect();
            for i in 1..starts.len() - 1 {
                for displaced in [starts[i - 1] + 0.001, starts[i + 1] - 0.001] {
                    let mut notes = performance(&starts);
                    notes[i].start_seconds = displaced;
                    notes[i].end_seconds = displaced + 0.2;
                    assert_eq!(
                        score.playback_tempos(&notes).unwrap(),
                        [(0, bpm)],
                        "bpm={bpm} delay={delay} i={i}"
                    );
                }
            }
        }
    }
}
