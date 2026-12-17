use super::*;
use ossia_types::{MidiNotationEngine, MidiTimeSignature};

#[test]
fn anchors_grid_and_preserves_full_rest_and_explicit_pickup() {
    let grid = NotationGrid::new(vec![0.0, 2.0, 4.0], vec![0.0, 4.0, 6.0]).unwrap();
    let meter = vec![TimeSignature {
        tick: 0,
        numerator: 4,
        denominator: 4,
    }];
    let options = MidiNotation {
        engine: MidiNotationEngine::Ossia,
        start_offset_ms: Some(500),
        time_signature: Some(MidiTimeSignature {
            numerator: 3,
            denominator: 4,
        }),
        pickup_sixteenths: Some(4),
        ..Default::default()
    };
    let (grid, meter, pickup) = apply_options(grid, meter, 0, Some(&options), 2.0).unwrap();
    assert_eq!(grid.position(0.5).unwrap(), 0.0);
    assert_eq!(grid.position(2.0).unwrap(), 3.0);
    assert_eq!(grid.position(3.0).unwrap(), 4.0);
    assert_eq!((meter[0].numerator, meter[0].denominator), (3, 4));
    assert_eq!(pickup, 480);
    assert_eq!(grid.tempos(), [(0, 120.0), (1440, 60.0)]);
}

#[test]
fn anchors_existing_meter_changes_and_rejects_unsafe_anchor() {
    let grid = NotationGrid::new(vec![0.0, 2.0], vec![0.0, 4.0]).unwrap();
    let meter = vec![
        TimeSignature {
            tick: 0,
            numerator: 4,
            denominator: 4,
        },
        TimeSignature {
            tick: 1920,
            numerator: 3,
            denominator: 4,
        },
    ];
    let options = MidiNotation {
        engine: MidiNotationEngine::Ossia,
        start_offset_ms: Some(500),
        ..Default::default()
    };
    let (shifted, signatures, pickup) =
        apply_options(grid.clone(), meter.clone(), 480, Some(&options), 1.0).unwrap();
    assert_eq!(shifted.position(0.5).unwrap(), 0.0);
    assert_eq!(signatures[1].tick, 1440);
    assert_eq!(pickup, 0);
    assert!(apply_options(grid.clone(), meter.clone(), 0, Some(&options), 0.25).is_err());
    let options = MidiNotation {
        start_offset_ms: Some(501),
        ..options
    };
    assert!(apply_options(grid, meter, 0, Some(&options), 1.0).is_err());
}

#[test]
fn maps_only_unambiguous_key_changes_to_bar_boundaries() {
    let meter = [TimeSignature {
        tick: 0,
        numerator: 4,
        denominator: 4,
    }];
    let events = [
        (0, 0, false),
        (480, -1, false),
        (1920, 2, false),
        (2400, 3, false),
    ];
    let (keys, omitted) = midi_keys(&events, 480, &meter, 480, 4000, true, false);
    assert_eq!(
        keys.iter().map(|key| key.tick).collect::<Vec<_>>(),
        [0, 480, 2400]
    );
    assert!(omitted);
    let (keys, omitted) = midi_keys(&events, 480, &meter, 0, 4000, false, false);
    assert_eq!(keys.iter().map(|key| key.tick).collect::<Vec<_>>(), [0]);
    assert!(omitted);
    let (keys, omitted) = midi_keys(&[(480, 2, false)], 480, &meter, 0, 4000, true, true);
    assert!(keys.is_empty());
    assert!(omitted);
}
