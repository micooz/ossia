use super::*;
use ossia_types::{PlaybackNote, SampleInstrument};

fn play(upper: &[&[u8]], lower: &[&[u8]]) -> [Vec<Option<f64>>; 2] {
    let mut notes = Vec::new();
    let mut parts = [Vec::new(), Vec::new()];
    for (hand, rows) in [upper, lower].into_iter().enumerate() {
        let duration = 384 / rows.len() as u64;
        for (j, row) in rows.iter().enumerate() {
            for &pitch in *row {
                let tick = j as u64 * duration;
                parts[hand].push(notes.len());
                notes.push((
                    PlaybackNote {
                        pitch,
                        piano_sustain_seconds: None,
                        expression: None,
                        piano_delay_seconds: None,
                        piano_balance_gain: None,
                        instrument: SampleInstrument::Piano,
                        part_id: "piano".into(),
                        tremolo: None,
                        unpitched: None,
                        velocity: Some(90),
                        start_seconds: tick as f64 / 96.,
                        duration_seconds: duration as f64 / 96.,
                        ornament_anchor: None,
                    },
                    tick,
                    hand,
                    hand as u8,
                ));
            }
        }
    }
    let original = notes.clone();
    shape([&parts[0], &parts[1]], &mut notes);
    let gains = parts.map(|part| {
        part.into_iter()
            .map(|i| notes[i].0.piano_balance_gain.take())
            .collect()
    });
    assert_eq!(notes, original);
    gains
}

fn softened(gain: &Option<f64>) -> bool {
    gain.is_some_and(|g| (0.7..1.).contains(&g))
}

#[test]
fn either_hand_can_carry_the_phrase_over_a_repeated_chord() {
    let right = play(&[&[64], &[65], &[67], &[69]], &[&[36, 43, 52][..]; 8]);
    assert!(right[0].iter().all(Option::is_none));
    assert!(right[1].iter().all(softened));
    assert!(right[1][0] > right[1][1]);
    let left = play(&[&[67, 71, 76][..]; 8], &[&[53], &[50], &[52], &[48]]);
    assert!(left[0].iter().all(softened));
    assert!(left[1].iter().all(Option::is_none));
}

#[test]
fn moving_inner_line_survives_repeated_outer_tones() {
    let right = play(
        &[&[60, 64, 72], &[60, 65, 72], &[60, 67, 72], &[60, 69, 72]],
        &[&[43, 50][..]; 4],
    );
    for chord in right[0].as_chunks::<3>().0 {
        assert!(softened(&chord[0]) && softened(&chord[2]));
        assert_eq!(chord[1], None);
    }
    assert!(right[1].iter().all(softened));
}

#[test]
fn avoid_parallel_lines_counterpoint_and_ambiguous_textures() {
    let phrase: &[&[u8]] = &[&[64], &[65], &[67], &[69]];
    for other in [
        &[&[52][..], &[53], &[55], &[57]],
        &[&[53][..], &[50], &[52], &[48]],
        &[&[40, 48][..], &[40, 50], &[40, 52], &[40, 53]],
        &[&[65, 70][..]; 4],
    ] {
        assert!(play(phrase, other)
            .into_iter()
            .flatten()
            .all(|g| g.is_none()));
    }
    assert!(play(&[&[60, 64][..]; 4], &[&[43, 50][..]; 4])
        .into_iter()
        .flatten()
        .all(|g| g.is_none()));
}

#[test]
fn a_broken_chord_can_support_a_continuous_line() {
    let result = play(
        &[&[64], &[65], &[67], &[69]],
        &[&[36], &[43], &[52], &[43], &[36], &[43], &[52], &[43]],
    );
    assert!(result[0].iter().all(Option::is_none));
    assert!(result[1].iter().all(softened));
}

#[test]
fn an_oscillating_stepwise_countermelody_is_not_an_ostinato_chord() {
    let result = play(&[&[64], &[65], &[67], &[69]], &[&[43], &[45], &[43], &[45]]);
    assert!(result.into_iter().flatten().all(|g| g.is_none()));
}

#[test]
fn the_same_accompaniment_pitch_keeps_its_level_across_changes_of_voicing() {
    let result = play(
        &[&[64], &[65], &[67], &[69]],
        &[&[36, 43, 55], &[43, 55], &[36, 43, 55], &[43, 55]],
    );
    assert!(result[1].iter().all(softened));
    assert_eq!(result[1][1], result[1][3]);
}

#[test]
fn a_reiterated_bass_can_move_to_a_new_harmony_without_becoming_a_trill() {
    let result = play(
        &[&[64], &[65], &[67], &[69]],
        &[&[43], &[43], &[43], &[43], &[45], &[45], &[45], &[45]],
    );
    assert!(result[1].iter().all(softened));
}
