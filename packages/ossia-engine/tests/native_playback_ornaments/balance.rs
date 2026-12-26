use super::compile_playback;

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn balance_follows_the_moving_hand_and_releases_for_counterpoint() {
    let (_, _, playback, _) = compile_playback(
        r#"\version "2.27.6"
\score {
  \new PianoStaff <<
    \new Staff {
      e'4 f' g' a' |
      \repeat unfold 8 { <g' b' e''>8 } |
      g'4 f' a' g' |
    }
    \new Staff {
      \clef bass
      \repeat unfold 8 { <c, g, e>8 } |
      f4 d e c |
      c4 e d f |
    }
  >>
  \layout {}
  \midi { \tempo 4 = 60 }
}"#,
    );
    let mut softened = [0; 3];
    assert_eq!(playback.notes.len(), 64);
    for note in &playback.notes {
        let bar = (note.start_seconds / 4.) as usize;
        let accompaniment = match bar {
            0 => note.pitch < 60,
            1 => note.pitch > 60,
            _ => false,
        };
        assert_eq!(note.piano_balance_gain.is_some(), accompaniment, "{note:?}");
        softened[bar] += usize::from(accompaniment);
    }
    assert_eq!(softened, [24, 24, 0]);
}
