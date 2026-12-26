use super::*;
use ossia_types::PlaybackNoteGroup;

fn test_beat(events: &[(u8, usize, f64, f64)], length: f64, blocked: &[&str]) -> Vec<Option<f64>> {
    let mut notes = vec![];
    let mut groups = vec![];
    for &(pitch, staff, start, duration) in events {
        if pitch != 0 {
            notes.push(PlaybackNote {
                expression: None,
                piano_delay_seconds: None,
                piano_balance_gain: None,
                piano_sustain_seconds: None,
                velocity: Some(72),
                tremolo: None,
                ornament_anchor: None,
                unpitched: None,
                pitch,
                part_id: "piano".into(),
                instrument: SampleInstrument::Piano,
                start_seconds: start * length,
                duration_seconds: duration * length,
            });
        }
        groups.push(PlaybackNoteGroup {
            staff_index: Some(staff),
            pitches: if pitch == 0 { vec![] } else { vec![pitch] },
            element_ids: vec![pitch.to_string()],
            voice: None,
            start_seconds: Some(start * length),
            duration_seconds: Some(duration * length),
            playhead_seconds: None,
            part_id: Some("piano".into()),
        });
    }
    notes.sort_by(|a, b| a.start_seconds.total_cmp(&b.start_seconds));
    groups.sort_by(|a, b| a.start_seconds.partial_cmp(&b.start_seconds).unwrap());
    let original = notes.clone();
    shape_beat(
        &mut notes,
        &groups,
        &blocked.iter().copied().collect(),
        0.,
        length,
    );
    let extra: Vec<_> = notes
        .iter_mut()
        .map(|note| note.piano_sustain_seconds.take())
        .collect();
    assert_eq!(notes, original);
    extra
}

const CHORD: [(u8, usize, f64, f64); 5] = [
    (36, 1, 0., 0.5),
    (43, 1, 0., 0.5),
    (64, 0, 0., 0.5),
    (43, 1, 0.5, 0.5),
    (65, 0, 0.5, 0.5),
];

#[test]
fn supports_bass_without_blurring_repeated_or_stepwise_notes() {
    let extra = test_beat(&CHORD, 1., &[]);
    assert!(extra[0].is_some_and(|s| s > 0.2 && s <= 0.5));
    assert!(extra[1..].iter().all(Option::is_none));
}

#[test]
fn lifts_on_bass_changes_and_avoids_detached_or_rushed_passages() {
    for pitch in [32, 35, 37, 38, 41] {
        let mut changed = CHORD;
        changed[3].0 = pitch;
        assert!(test_beat(&changed, 1., &[]).iter().all(Option::is_none));
    }
    assert!(test_beat(&CHORD, 0.4, &[]).iter().all(Option::is_none));
    assert!(test_beat(&CHORD, 1., &["43"]).iter().all(Option::is_none));
    for event in [(0, 1, 0.5, 0.5), (62, 0, 0.25, 0.25)] {
        let mut broken = CHORD.to_vec();
        broken.push(event);
        assert!(test_beat(&broken, 1., &[]).iter().all(Option::is_none));
    }
    let mut short = CHORD;
    short[0].3 = 0.25;
    assert!(test_beat(&short, 1., &[]).iter().all(Option::is_none));
}

#[test]
fn broken_triads_ring_until_restrike_but_scales_and_changing_chords_stay_clear() {
    for hand in [vec![36, 43, 48], vec![36, 43, 52, 43]] {
        let n = hand.len() as f64;
        let mut notes = vec![(64, 0, 0., 1.)];
        notes.extend(
            hand.iter()
                .enumerate()
                .map(|(i, &p)| (p, 1, i as f64 / n, 1. / n)),
        );
        let extra = test_beat(&notes, 1., &[]);
        assert!(extra[1].is_some_and(|s| s > 0.2 && s <= 1. - 1. / n));
        if n == 4. {
            assert!(extra[2].is_some_and(|s| s <= 0.25));
        }
        notes[2].0 = 38;
        assert!(test_beat(&notes, 1., &[]).iter().all(Option::is_none));
    }
}

#[test]
fn changes_of_harmony_above_a_static_bass_also_lift_the_pedal() {
    let mut changed = CHORD.to_vec();
    changed.extend([(67, 0, 0., 0.5), (69, 0, 0.5, 0.5)]);
    assert!(test_beat(&changed, 1., &[]).iter().all(Option::is_none));
}
