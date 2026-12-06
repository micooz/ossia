use crate::{quantize_notes, NotationGrid, PerformanceNote};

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
