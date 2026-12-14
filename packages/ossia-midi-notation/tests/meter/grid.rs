use super::{build_meter_grid, MeterBar};
use crate::{PerformanceNote, TimeSignature};

#[test]
fn maps_meter_changes_at_bar_boundaries() {
    let beats: Vec<_> = (0..=12).map(|i| i as f64 * 0.5).collect();
    let notes = [PerformanceNote {
        pitch: 60,
        velocity: 80,
        start_seconds: 0.0,
        end_seconds: 0.25,
    }];
    let bars = [
        MeterBar {
            pulse: 0,
            template: 2,
        },
        MeterBar {
            pulse: 4,
            template: 1,
        },
        MeterBar {
            pulse: 7,
            template: 1,
        },
        MeterBar {
            pulse: 10,
            template: 1,
        },
    ];
    let result = build_meter_grid(&beats, &bars, &notes).unwrap();
    assert_eq!(result.pickup_quarters, 0.0);
    assert_eq!(
        result.signatures,
        vec![
            TimeSignature {
                tick: 0,
                numerator: 4,
                denominator: 4
            },
            TimeSignature {
                tick: 1920,
                numerator: 3,
                denominator: 4
            }
        ]
    );
    assert!((result.grid.position(3.5).unwrap() - 7.0).abs() < 1e-9);
    assert!(build_meter_grid(&beats, &bars[..1], &notes).is_err());
}

#[test]
fn pickup_keeps_real_meter_and_maps_the_first_full_bar() {
    let beats: Vec<_> = (0..=20).map(|i| i as f64 * 0.5).collect();
    let notes = [PerformanceNote {
        pitch: 60,
        velocity: 80,
        start_seconds: 1.5,
        end_seconds: 1.75,
    }];
    let bars = [
        MeterBar {
            pulse: 4,
            template: 2,
        },
        MeterBar {
            pulse: 8,
            template: 2,
        },
        MeterBar {
            pulse: 12,
            template: 2,
        },
    ];
    let result = build_meter_grid(&beats, &bars, &notes).unwrap();
    assert_eq!(result.pickup_quarters, 1.0);
    assert_eq!(
        result.signatures,
        vec![TimeSignature {
            tick: 0,
            numerator: 4,
            denominator: 4
        }]
    );
    assert_eq!(result.grid.position(1.5).unwrap(), 0.0);
    assert_eq!(result.grid.position(2.0).unwrap(), 1.0);
}

#[test]
fn a_full_opening_bar_advances_the_grid_without_a_pickup() {
    for (template, pulses, quarters) in [(2, 4, 4.0), (3, 2, 3.0)] {
        let beats: Vec<_> = (0..=pulses * 3).map(|i| i as f64 * 0.5).collect();
        let bars = [1, 2, 3].map(|i| MeterBar {
            pulse: pulses * i,
            template,
        });
        let notes = [PerformanceNote {
            pitch: 64,
            velocity: 80,
            start_seconds: 0.0,
            end_seconds: 0.25,
        }];
        let result = build_meter_grid(&beats, &bars, &notes).unwrap();
        assert_eq!(result.grid.position(beats[pulses]).unwrap(), quarters);
        assert_eq!(result.pickup_quarters, 0.0);
    }
}

#[test]
fn an_accented_pickup_can_be_slower_than_the_first_bar() {
    let beats = [0.4, 1.3, 1.9, 2.5, 3.1, 3.7, 4.3, 4.9];
    let bars = [1, 4, 7].map(|pulse| MeterBar { pulse, template: 1 });
    let notes = beats.map(|t| PerformanceNote {
        pitch: 62,
        velocity: 75,
        start_seconds: t,
        end_seconds: t + 0.25,
    });
    let meter = build_meter_grid(&beats, &bars, &notes).unwrap();
    assert_eq!(meter.pickup_quarters, 1.0);
    assert!(meter.grid.position(0.4).unwrap().abs() < 1e-9);
    assert!((meter.grid.position(1.3).unwrap() - 1.0).abs() < 1e-9);
}
