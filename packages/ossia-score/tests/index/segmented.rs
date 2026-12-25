use crate::{analyze_source, build_index, measure_selection, Locator};

const PIANO: &str = r#"\score { \new PianoStaff <<
  \new Staff = Upper {
    << { \context Voice = "ossia-voice-0-1" \with { \autoBeamOff } { c''4 \tenuto d''2 } }
       \new Voice { \time 3/4 } >> \bar "|"
    << { \context Voice = "ossia-voice-0-1" { e''2. } } \new Voice { } >> \bar "|."
  }
  \new Staff = Lower {
    << { \context Voice = "ossia-voice-1-5" { c2. } } \new Voice { \clef "bass" } >> \bar "|"
    << { \context Voice = "ossia-voice-1-5" { g2. } } \new Voice { } >> \bar "|."
  }
>> }"#;

fn selected(source: &str, staff_index: usize, measure: u32) -> Vec<&str> {
    let index = build_index(source);
    assert_eq!(index.measure_count(), Ok(2));
    let region = measure_selection(
        &index,
        &Locator {
            staff_index,
            measure_start: measure,
            measure_end: measure,
            voice: None,
        },
    )
    .unwrap();
    region
        .spans
        .iter()
        .map(|s| source[s.byte_start..s.byte_end].trim())
        .collect()
}

#[test]
fn tenuto_keeps_segmented_voice_and_next_bar_indexed() {
    assert_eq!(selected(PIANO, 0, 1), [r"c''4 \tenuto d''2"]);
    assert_eq!(selected(PIANO, 0, 2), ["e''2."]);
    let analysis = analyze_source(PIANO);
    assert!(analysis.reasons.is_empty(), "{:?}", analysis.reasons);
    assert_eq!(analysis.events.len(), 5);
}

#[test]
fn staff_switch_selects_notes_on_their_display_staff_once() {
    let source = PIANO.replace(
        r"c''4 \tenuto d''2",
        r"c''4 \change Staff = Lower d'4 \change Staff = Upper e''4",
    );
    assert_eq!(selected(&source, 0, 1), ["c''4", "e''4"]);
    let mut bass = selected(&source, 1, 1);
    bass.sort();
    assert_eq!(bass, ["c2.", "d'4"]);
    assert_eq!(selected(&source, 0, 2), ["e''2."]);
    let analysis = analyze_source(&source);
    assert!(analysis.reasons.is_empty(), "{:?}", analysis.reasons);
    assert_eq!(analysis.events.len(), 6);
    assert_eq!(
        analysis
            .events
            .iter()
            .filter(|e| e.measure == Some(1))
            .count(),
        4
    );
}

#[test]
fn unresolved_or_unbalanced_staff_switch_does_not_claim_a_measure_index() {
    for bar in [
        r"c''4 \change Staff = Missing d'2 \change Staff = Upper",
        r"c''4 \change Staff = Lower d'2",
        r"c''4 \change Voice = Lower d'2 \change Staff = Upper",
        r"c''4 \unknown d'2",
    ] {
        assert!(
            build_index(&PIANO.replace(r"c''4 \tenuto d''2", bar))
                .measure_count()
                .is_err(),
            "{bar}"
        );
    }
}

#[test]
fn a_named_voice_retains_its_whole_measure_when_its_last_notes_move() {
    let bar = r#"c''4 \change Staff = "Lower" d'4 e'4 \change Staff = Upper"#;
    let source = PIANO.replace(r"c''4 \tenuto d''2", bar);
    assert_eq!(selected(&source, 0, 1), ["c''4"]);
    assert_eq!(selected(&source, 1, 1), ["d'4 e'4", "c2."]);
    let index = build_index(&source);
    let region = measure_selection(
        &index,
        &Locator {
            staff_index: 0,
            measure_start: 1,
            measure_end: 2,
            voice: Some(index.staves[0].voices[0].clone()),
        },
    )
    .unwrap();
    let music: Vec<_> = region
        .spans
        .iter()
        .map(|s| source[s.byte_start..s.byte_end].trim())
        .collect();
    assert_eq!(music, [bar, "e''2."]);
}

#[test]
fn only_top_level_changes_to_an_unambiguous_piano_sibling_are_supported() {
    let source = PIANO.replace(
        r"c''4 \tenuto d''2",
        r"c''4 \change Staff = Lower d'2 \change Staff = Upper",
    );
    for invalid in [
        source.replace("PianoStaff", "StaffGroup"),
        source.replace(
            r"\new Staff = Lower",
            r"\new Staff = Lower { c1 } \new Staff = Lower",
        ),
        source.replace(
            r"\change Staff = Lower d'2",
            r"{ \change Staff = Lower d'2 }",
        ),
    ] {
        assert!(build_index(&invalid).measure_count().is_err());
    }
}

#[test]
fn written_articulation_and_ornament_suffixes_preserve_pitch_and_measure_order() {
    for command in [
        "accent",
        "marcato",
        "staccato",
        "staccatissimo",
        "tenuto",
        "portato",
        "breathe",
        "caesura",
        "upbow",
        "downbow",
        "open",
        "thumb",
        "stopped",
        "snappizzicato",
        "trill",
        "turn",
        "reverseturn",
        "mordent",
        "prall",
        "prallprall",
    ] {
        let source = PIANO.replace("tenuto", command);
        let analysis = analyze_source(&source);
        assert!(
            analysis.reasons.is_empty(),
            "{command}: {:?}",
            analysis.reasons
        );
        assert_eq!(analysis.events.len(), 5, "{command}");
        assert_eq!(selected(&source, 0, 2), ["e''2."]);
    }
}

