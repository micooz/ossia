use super::*;

fn record(id: usize, bar: i64, quarter: i64) -> DuetRecord {
    DuetRecord {
        input_id: id,
        pitch: 60,
        bar,
        fields: [256, quarter, 0, 115, 0, 50, 3, 2, 7, 0, 0],
    }
}

#[test]
fn reconstructs_positions_and_inherits_empty_bars() {
    let score = assemble_score(&[record(0, 0, 1), record(1, 2, 2)]).unwrap();
    assert_eq!(score.notes[0].start_tick, 480);
    assert_eq!(score.notes[1].start_tick, 4800);
    assert_eq!(score.notes[1].duration_tick, 480);
    assert_eq!(score.bars.len(), 3);
    assert_eq!(score.bars[1].length_tick, 1920);
    assert_eq!(score.inherited_bars, 1);
}

#[test]
fn rejects_duplicate_ids_and_invalid_attributes() {
    assert!(assemble_score(&[record(0, 0, 0), record(0, 1, 0)]).is_err());
    let mut invalid = record(0, 0, 0);
    invalid.fields[4] = 2;
    assert!(assemble_score(&[invalid]).is_err());
}

#[test]
fn detects_unisons_that_can_be_lost_during_playback() {
    let mut score = assemble_score(&[record(0, 0, 0), record(1, 0, 0)]).unwrap();
    assert!(score.has_overlapping_unisons());
    score.notes[1].staff = 1;
    assert!(!score.has_overlapping_unisons());
    score.notes[1].staff = 0;
    score.notes[1].start_tick = 480;
    assert!(!score.has_overlapping_unisons());
}
