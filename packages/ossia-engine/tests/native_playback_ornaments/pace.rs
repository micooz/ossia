use super::*;

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn pace_written_tempo_and_piano_phrasing() {
    let source = r#"\version "2.27.6"
\score {
 \new PianoStaff <<
 \new Staff {
   \time 4/4
   e'4( f' g' a' | b' a' g' f') |
   e'4^\markup\italic "rit." f' g' a' |
   \tempo "a tempo" b'4 a' g' f' |
 }
 \new Staff { \clef bass \repeat unfold 4 { <c e g>4 q q q } }
 >>
 \layout {}
 \midi { \tempo 4 = 60 }
}
"#;
    let (layout, midi, playback, _) = compile_playback(source);
    let beats = playback.beats.as_ref().unwrap();
    assert!((playback.duration_seconds - 16.44).abs() < 0.001);
    let bounds = playback_measure_bounds(
        &build_index(source),
        &layout,
        &midi,
        MeasureRange { start: 3, end: 3 },
    )
    .unwrap();
    assert_eq!(bounds.start, 8.);
    assert!((bounds.end - 12.44).abs() < 0.001);
    assert_eq!(beats[12].start_seconds, bounds.end);
    assert!(beats[11].bpm < beats[10].bpm && beats[12].bpm == 60.);
    assert!(playback
        .columns
        .as_ref()
        .unwrap()
        .iter()
        .any(|c| c.start_seconds == bounds.end));
    for beat in beats {
        assert!(playback
            .notes
            .iter()
            .any(|n| n.start_seconds == beat.start_seconds));
        assert!(playback
            .groups
            .iter()
            .any(|g| g.start_seconds == Some(beat.start_seconds)));
    }
    let closing = playback
        .notes
        .iter()
        .filter(|n| n.start_seconds == 7.)
        .collect::<Vec<_>>();
    assert_eq!(closing.len(), 4);
    assert!(
        closing.iter().all(|n| n
            .piano_delay_seconds
            .is_some_and(|d| (0.02..0.04).contains(&d))),
        "{closing:?}"
    );
    assert_ne!(
        closing[0].piano_delay_seconds,
        closing[3].piano_delay_seconds
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn pace_midi_automation_wins_over_text() {
    let source = r#"\version "2.27.6"
\score {
 \new Staff {
  \tempo 4 = 84
  d'4 e' f' g' |
  a'4^\markup\italic "rit." \tempo 4 = 80 g'4 \tempo 4 = 76 f'4 \tempo 4 = 72 e'4 |
  \tempo 4 = 84 d'1 |
 }
 \layout {} \midi {}
}"#;
    let (_, _, p, _) = compile_playback(source);
    assert!((p.duration_seconds - 8.801371).abs() < 0.001);
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn pace_long_acceleration_repeats_and_releases() {
    let source = r#"\version "2.27.6"
\score {
 \new Staff {
  \time 4/4 \tempo 4 = 60
  \repeat volta 2 {
    c'4^"accel." d' e' f' | g' a' b' c'' |
    d''4^"a tempo" g' a' b' |
  }
  c''4^"rall." b' a' g' |
 }
 \layout {} \midi {}
}"#;
    let (_, _, p, _) = compile_playback(source);
    let beats = p.beats.as_ref().unwrap();
    assert_eq!(beats.len(), 28);
    for start in [0, 12] {
        assert!(beats[start + 7].bpm > beats[start + 4].bpm && beats[start + 4].bpm > 60.);
        assert_eq!(beats[start + 8].bpm, 60.);
    }
    assert!(beats[27].bpm < 60.);
    assert!((p.duration_seconds - (2. * 11.4 + 4.44)).abs() < 0.001);
}
