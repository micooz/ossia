use super::*;

fn staff(upper: &str, lower: &str) -> String {
    format!(
        r#"\score {{ \new Staff {{
        << \context Voice = "ossia-voice-treble" {{ \voiceThree {upper} }}
           \context Voice = "ossia-voice-bass" {{ \voiceFour {lower} }} >> \bar "|"
    }} }}"#
    )
}

#[test]
fn only_neutral_dots_in_a_single_active_slot_are_automatic() {
    for spacer in [
        "s1",
        "s 1",
        r"s 4 \ottava #0",
        r"\ottava #-1 s1",
        r"\revert Rest.staff-position \override NoteColumn.horizontal-shift = #2 s1",
        "s2 s4 s4",
        r"\once \omit DynamicText <>\f s 1",
        r"s 8*2/3 s 1*11/12",
    ] {
        let source = staff(r"c'4 \staccato d'4 ^\staccato e'4 _\staccato f'4-.", spacer);
        assert_eq!(
            automatic_staccatos(&source),
            [
                source.find(r"\staccato").unwrap(),
                source.find("-.").unwrap()
            ],
            "{source}"
        );
        let source = staff(spacer, r"<d' f'>2-\staccato r2");
        assert_eq!(
            automatic_staccatos(&source),
            [source.find(r"-\staccato").unwrap()],
            "{source}"
        );
    }
}

#[test]
fn preserve_polyphony_explicit_scripts_and_uncertain_structures() {
    for sibling in ["s2 r2", "r 4 s2.", "s4 c'2.", "<g b>2 s2", r"s2 \unknown"] {
        let source = staff(r"c''1 \staccato", sibling);
        assert!(automatic_staccatos(&source).is_empty(), "{source}");
    }
    for music in [
        r"\once \override Script.direction = #UP e'1 \staccato",
        r"e'1 -\tweak direction #DOWN \staccato",
        r"e'1 -\tweak extra-offset #(cons 0 0) \staccato",
        r"e'1 \staccatissimo",
        r"e'1 ^\staccato",
        r#"<< { e'1 \staccato } { c'1 } >>"#,
    ] {
        let source = staff(music, "s1");
        assert!(automatic_staccatos(&source).is_empty(), "{source}");
    }
    let source = staff(r"c'1 \staccato", "s1").replace("ossia-voice-", "choir-");
    assert!(automatic_staccatos(&source).is_empty());
}

#[test]
fn cross_staff_music_protects_the_destination_only_in_the_affected_bar() {
    let source = r#"\score { \new PianoStaff <<
        \new Staff = Upper {
            << \context Voice = "ossia-voice-a" { \voiceOne c''1 \staccato }
               \context Voice = "ossia-voice-b" { \voiceTwo s1 } >> \bar "|"
            << \context Voice = "ossia-voice-a" { \voiceOne d''1 \staccato }
               \context Voice = "ossia-voice-b" { \voiceTwo s1 } >> \bar "|."
        }
        \new Staff = Lower {
            << \context Voice = "ossia-voice-c" { \voiceTwo \change Staff = Upper g'1 \change Staff = Lower }
               \context Voice = "ossia-voice-d" { \voiceOne s1 } >> \bar "|"
            << \context Voice = "ossia-voice-c" { \voiceTwo g1 }
               \context Voice = "ossia-voice-d" { \voiceOne s1 } >> \bar "|."
        }
    >> }"#;
    assert_eq!(
        automatic_staccatos(source),
        [source.rfind(r"\staccato").unwrap()]
    );
}

#[test]
fn uncertain_events_never_count_as_spacers() {
    for other in [
        r"s2 g'2_\staccato",
        r"s2 g'2_\p",
        r"s2 r2_\fermata",
        "s2 gih'2",
        "s2 <gih' aih'>2",
        "s2 unrecognized",
        r"s2 \ottava #0 gih'2",
        r"s2 \once \omit DynamicText <>\other",
        r"s2 \grace { dih'8 } s2",
    ] {
        let source = staff(r"d''1 \staccato", other);
        assert!(automatic_staccatos(&source).is_empty(), "{source}");
    }
}

#[test]
fn staccato_direction_is_local_to_the_affected_event() {
    for music in [
        r"\once \override Script.direction = #UP gih'2 \staccato d'2 \staccato",
        r"\once \override Script.direction = #UP geh'2 d'2 \staccato",
        r"c'2 -\tweak direction #UP -\tweak extra-offset #'(0 . 0) \staccato d'2 \staccato",
        r"c'2 -\tweak extra-offset #'(0 . 0) -\tweak direction #DOWN \staccato d'2 \staccato",
        r"c'2 -\tweak circled-tip ##t \< d'2 \staccato \!",
        r"c'2 -\tweak direction #DOWN \staccato d'2 \staccato",
        r"\once \override Script.direction = #DOWN <c' e'>2 \staccato d'2 \staccato",
        r"\once \override Script.direction = #UP r 2 d'2 \staccato",
        r"\override Script.direction = #DOWN c'2 \staccato \revert Script.direction d'2 \staccato",
        r"c'2 -\tweak direction #ly:script-interface::calc-direction \staccato d'2 \staccato",
    ] {
        let source = staff(music, "s 1");
        assert_eq!(
            automatic_staccatos(&source),
            [source.rfind(r"\staccato").unwrap()],
            "{source}"
        );
    }
    let source = staff(
        r"d'2 \staccato \once \override Script.direction = #DOWN e'2 \staccato",
        "s1",
    );
    assert_eq!(
        automatic_staccatos(&source),
        [source.find(r"\staccato").unwrap()]
    );
    let source = staff(
        r"\override Script.direction = #DOWN c'2 \staccato d'2 \staccato",
        "s1",
    );
    assert!(automatic_staccatos(&source).is_empty());
}
