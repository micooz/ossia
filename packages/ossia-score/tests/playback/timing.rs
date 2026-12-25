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

#[test]
fn silent_count_in_uses_the_written_meter_at_the_first_beat() {
    let source = r"\new Devnull { \grace { s4*1250/225 } s1 }";
    let score = midi(&[(0, 4, 4), (480, 3, 4), (1632, 2, 4)]);
    let first = first_measure(source, &score, 384, lead_in_ticks(source, 384));
    let times = measure_times(&score, 384, 2400, first).unwrap();
    assert_eq!(times.len(), 2);
    assert_eq!(times[0].start_seconds, 0.);
    assert_eq!(times[1].start_seconds, 2.125);
    assert_eq!(times[1].end_seconds, 3.125);
}

#[test]
fn scaled_pickups_and_silent_skips_have_distinct_durations() {
    assert_eq!(pickup_ticks(r"\partial 32*12", 384), Some(576));
    assert_eq!(pickup_ticks(r"\partial 4*2/3", 384), Some(256));
    assert_eq!(pickup_ticks(r"\partial 32*0", 384), None);
    assert_eq!(pickup_ticks(r"\partial 32*4 \partial 32*8", 384), None);
    assert_eq!(
        lead_in_ticks(r"\new Staff { \grace { s4*1000/225 } c' }", 384),
        0
    );
    assert_eq!(
        lead_in_ticks(r"% \new Devnull { \grace { s4*1000/225 } s1 }", 384),
        0
    );
}

#[test]
fn pulses_follow_changes_in_meter_and_tempo() {
    let mut score = midi(&[(0, 3, 4), (1152, 6, 8), (2304, 5, 8)]);
    score.tempos.push(crate::MidiTempo {
        tick: 384,
        microseconds_per_quarter: 1_000_000,
    });
    let bars = measure_times(&score, 384, 3264, None).unwrap();
    let pulses = beats(&bars, &score, 384, None, &Default::default());
    assert_eq!(pulses.len(), 10);
    assert_eq!(pulses[0].bpm, 120.);
    assert_eq!(pulses[1].bpm, 60.);
    assert_eq!(pulses[3].start_seconds, 2.5);
    assert!(pulses[3].dotted);
    assert_eq!(pulses[4].bpm, 40.);
    assert_eq!(pulses[4].start_seconds, 4.);
    assert_eq!(pulses[5].index, 0);
    assert_eq!(pulses[5].count, 5);
}

#[test]
fn fractional_pickup_excludes_silent_lead_and_preserves_downbeat() {
    let score = midi(&[(0, 4, 4)]);
    let first = Some(crate::FirstMeasure {
        length: 576 + 48,
        signature_index: 0,
        lead_in: 48,
    });
    let bars = measure_times(&score, 384, 2160, first).unwrap();
    let pulses = beats(&bars, &score, 384, first, &Default::default());
    assert_eq!(pulses.len(), 5);
    assert_eq!(pulses[0].index, 3);
    assert_eq!(pulses[0].start_seconds, 0.3125);
    assert_eq!(pulses[1].index, 0);
}
