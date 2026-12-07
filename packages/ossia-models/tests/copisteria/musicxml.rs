use super::*;

fn score_with_annotations(annotations: super::super::MeasureAnnotations) -> ScoreAssembly {
    use super::super::{ScoreMeasure, ScorePart, ScoreStaff, Voices};
    ScoreAssembly {
        parts: vec![ScorePart {
            measures: vec![ScoreMeasure {
                staves: vec![Some(ScoreStaff {
                    page: 0,
                    spacing: 10.0,
                    state: MeasureState::default(),
                    annotations,
                    events: vec![],
                    voices: Voices {
                        items: Default::default(),
                        scores: vec![],
                    },
                })],
            }],
            positions: vec![0],
            states: vec![],
            previous_events: vec![],
        }],
        ..Default::default()
    }
}

#[test]
fn ambiguous_multi_measure_rest_is_not_silently_shortened() {
    let score = score_with_annotations(super::super::MeasureAnnotations {
        multirest: true,
        ..Default::default()
    });
    assert!(write_musicxml_draft(&score)
        .unwrap_err()
        .to_string()
        .contains("multi-measure rest"));
}

#[test]
fn ending_with_unknown_extent_is_not_silently_shortened() {
    let score = score_with_annotations(super::super::MeasureAnnotations {
        endings: vec!["1".into()],
        ..Default::default()
    });
    assert!(write_musicxml_draft(&score)
        .unwrap_err()
        .to_string()
        .contains("ending"));
}

#[test]
fn ending_stops_at_the_end_of_its_second_measure() {
    let mut score = score_with_annotations(super::super::MeasureAnnotations {
        endings: vec!["1".into()],
        ending_span: Some(2),
        ..Default::default()
    });
    let second = score_with_annotations(Default::default());
    score.parts[0]
        .measures
        .extend(second.parts.into_iter().next().unwrap().measures);
    let xml = write_musicxml_draft(&score).unwrap();
    let first = xml.find("<measure number=\"1\">").unwrap();
    let second = xml.find("<measure number=\"2\">").unwrap();
    let start = xml.find("<ending number=\"1\" type=\"start\"/>").unwrap();
    let stop = xml.find("<ending number=\"1\" type=\"stop\"/>").unwrap();
    assert!(first < start && start < second && second < stop);
}

#[test]
fn ending_is_applied_to_all_aligned_parts() {
    let mut score = score_with_annotations(super::super::MeasureAnnotations {
        endings: vec!["1".into()],
        ending_span: Some(1),
        right_bar: Some("barLine_repeat_end".into()),
        ..Default::default()
    });
    score
        .parts
        .extend(score_with_annotations(Default::default()).parts);
    let xml = write_musicxml_draft(&score).unwrap();
    assert_eq!(
        xml.matches("<ending number=\"1\" type=\"start\"/>").count(),
        2
    );
    assert_eq!(
        xml.matches("<ending number=\"1\" type=\"stop\"/>").count(),
        2
    );
    assert_eq!(xml.matches("<repeat direction=\"backward\"/>").count(), 2);
}

#[test]
fn refuses_conflicting_endings_between_parts() {
    let mut score = score_with_annotations(super::super::MeasureAnnotations {
        endings: vec!["1".into()],
        ending_span: Some(1),
        ..Default::default()
    });
    score.parts.extend(
        score_with_annotations(super::super::MeasureAnnotations {
            endings: vec!["2".into()],
            ending_span: Some(1),
            ..Default::default()
        })
        .parts,
    );
    assert!(write_musicxml_draft(&score)
        .unwrap_err()
        .to_string()
        .contains("conflicting repeat endings"));
}

#[test]
fn refuses_repeat_endings_when_part_measure_counts_differ() {
    let mut score = score_with_annotations(super::super::MeasureAnnotations {
        endings: vec!["1".into()],
        ending_span: Some(1),
        ..Default::default()
    });
    let mut other = score_with_annotations(Default::default()).parts.remove(0);
    other.measures.clear();
    score.parts.push(other);
    assert!(write_musicxml_draft(&score)
        .unwrap_err()
        .to_string()
        .contains("misaligned parts"));
}

#[test]
fn grace_slash_matches_unaccented_grace() {
    let mut event = NotatedEvent {
        symbol: 0,
        x: 0.0,
        kind: EventKind::Note,
        note_type: "eighth".into(),
        dots: 0,
        voice: 1,
        chord: false,
        grace: "unacc".into(),
        tuplet: "none".into(),
        step: Some('C'),
        octave: Some(4),
        alter: 0,
        accidental: None,
        tie: false,
        unpitched: false,
        stem: None,
        marks: Vec::new(),
        onset: None,
        onset_probability: 0.0,
        rhythm_evidence: None,
        copied: false,
    };
    let item = VoiceItem {
        event: Some(0),
        duration: Ratio::from_integer(0),
        tuplet_mark: None,
    };
    let mut xml = String::new();
    note(
        &mut xml,
        &event,
        &item,
        0,
        1,
        1,
        (TieMark::default(), &[], None, false, 0),
    )
    .unwrap();
    assert!(xml.contains("<grace slash=\"yes\"/>"));
    event.grace = "acc".into();
    xml.clear();
    note(
        &mut xml,
        &event,
        &item,
        0,
        1,
        1,
        (TieMark::default(), &[], None, false, 0),
    )
    .unwrap();
    assert!(xml.contains("<grace/>"));
    assert!(!xml.contains("slash="));
}

#[test]
fn note_writes_tie_endpoints_and_carried_alteration() {
    let event = NotatedEvent {
        symbol: 0,
        x: 0.0,
        kind: EventKind::Note,
        note_type: "quarter".into(),
        dots: 0,
        voice: 1,
        chord: false,
        grace: "none".into(),
        tuplet: "none".into(),
        step: Some('F'),
        octave: Some(4),
        alter: 0,
        accidental: None,
        tie: true,
        unpitched: false,
        stem: None,
        marks: vec![],
        onset: None,
        onset_probability: 0.0,
        rhythm_evidence: None,
        copied: false,
    };
    let item = VoiceItem {
        event: Some(0),
        duration: Ratio::from_integer(1),
        tuplet_mark: None,
    };
    let mut xml = String::new();
    let beams = Beams {
        marks: vec![(1, "begin"), (2, "forward hook")],
        stem: Some("up"),
    };
    note(
        &mut xml,
        &event,
        &item,
        1,
        1,
        1,
        (
            TieMark {
                start: true,
                stop: true,
                alter: Some(1),
            },
            &[("start", 1)],
            Some(&beams),
            true,
            0,
        ),
    )
    .unwrap();
    assert!(xml.contains("<step>F</step><alter>1</alter>"));
    assert!(xml.contains("<tie type=\"stop\"/><tie type=\"start\"/>"));
    assert!(xml.contains("<tied type=\"stop\"/><tied type=\"start\"/>"));
    assert!(xml.contains("<slur type=\"start\" number=\"1\"/>"));
    assert!(xml.contains("<arpeggiate/>"));
    assert!(xml.contains("<stem>up</stem>"));
    assert!(xml.contains("<beam number=\"1\">begin</beam><beam number=\"2\">forward hook</beam>"));
}
