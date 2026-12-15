use super::*;

fn quantized(events: &[(u64, u8)], meter: (u8, u8), pickup: u64) -> QuantizedNotes {
    let grid = NotationGrid::new(vec![0., 0.5], vec![0., 1.]).unwrap();
    let notes = events
        .iter()
        .map(|&(tick, pitch)| {
            let start_seconds = tick as f64 / 960.;
            PerformanceNote {
                pitch,
                start_seconds,
                end_seconds: start_seconds + 0.01,
                velocity: 100,
            }
        })
        .collect::<Vec<_>>();
    quantize_drums(
        &grid,
        &notes,
        &[TimeSignature {
            tick: 0,
            numerator: meter.0,
            denominator: meter.1,
        }],
        pickup,
    )
    .unwrap()
}

#[test]
fn gates_do_not_shorten_foot_notes_or_split_chords() {
    let result = quantized(
        &[(0, 36), (0, 38), (4, 42), (240, 42), (480, 38)],
        (4, 4),
        0,
    );
    assert_eq!(
        result
            .notes
            .iter()
            .map(|n| (n.pitch, n.start_tick, n.end_tick))
            .collect::<Vec<_>>(),
        [
            (36, 0, 480),
            (38, 0, 240),
            (42, 0, 240),
            (42, 240, 480),
            (38, 480, 960)
        ]
    );
}

#[test]
fn hand_triplets_and_shuffle_leave_straight_feet_alone() {
    let result = quantized(
        &[
            (0, 42),
            (159, 38),
            (320, 42),
            (0, 36),
            (240, 36),
            (480, 42),
            (800, 42),
        ],
        (4, 4),
        0,
    );
    assert_eq!(
        result
            .notes
            .iter()
            .map(|n| (n.start_tick, n.end_tick))
            .collect::<Vec<_>>(),
        [
            (0, 240),
            (0, 160),
            (160, 320),
            (240, 480),
            (320, 480),
            (480, 640),
            (800, 960)
        ]
    );
}

#[test]
fn fast_double_kicks_and_tom_fills_only_lose_exact_duplicates() {
    let result = quantized(
        &[
            (0, 36),
            (30, 36),
            (60, 36),
            (60, 36),
            (120, 50),
            (180, 48),
            (240, 47),
            (300, 45),
        ],
        (4, 4),
        0,
    );
    assert_eq!(result.collisions, 1);
    assert_eq!(
        result
            .notes
            .iter()
            .map(|n| n.start_tick)
            .collect::<Vec<_>>(),
        [0, 30, 60, 120, 180, 240, 300]
    );
}

#[test]
fn compound_meter_groups_three_eighths_after_a_pickup() {
    let result = quantized(
        &[
            (0, 36),
            (240, 36),
            (240, 42),
            (480, 42),
            (720, 42),
            (960, 36),
        ],
        (6, 8),
        240,
    );
    assert_eq!(
        result.notes.iter().map(|n| n.end_tick).collect::<Vec<_>>(),
        [240, 960, 480, 720, 960, 1680]
    );
}

#[test]
fn slightly_early_downbeats_do_not_fall_back_a_whole_sixteenth() {
    let result = quantized(
        &[(0, 42), (240, 42), (460, 42), (480, 36), (960, 38)],
        (4, 4),
        0,
    );
    assert_eq!(
        result
            .notes
            .iter()
            .map(|n| n.start_tick)
            .collect::<Vec<_>>(),
        [0, 240, 480, 480, 960]
    );
}
