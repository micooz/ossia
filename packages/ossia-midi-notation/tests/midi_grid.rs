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