#[test]
fn a_second_voice_can_start_on_a_sibling_and_move_repeatedly() {
    let extra = r#"\context Voice = "ossia-voice-1-7" {
        \voiceTwo \change Staff = Upper a'4 \change Staff = Lower g4
        \change Staff = Upper b'4 \change Staff = Lower
    }"#;
    let first = r#"\context Voice = "ossia-voice-1-5" { c2. }"#;
    let source = PIANO.replace(first, &format!("<< {first} {extra} >>"));
    assert_eq!(
        selected(&source, 0, 1),
        [r"c''4 \tenuto d''2", "a'4", "b'4"]
    );
    assert_eq!(selected(&source, 1, 1), ["c2.", "g4"]);
    assert_eq!(selected(&source, 1, 2), ["g2."]);
}

#[test]
fn a_moved_tuplet_note_can_fill_a_staff_with_only_a_timing_skip() {
    let source = PIANO
        .replace(
            r#"\context Voice = "ossia-voice-0-1" \with { \autoBeamOff } { c''4 \tenuto d''2 }"#,
            "",
        )
        .replace(r"\time 3/4", r"\time 3/4 s2.")
        .replace(
            "c2.",
            r"\tuplet 3/2 { c4 g4 \change Staff = Upper e'4 } \change Staff = Lower c4",
        );
    assert_eq!(selected(&source, 0, 1), ["e'4"]);
    assert_eq!(selected(&source, 1, 1), ["c4 g4", "c4"]);
    assert_eq!(selected(&source, 0, 2), ["e''2."]);
    assert!(build_index(&source.replace("Upper e'4", "Lower e'4"))
        .measure_count()
        .is_err());
}

#[test]
fn persistent_directions_keep_the_written_measures_and_voice_selection() {
    let source = r#"\score { \new Staff {
        \repeat volta 2 {
            << { \context Voice = "ossia-voice-1" { g'1 } }
               \context Voice = "ossia-directions-0" { \key g \major <>\sustainOn s1 } >>
        }
        << { \context Voice = "ossia-voice-1" { a'1 } }
           \context Voice = "ossia-directions-0" { s2 <>\sustainOff s2 } >> \bar "|."
    } }"#;
    assert_eq!(selected(source, 0, 1), ["g'1"]);
    assert_eq!(selected(source, 0, 2), ["a'1"]);
    assert_eq!(build_index(source).staves[0].voices.len(), 1);
    for invalid in [
        source.replace("ossia-directions-0", "other"),
        source.replace("s1", "b'1"),
        source.replace("s1", "<c' e'>1"),
        source.replace("s1", r"\unknown s1"),
    ] {
        assert!(build_index(&invalid).measure_count().is_err(), "{invalid}");
    }
}

#[test]
fn implicit_measures_keep_directions_out_of_music_selections() {
    let source = r#"\score { \new Staff {
      << { \once \hideNotes c'4 s4 e'2 } \new Voice { \time 4/4 } >> \bar "|"
      << { <f' a'>2 r2 } \new Voice { \mark \markup \line { "B" } } >> \bar "|."
    } }"#;
    assert_eq!(selected(source, 0, 1), [r"\once \hideNotes c'4 s4 e'2"]);
    assert_eq!(selected(source, 0, 2), ["<f' a'>2 r2"]);
    let analysis = analyze_source(source);
    assert!(analysis.reasons.is_empty(), "{:?}", analysis.reasons);
    assert_eq!(analysis.events.len(), 3);
    assert_eq!(analysis.events[0].pitches, [60]);
    assert_eq!(analysis.events[1].pitches, [64]);
    assert_eq!(analysis.events[2].pitches, [65, 69]);
    assert_eq!(analysis.events[2].measure, Some(2));
}

#[test]
fn implicit_measures_require_one_unambiguous_music_branch_and_a_bar() {
    let source = r#"\score { \new Staff { << { c'1 } \new Voice { \time 4/4 } >> \bar "|" } }"#;
    for ambiguous in [
        source.replace(r"\time 4/4", "e'1"),
        source.replace(r"\time 4/4", r"\unknown"),
        source.replace("c'1", r"\unknown c'1"),
        source.replace("c'1", r"<< { c'1 } { d'1 } >>"),
        source.replace("c'1", r#"c'2 \bar "|" d'2"#),
        source.replace("c'1", "c'1 | d'1"),
        source.replace("c'1", r"c'1 } { d'1"),
        source.replace(r#"\bar "|""#, ""),
    ] {
        assert!(
            build_index(&ambiguous).measure_count().is_err(),
            "{ambiguous}"
        );
    }
}

#[test]
fn staff_switch_resolves_a_local_sibling_when_pianos_reuse_staff_names() {
    let piano = PIANO
        .strip_prefix(r"\score { ")
        .unwrap()
        .strip_suffix(" }")
        .unwrap();
    let other = piano
        .replace("ossia-voice-0-", "ossia-voice-2-")
        .replace("ossia-voice-1-", "ossia-voice-3-");
    let first = piano.replace(
        r"c''4 \tenuto d''2",
        r"c''4 \change Staff = Lower d'2 \change Staff = Upper",
    );
    let source = format!(r"\score {{ << {first} {other} >> }}");
    assert_eq!(selected(&source, 1, 1), ["d'2", "c2."]);
    assert_eq!(selected(&source, 3, 1), ["c2."]);
}
