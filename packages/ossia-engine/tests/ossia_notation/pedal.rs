use super::coalesce_pedal;

#[test]
fn simultaneous_pedal_changes_keep_the_final_state() {
    let mut events = vec![(0, true), (0, false), (12, true), (24, false)];
    assert!(coalesce_pedal(&mut events));
    assert_eq!(events, [(12, true), (24, false)]);
    let mut events = vec![(0, true), (12, false), (12, true), (24, false)];
    assert!(coalesce_pedal(&mut events));
    assert_eq!(events, [(0, true), (24, false)]);
}

#[test]
fn pedal_state_resets_between_parts_but_losses_accumulate() {
    use super::{NotationGrid, PedalLosses, PerformancePedal, PEDAL_TICKS_PER_QUARTER};

    let grid = NotationGrid::new(vec![1.0, 2.0], vec![0.0, 1.0]).unwrap();
    let mut losses = PedalLosses::default();
    let first = [PerformancePedal {
        seconds: 0.5,
        value: 64,
        channel: 0,
    }];
    assert_eq!(losses.quantize(&grid, &first).unwrap(), [(0, true)]);
    let second = [PerformancePedal {
        seconds: 2.0,
        value: 127,
        channel: 1,
    }];
    assert_eq!(
        losses.quantize(&grid, &second).unwrap(),
        [(PEDAL_TICKS_PER_QUARTER, true)]
    );
    let mut report = Vec::new();
    losses.report(false, &mut report);
    assert_eq!(report.len(), 2);
    assert!(report[0].contains("half-pedal"));
    assert!(report[1].contains("before the notation grid"));
}
