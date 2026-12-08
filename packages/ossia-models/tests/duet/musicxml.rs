use super::*;

#[test]
fn preserves_tied_note_voice_across_measure_boundary() {
    let bar = DuetBar {
        start_tick: 0,
        length_tick: 1920,
        numerator: 4,
        denominator: 4,
        key_fifths: 0,
    };
    let score = DuetScore {
        bars: vec![
            bar.clone(),
            DuetBar {
                start_tick: 1920,
                ..bar
            },
        ],
        notes: vec![
            DuetScoreNote {
                input_id: 0,
                pitch: 60,
                start_tick: 0,
                duration_tick: 480,
                staff: 0,
                voice: 0,
                grace: false,
            },
            DuetScoreNote {
                input_id: 1,
                pitch: 64,
                start_tick: 1800,
                duration_tick: 240,
                staff: 0,
                voice: 1,
                grace: false,
            },
        ],
        inherited_bars: 0,
        conflicting_bars: 0,
    };
    let xml = write_musicxml(&score).unwrap();
    assert!(xml.contains("<tie type=\"start\"/><voice>2</voice>"));
    assert!(xml.contains("<tie type=\"stop\"/><voice>2</voice>"));
    assert_eq!(xml.matches("<tied type=\"start\"/>").count(), 1);
    assert_eq!(xml.matches("<tied type=\"stop\"/>").count(), 1);
}

#[test]
fn appends_a_measure_for_a_grace_note_at_the_last_barline() {
    let score = DuetScore {
        bars: vec![DuetBar {
            start_tick: 0,
            length_tick: 1920,
            numerator: 4,
            denominator: 4,
            key_fifths: 0,
        }],
        notes: vec![DuetScoreNote {
            input_id: 0,
            pitch: 60,
            start_tick: 1920,
            duration_tick: 0,
            staff: 0,
            voice: 0,
            grace: true,
        }],
        inherited_bars: 0,
        conflicting_bars: 0,
    };
    let xml = write_musicxml(&score).unwrap();
    assert_eq!(xml.matches("<grace slash=\"yes\"/>").count(), 1);
    assert!(xml.contains("<measure number=\"2\""));
}
