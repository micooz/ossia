use super::*;

fn parallel_notes() -> Vec<NotatedEvent> {
    [
        (0., 0., "quarter"),
        (1., 0., "half"),
        (20., 1., "eighth"),
        (32., 1.5, "eighth"),
    ]
    .into_iter()
    .enumerate()
    .map(|(symbol, (x, onset, kind))| NotatedEvent {
        symbol,
        x,
        kind: EventKind::Note,
        note_type: kind.into(),
        dots: 0,
        voice: 1,
        chord: false,
        grace: "none".into(),
        tuplet: "none".into(),
        step: Some('E'),
        octave: Some(if symbol == 1 { 3 } else { 5 }),
        alter: 0,
        accidental: None,
        tie: false,
        unpitched: false,
        stem: None,
        marks: vec![],
        onset: Some(onset),
        onset_probability: 1.,
        copied: false,
        rhythm_evidence: Some(crate::copisteria::RhythmEvidence {
            beats: (0..16)
                .map(|k| if k == onset as usize { 1. } else { 0. })
                .collect(),
            fractions: (0..48)
                .map(|k| {
                    if k == (onset.fract() * 48.) as usize {
                        1.
                    } else {
                        0.
                    }
                })
                .collect(),
            tuplets: vec![],
        }),
    })
    .collect()
}

#[test]
fn simultaneous_bar_length_note_has_its_own_voice() {
    let mut events = parallel_notes();
    let voices = assemble_voices(&mut events, &BTreeMap::new(), 8., true, Some(96)).unwrap();
    assert_eq!(voices.items.len(), 2);
    assert_eq!(
        voices.items[&1].iter().map(|i| i.event).collect::<Vec<_>>(),
        [Some(0), Some(2), Some(3)]
    );
    assert_eq!(events[1].voice, 2);
    assert_eq!(voices.items[&2][0].duration, Ratio::from_integer(2));
    assert_eq!(events[2].onset, Some(1.));
    assert_eq!(voices.scores.len(), 1);
}

#[test]
fn ambiguous_or_incomplete_notes_keep_their_original_group() {
    for change in 0..5 {
        let mut events = parallel_notes();
        match change {
            0 => events[1].onset_probability = 0.1,
            1 => events[1].x = 16.,
            2 => events[2].onset = Some(0.5),
            3 => {
                events.pop();
            }
            _ => events[1].kind = EventKind::Rest,
        }
        let voices = assemble_voices(&mut events, &BTreeMap::new(), 8., true, Some(96)).unwrap();
        assert_eq!(voices.items.len(), 1);
    }
}

#[test]
fn held_root_can_come_first_and_leaves_chord_members_with_the_moving_voice() {
    let mut events = parallel_notes();
    events[1].x = -1.0;
    let mut tone = events[2].clone();
    tone.symbol = 4;
    tone.step = Some('G');
    tone.chord = true;
    events.push(tone);
    for e in &mut events {
        e.voice = 2;
    }
    let voices = assemble_voices(&mut events, &BTreeMap::new(), 8., true, Some(96)).unwrap();
    assert_eq!(voices.items[&1].len(), 1);
    assert_eq!(voices.items[&1][0].event, Some(1));
    assert_eq!(
        voices.items[&2].iter().map(|i| i.event).collect::<Vec<_>>(),
        [Some(0), Some(2), Some(4), Some(3)]
    );
    assert!(events[4].chord);
    assert_eq!(events[4].voice, 2);
}
