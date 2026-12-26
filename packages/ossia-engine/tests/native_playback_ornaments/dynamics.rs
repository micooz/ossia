use super::{compile_playback, MidiFile};

fn original_velocity(midi: &MidiFile, pitch: u8) -> u8 {
    midi.tracks
        .iter()
        .flat_map(|track| &track.notes)
        .find(|event| event.note == pitch)
        .unwrap()
        .velocity
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn piano_dynamics_reach_the_unmarked_hand_but_not_a_soloist() {
    let source = r#"\version "2.27.6"
upper = { << { c''2\pp d''2\f } \\ { g'2 a'2 } >> }
lower = { \clef bass c2 d2 }
\score {
  <<
    \new Staff \with { midiInstrument = "flute" } { e''2 f''2 }
    \new PianoStaff <<
      \new Staff = "right" { \upper }
      \new Staff = "left" { \lower }
    >>
  >>
  \layout {} \midi {}
}
"#;
    let (_, midi, playback, _) = compile_playback(source);
    let raw = |pitch| original_velocity(&midi, pitch);
    assert_eq!(playback.notes.len(), 8);
    assert!(raw(72) < raw(74));
    assert_eq!(raw(48), raw(50));
    for note in &playback.notes {
        let expected = match note.pitch {
            48 | 67 => raw(72),
            50 | 69 => raw(74),
            pitch => raw(pitch),
        };
        assert_eq!(note.velocity, Some(expected), "{note:?}");
    }
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn independent_hand_dynamics_survive_playback() {
    let source = r#"\version "2.27.6"
\score {
  \new PianoStaff <<
    \new Staff { c''2\pp d''2\f }
    \new Staff { \clef bass c2\f d2\pp }
  >>
  \layout {} \midi {}
}
"#;
    let (_, midi, playback, _) = compile_playback(source);
    assert_eq!(playback.notes.len(), 4);
    for note in &playback.notes {
        assert_eq!(note.velocity, Some(original_velocity(&midi, note.pitch)));
    }
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn a_piano_hairpin_shapes_intervening_chords_and_preserves_articulation() {
    let (_, midi, playback, _) = compile_playback(
        r#"\version "2.27.6"
upper = \fixed c' { <c' e'>2.\p\< <d' f'>4\f }
lower = \fixed c { \clef bass c4 <d f>4 e4-. g4 }
\score {
  \new PianoStaff <<
    \new Staff { \upper }
    \new Staff { \lower }
  >>
  \layout {} \midi {}
}
"#,
    );
    let velocity = |pitch| {
        playback
            .notes
            .iter()
            .find(|n| n.pitch == pitch)
            .unwrap()
            .velocity
            .unwrap()
    };
    let raw = |pitch| original_velocity(&midi, pitch);
    assert_eq!(velocity(48), raw(72));
    assert_eq!(velocity(55), raw(74));
    assert_eq!(velocity(50), velocity(53));
    assert!(velocity(48) < velocity(50) && velocity(50) < velocity(52));
    let interpolated = (u16::from(raw(72)) + 2 * u16::from(raw(74)) + 1) / 3;
    assert_eq!(
        u16::from(velocity(52)),
        interpolated + u16::from(raw(52) - raw(48))
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn chord_repeats_stay_soft_in_both_the_inner_voice_and_the_other_hand() {
    let (_, _, playback, _) = compile_playback(
        r#"\version "2.27.6"
\score {
  \new PianoStaff <<
    \new Staff { << { c''1\pp } \\ { <e' g'>4 q q q } >> }
    \new Staff { \clef bass <c g>4 q q q }
  >>
  \layout {} \midi {}
}
"#,
    );
    let melody = playback.notes.iter().find(|n| n.pitch == 72).unwrap();
    assert_eq!(playback.notes.len(), 17);
    for note in &playback.notes {
        assert_eq!(note.velocity, melody.velocity, "{note:?}");
    }
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn shared_levels_follow_the_engines_dynamic_scale() {
    let (_, midi, playback, _) = compile_playback(
        r#"\version "2.27.6"
\score {
  \new PianoStaff <<
    \new Staff { c''4\ppppp c''\pppp c''\ppp c''\pp c''\p c''\mp
                 c''\mf c''\f c''\ff c''\fff c''\ffff c''\fffff }
    \new Staff { c4 c c c c c c c c c c c }
  >>
  \layout {} \midi {}
}
"#,
    );
    let levels: Vec<_> = midi
        .tracks
        .iter()
        .flat_map(|t| &t.notes)
        .filter(|n| n.note == 72)
        .map(|n| Some(n.velocity))
        .collect();
    assert_eq!(levels.len(), 12);
    for pitch in [48, 72] {
        let played: Vec<_> = playback
            .notes
            .iter()
            .filter(|n| n.pitch == pitch)
            .map(|n| n.velocity)
            .collect();
        assert_eq!(played, levels);
    }
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn inferred_pedal_respects_the_keyboard_and_written_pedal() {
    let source = r#"\version "2.27.6"
\score {
  \new PianoStaff <<
    \new Staff { \tempo 4 = 60 e'8( f' g' a' b' c'' d'' e'' ) }
    \new Staff { \clef bass <c, g,>8 g, <d, a,>8 a, <e, b,>8 b, <f, c>8 c }
  >>
  \layout {} \midi {}
}
"#;
    let (_, midi, playback, _) = compile_playback(source);
    assert!(midi.sustain.is_empty());
    let bass = playback.notes.iter().find(|n| n.pitch == 36).unwrap();
    assert_eq!(bass.duration_seconds, 0.5);
    assert!(bass.sounding_duration_seconds() > 0.7);
    assert!(bass.sounding_duration_seconds() <= 1.);
    let mut override_note = bass.clone();
    override_note.instrument = ossia_types::SampleInstrument::Guitar;
    assert_eq!(override_note.sounding_duration_seconds(), 0.5);
    assert!(playback
        .notes
        .iter()
        .filter(|n| n.pitch == 43)
        .all(|n| n.piano_sustain_seconds.is_none()));
    let explicit = source.replace("d'' e''", r"d''\sustainOn e''\sustainOff");
    let (_, midi, playback, _) = compile_playback(&explicit);
    assert!(!midi.sustain.is_empty());
    assert!(playback
        .notes
        .iter()
        .all(|n| n.piano_sustain_seconds.is_none()));
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn sustained_expression_respects_slurs_hairpins_and_detached_attacks() {
    let (_, midi, playback, _) = compile_playback(
        r#"\version "2.27.6"
\score {
  \new Staff \with { midiInstrument = "flute" } {
    c''1\p\< | d''4\f( e'' f'' g'') | a''4-. b''4-. c'''2 |
    d'''4_\markup\italic "dim." e''' f''' g''' | a'''1\p
  }
  \layout {} \midi {}
}"#,
    );
    let notes = &playback.notes;
    assert!(notes[0].expression.unwrap().end_gain > 1.);
    for (i, note) in notes[..8].iter().enumerate() {
        assert_eq!(note.velocity, Some(original_velocity(&midi, note.pitch)));
        assert_eq!(
            note.expression.is_some_and(|e| e.legato),
            (1..4).contains(&i)
        );
    }
    assert!(notes[5].duration_seconds < notes[4].duration_seconds * 0.6);
    for pair in notes[8..].windows(2) {
        assert!(pair[0].velocity > pair[1].velocity);
        assert!(pair[0].expression.unwrap().end_gain < 1.);
    }
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn italic_chord_direction_stays_with_its_anonymous_branch() {
    let (_, midi, playback, _) = compile_playback(
        r#"\version "2.27.6"
\score {
  \new Staff <<
    { <c'' e''>4_\markup { \italic "cresc." } q <d'' f''> <e'' g''> }
    \\
    { c'4 d' e' f' }
  >>
  \layout {} \midi {}
}"#,
    );
    for note in &playback.notes {
        let original = original_velocity(&midi, note.pitch);
        if note.pitch >= 72 && note.start_seconds > 0. {
            assert!(note.velocity.unwrap() > original, "{note:?}");
        } else {
            assert_eq!(note.velocity, Some(original));
        }
    }
}
