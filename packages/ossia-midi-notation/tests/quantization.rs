use crate::{quantize_notes, simplify_melody_gaps, NotationGrid, PerformanceNote, QuantizedNote};

#[test]
fn melody_short_gaps_are_inferred_without_changing_attacks_or_long_rests() {
    let note = |pitch, start_tick, end_tick| QuantizedNote {
        pitch,
        velocity: 90,
        start_tick,
        end_tick,
    };
    let mut notes = vec![
        note(60, 0, 240),
        note(62, 480, 600),
        note(64, 1440, 1680),
        note(64, 1920, 2160),
    ];
    assert_eq!(simplify_melody_gaps(&mut notes), 2);
    assert_eq!(
        notes
            .iter()
            .map(|n| (n.start_tick, n.end_tick))
            .collect::<Vec<_>>(),
        vec![(0, 480), (480, 600), (1440, 1920), (1920, 2160)]
    );
}

#[test]
fn melody_gap_simplification_refuses_polyphony_and_keeps_short_articulations() {
    let note = |pitch, start_tick, end_tick| QuantizedNote {
        pitch,
        velocity: 90,
        start_tick,
        end_tick,
    };
    let mut polyphonic = vec![note(60, 0, 480), note(64, 240, 360), note(65, 480, 720)];
    let original = polyphonic.clone();
    assert_eq!(simplify_melody_gaps(&mut polyphonic), 0);
    assert_eq!(polyphonic, original);
    let mut sustained = vec![note(48, 0, 1920), note(60, 240, 480), note(62, 720, 960)];
    let original = sustained.clone();
    assert_eq!(simplify_melody_gaps(&mut sustained), 0);
    assert_eq!(sustained, original);
    let mut staccato = vec![note(60, 0, 120), note(62, 480, 600)];
    assert_eq!(simplify_melody_gaps(&mut staccato), 0);
}

#[test]
fn maps_variable_tempo_and_resolves_same_pitch_collisions() {
    let grid = NotationGrid::new(vec![1.0, 1.5, 2.5], vec![0.0, 1.0, 2.0]).unwrap();
    assert_eq!(grid.position(0.5).unwrap(), -1.0);
    assert_eq!(grid.position(2.0).unwrap(), 1.5);
    assert_eq!(grid.position(3.5).unwrap(), 3.0);
    let note = |start_seconds, end_seconds| PerformanceNote {
        pitch: 60,
        velocity: 90,
        start_seconds,
        end_seconds,
    };
    let output = quantize_notes(&grid, &[note(0.9, 1.4), note(1.0, 1.6), note(1.5, 2.0)]).unwrap();
    assert_eq!(output.collisions, 1);
    assert_eq!(output.clamped_onsets, 1);
    assert_eq!(output.notes.len(), 2);
    assert_eq!(
        (output.notes[0].start_tick, output.notes[0].end_tick),
        (0, 480)
    );
    assert_eq!(
        (output.notes[1].start_tick, output.notes[1].end_tick),
        (480, 720)
    );
}

#[test]
fn reports_shortened_same_pitch_overlap() {
    let grid = NotationGrid::new(vec![0.0, 1.0], vec![0.0, 2.0]).unwrap();
    let note = |start_seconds, end_seconds| PerformanceNote {
        pitch: 60,
        velocity: 90,
        start_seconds,
        end_seconds,
    };
    let output = quantize_notes(&grid, &[note(0.0, 1.0), note(0.5, 1.5)]).unwrap();
    assert_eq!(output.truncated, 1);
    assert_eq!(output.collisions, 0);
    assert_eq!(output.notes[0].end_tick, output.notes[1].start_tick);
}

#[test]
fn nearby_repeated_attacks_use_finer_grid_instead_of_disappearing() {
    let grid = NotationGrid::new(vec![0.0, 1.0], vec![0.0, 2.0]).unwrap();
    let note = |start_seconds, end_seconds| PerformanceNote {
        pitch: 60,
        velocity: 90,
        start_seconds,
        end_seconds,
    };
    let output = quantize_notes(&grid, &[note(0.0, 0.03), note(0.06, 0.12)]).unwrap();
    assert_eq!(output.collisions, 0);
    assert_eq!(output.notes.len(), 2);
    assert!(output.notes[0].start_tick < output.notes[1].start_tick);
}

#[test]
fn identical_attacks_remain_reported_when_finer_grid_cannot_separate_them() {
    let grid = NotationGrid::new(vec![0.0, 1.0], vec![0.0, 2.0]).unwrap();
    let note = PerformanceNote {
        pitch: 60,
        velocity: 90,
        start_seconds: 0.0,
        end_seconds: 0.5,
    };
    let output = quantize_notes(&grid, &[note, note]).unwrap();
    assert_eq!(output.collisions, 1);
    assert_eq!(output.notes.len(), 1);
}

#[test]
fn very_fast_attacks_can_use_a_sixty_fourth_note_grid() {
    let grid = NotationGrid::new(vec![0.0, 1.0], vec![0.0, 2.0]).unwrap();
    let note = |start_seconds, end_seconds| PerformanceNote {
        pitch: 60,
        velocity: 90,
        start_seconds,
        end_seconds,
    };
    let output = quantize_notes(&grid, &[note(0.0, 0.01), note(0.03, 0.06)]).unwrap();
    assert_eq!(output.collisions, 0);
    assert_eq!(output.notes.len(), 2);
}

#[test]
fn rejects_invalid_grids_and_notes() {
    assert!(NotationGrid::new(vec![0.0, 0.0], vec![0.0, 1.0]).is_err());
    assert!(NotationGrid::new(vec![0.0, 1.0], vec![0.0, f64::NAN]).is_err());
    let grid = NotationGrid::new(vec![0.0, 1.0], vec![0.0, 1.0]).unwrap();
    assert!(quantize_notes(
        &grid,
        &[PerformanceNote {
            pitch: 60,
            velocity: 100,
            start_seconds: 1.0,
            end_seconds: 1.0,
        }]
    )
    .is_err());
}
