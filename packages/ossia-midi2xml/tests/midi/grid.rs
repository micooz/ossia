use super::*;
use midly::{
    num::{u15, u24, u28},
    Format, Header, MetaMessage, Smf, Timing, TrackEvent, TrackEventKind,
};

fn midi(events: &[(u32, MetaMessage<'static>)]) -> Vec<u8> {
    let track = events
        .iter()
        .map(|(delta, event)| TrackEvent {
            delta: u28::new(*delta),
            kind: TrackEventKind::Meta(*event),
        })
        .collect();
    let file = Smf {
        header: Header {
            format: Format::SingleTrack,
            timing: Timing::Metrical(u15::new(480)),
        },
        tracks: vec![track],
    };
    let mut bytes = Vec::new();
    file.write_std(&mut bytes).unwrap();
    bytes
}

#[test]
fn default_and_variable_tempo_map_to_score_positions() {
    let (grid, signatures) = midi_notation_grid(&midi(&[])).unwrap();
    assert_eq!(grid.position(1.0).unwrap(), 2.0);
    assert_eq!((signatures[0].numerator, signatures[0].denominator), (4, 4));
    let (grid, _) =
        midi_notation_grid(&midi(&[(480, MetaMessage::Tempo(u24::new(1_000_000)))])).unwrap();
    assert_eq!(grid.position(1.5).unwrap(), 2.0);
}

#[test]
fn accepts_bar_aligned_meter_changes_and_rejects_mid_bar_changes() {
    let initial = MetaMessage::TimeSignature(3, 2, 24, 8);
    let next = MetaMessage::TimeSignature(6, 3, 24, 8);
    let (_, signatures) = midi_notation_grid(&midi(&[(0, initial), (1440, next)])).unwrap();
    assert_eq!(
        (
            signatures[1].tick,
            signatures[1].numerator,
            signatures[1].denominator
        ),
        (1440, 6, 8)
    );
    assert!(midi_notation_grid(&midi(&[(0, initial), (480, next)])).is_err());
    let (_, fixed) =
        midi_notation_grid_with_meter(&midi(&[(0, initial), (480, next)]), Some((4, 4))).unwrap();
    assert_eq!(
        fixed,
        [TimeSignature {
            tick: 0,
            numerator: 4,
            denominator: 4
        }]
    );
}

#[test]
fn tempo_and_meter_on_a_later_track_apply_to_notes_and_grid() {
    use midly::{
        num::{u4, u7},
        MidiMessage,
    };
    let event = |delta, kind| TrackEvent {
        delta: u28::new(delta),
        kind,
    };
    let note = |message| TrackEventKind::Midi {
        channel: u4::new(0),
        message,
    };
    let mut bytes = Vec::new();
    Smf {
        header: Header {
            format: Format::Parallel,
            timing: Timing::Metrical(u15::new(480)),
        },
        tracks: vec![
            vec![],
            vec![
                event(
                    0,
                    TrackEventKind::Meta(MetaMessage::Tempo(u24::new(1_000_000))),
                ),
                event(
                    0,
                    TrackEventKind::Meta(MetaMessage::TimeSignature(3, 3, 24, 8)),
                ),
                event(
                    0,
                    note(MidiMessage::NoteOn {
                        key: u7::new(72),
                        vel: u7::new(90),
                    }),
                ),
                event(
                    480,
                    note(MidiMessage::NoteOff {
                        key: u7::new(72),
                        vel: u7::new(0),
                    }),
                ),
            ],
        ],
    }
    .write_std(&mut bytes)
    .unwrap();
    let (grid, meter) = midi_notation_grid(&bytes).unwrap();
    assert_eq!((meter[0].numerator, meter[0].denominator), (3, 8));
    assert_eq!(grid.position(1.0).unwrap(), 1.0);
    let performance = crate::read_performance_midi(&bytes).unwrap();
    assert_eq!(performance.notes[0].end_seconds, 1.0);
}

#[test]
fn duplicate_timing_events_are_deduplicated_and_conflicts_are_rejected() {
    let encode = |first, second| {
        let event = |kind| TrackEvent {
            delta: u28::new(0),
            kind: TrackEventKind::Meta(kind),
        };
        let mut bytes = Vec::new();
        Smf {
            header: Header {
                format: Format::Parallel,
                timing: Timing::Metrical(u15::new(480)),
            },
            tracks: vec![vec![event(first)], vec![event(second)]],
        }
        .write_std(&mut bytes)
        .unwrap();
        bytes
    };
    let tempo = MetaMessage::Tempo(u24::new(1_000_000));
    assert_eq!(
        midi_notation_grid(&encode(tempo, tempo))
            .unwrap()
            .0
            .position(1.0)
            .unwrap(),
        1.0
    );
    assert!(midi_notation_grid(&encode(tempo, MetaMessage::Tempo(u24::new(500_000)))).is_err());
    let a = MetaMessage::TimeSignature(3, 2, 24, 8);
    let b = MetaMessage::TimeSignature(4, 2, 24, 8);
    assert!(midi_notation_grid(&encode(a, b)).is_err());
    assert!(midi_notation_grid_with_meter(&encode(a, b), Some((4, 4))).is_ok());
    assert_eq!(midi_notation_grid(&encode(a, a)).unwrap().1.len(), 1);
}

#[test]
fn automatic_grid_requires_authored_meter_and_distinct_aligned_attacks() {
    let file = midi(&[
        (0, MetaMessage::TimeSignature(3, 2, 24, 8)),
        (1440, MetaMessage::Tempo(u24::new(750_000))),
    ]);
    let mut notes: Vec<_> = (0..16)
        .map(|i| {
            let q = i as f64 / 3.0;
            let start_seconds = q.min(3.0) * 0.5 + (q - 3.0).max(0.0) * 0.75;
            crate::PerformanceNote {
                pitch: 60,
                velocity: 64,
                start_seconds,
                end_seconds: start_seconds + 0.1,
            }
        })
        .collect();
    let (grid, signatures) = quantized_midi_grid(&file, None, &notes).unwrap();
    assert_eq!(signatures[0].numerator, 3);
    assert_eq!(grid.position(2.25).unwrap(), 4.0);
    assert!(quantized_midi_grid(&file, None, &[notes[0]; 20]).is_none());
    assert!(quantized_midi_grid(&midi(&[]), None, &notes).is_none());
    for (i, note) in notes.iter_mut().enumerate() {
        note.start_seconds = i as f64 / 4.0;
    }
    assert!(quantized_midi_grid(&midi(&[]), None, &notes).is_none());
    assert!(quantized_midi_grid(&midi(&[]), Some((3, 4)), &notes).is_some());
    notes[3].start_seconds += 0.019;
    assert!(quantized_midi_grid(&midi(&[]), Some((3, 4)), &notes).is_none());
}
