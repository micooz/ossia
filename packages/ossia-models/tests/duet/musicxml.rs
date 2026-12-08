use super::*;

#[test]
fn writes_notated_values_for_triplets_and_dotted_notes() {
    let score = DuetScore {
        bars: vec![DuetBar {
            start_tick: 0,
            length_tick: 1920,
            numerator: 4,
            denominator: 4,
            key_fifths: 0,
        }],
        notes: [80, 80, 80, 180]
            .into_iter()
            .enumerate()
            .scan(0, |start, (id, duration)| {
                let note = DuetScoreNote {
                    input_id: id,
                    pitch: 60 + id as u8,
                    start_tick: *start,
                    duration_tick: duration,
                    staff: 0,
                    voice: 0,
                    grace: false,
                };
                *start += duration;
                Some(note)
            })
            .collect(),
        inherited_bars: 0,
        conflicting_bars: 0,
    };
    let xml = write_musicxml(&score).unwrap();
    assert_eq!(xml.matches("<type>16th</type><time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification>").count(), 3);
    assert!(xml.contains("<type>16th</type><dot/>"));
    assert_eq!(xml.matches("<tuplet type=\"start\"").count(), 1);
    assert_eq!(xml.matches("<tuplet type=\"stop\"").count(), 1);
}

#[test]
fn written_values_keep_exact_tick_lengths() {
    let bases = [
        ("maxima", 15360u64),
        ("long", 7680),
        ("breve", 3840),
        ("whole", 1920),
        ("half", 960),
        ("quarter", 480),
        ("eighth", 240),
        ("16th", 120),
        ("32nd", 60),
        ("64th", 30),
        ("128th", 15),
    ];
    for ticks in 1..=4000 {
        let value = written_duration(ticks);
        let base = bases
            .iter()
            .find(|(name, _)| *name == value.kind)
            .unwrap()
            .1;
        let factor = (1u64 << (value.dots + 1)) - 1;
        let divisor = 1u64 << value.dots;
        let (actual, normal) = value.ratio.unwrap_or((1, 1));
        assert_eq!(
            ticks * divisor * actual,
            base * factor * normal,
            "{ticks} ticks"
        );
    }
}

#[test]
fn splits_irregular_lengths_into_tied_readable_values() {
    assert_eq!(split_unusual_duration(600), Some((480, 120)));
    assert_eq!(split_unusual_duration(300), Some((240, 60)));
    assert_eq!(split_unusual_duration(560), Some((480, 80)));
    assert_eq!(split_unusual_duration(80), None);
}

#[test]
fn beams_short_notes_without_connecting_large_leaps() {
    let score = DuetScore {
        bars: vec![DuetBar {
            start_tick: 0,
            length_tick: 1920,
            numerator: 4,
            denominator: 4,
            key_fifths: 0,
        }],
        notes: [60, 62, 90, 91]
            .into_iter()
            .enumerate()
            .map(|(id, pitch)| DuetScoreNote {
                input_id: id,
                pitch,
                start_tick: id as u64 * 80,
                duration_tick: 80,
                staff: 0,
                voice: 0,
                grace: false,
            })
            .collect(),
        inherited_bars: 0,
        conflicting_bars: 0,
    };
    let xml = write_musicxml(&score).unwrap();
    assert_eq!(xml.matches("<beam number=\"1\">begin</beam>").count(), 2);
    assert_eq!(xml.matches("<beam number=\"1\">end</beam>").count(), 2);
}

#[test]
fn splitting_a_chord_preserves_ties_and_simultaneous_notes() {
    let score = DuetScore {
        bars: vec![DuetBar {
            start_tick: 0,
            length_tick: 1920,
            numerator: 4,
            denominator: 4,
            key_fifths: 0,
        }],
        notes: [60, 64]
            .into_iter()
            .enumerate()
            .map(|(input_id, pitch)| DuetScoreNote {
                input_id,
                pitch,
                start_tick: 0,
                duration_tick: 600,
                staff: 0,
                voice: 0,
                grace: false,
            })
            .collect(),
        inherited_bars: 0,
        conflicting_bars: 0,
    };
    let xml = write_musicxml(&score).unwrap();
    assert_eq!(xml.matches("<chord/>").count(), 2);
    assert_eq!(xml.matches("<tie type=\"start\"/>").count(), 2);
    assert_eq!(xml.matches("<tie type=\"stop\"/>").count(), 2);
    assert_eq!(xml.matches("<duration>480</duration>").count(), 2);
    assert_eq!(xml.matches("<duration>120</duration>").count(), 2);
}

#[test]
fn avoids_beaming_across_overlapping_voices() {
    let score = DuetScore {
        bars: vec![DuetBar {
            start_tick: 0,
            length_tick: 1920,
            numerator: 4,
            denominator: 4,
            key_fifths: 0,
        }],
        notes: vec![
            DuetScoreNote {
                input_id: 0,
                pitch: 60,
                start_tick: 0,
                duration_tick: 80,
                staff: 0,
                voice: 0,
                grace: false,
            },
            DuetScoreNote {
                input_id: 1,
                pitch: 62,
                start_tick: 80,
                duration_tick: 80,
                staff: 0,
                voice: 0,
                grace: false,
            },
            DuetScoreNote {
                input_id: 2,
                pitch: 67,
                start_tick: 0,
                duration_tick: 480,
                staff: 0,
                voice: 1,
                grace: false,
            },
        ],
        inherited_bars: 0,
        conflicting_bars: 0,
    };
    assert!(!write_musicxml(&score).unwrap().contains("<beam "));
}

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
