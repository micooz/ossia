use super::*;
use crate::MidiTimeSignature;

fn midi(signatures: &[(u64, u8, u32)]) -> MidiFile {
    MidiFile {
        sustain: vec![],
        end_tick: 0,
        format: 1,
        division: MidiDivision::Ppqn {
            ticks_per_quarter: 384,
        },
        tracks: vec![],
        time_signatures: signatures
            .iter()
            .map(|&(tick, numerator, denominator)| MidiTimeSignature {
                tick,
                numerator,
                denominator,
            })
            .collect(),
        tempos: vec![],
    }
}

#[test]
fn grace_meter_change_repeated_at_barline_keeps_measure_boundaries() {
    let score = midi(&[(0, 3, 4), (4564, 2, 4), (4608, 2, 4)]);
    let times = measure_times(&score, 384, 5376, None).unwrap();
    assert_eq!(times.len(), 5);
    assert_eq!(times[3].end_seconds, 6.0);
    assert_eq!(times[4].start_seconds, 6.0);
    assert_eq!(times[4].end_seconds, 7.0);
}

#[test]
fn ambiguous_mid_measure_meter_change_is_not_assumed_to_be_a_grace() {
    for signatures in [
        vec![(0, 3, 4), (4564, 2, 4)],
        vec![(0, 3, 4), (4564, 2, 4), (4608, 4, 4)],
        vec![(0, 3, 4), (4564, 2, 4), (4609, 2, 4)],
    ] {
        assert!(measure_times(&midi(&signatures), 384, 5376, None).is_none());
    }
}
