use ossia_score::{build_index, serialize, tokenize, TokenKind};

#[test]
fn text_blocks_do_not_hide_subsequent_music() {
    for prefix in [
        r#"\header { title = "中文" subtitle = \markup { \bold "音阶" } }"#,
        r"\layout { }",
        r"\paper { }",
    ] {
        for score in [r"\new Staff \Music", r"\new Staff { \new Voice \Music }"] {
            let source = format!("\u{feff}{prefix}\r\nUnused = {{ r1 | }}\r\nMusic = {{ \\clef treble \\time 4/4 c4 d e f | g4 a b c' | }}\r\n\\score {{ {score} \\layout {{ }} }}");
            let tokens = tokenize(&source);
            assert_eq!(serialize(&tokens), source);
            assert_eq!(
                tokens.iter().filter(|t| t.kind == TokenKind::Note).count(),
                8
            );
            let index = build_index(&source);
            assert_eq!(index.measure_count(), Ok(2), "{source}");
            assert_eq!(index.staves[0].voices, vec!["Music"]);
        }
        let source = format!("{prefix} \\score {{ \\new Staff {{ c'1 | }} \\layout {{ }} }}");
        assert_eq!(build_index(&source).measure_count(), Ok(1));
    }
}

#[test]
fn decoration_aliases_do_not_discard_measure_index() {
    let source = r#"
D = \tweak Stem.direction #DOWN \etc
U = \tweak Stem.direction #UP \etc
Music = \relative c' {
  \mark \markup A \U c4 d \change Staff = "1" | \D e4 f |
}
\score { \new Staff \Music }
"#;
    let index = build_index(source);
    assert_eq!(index.measure_count(), Ok(2), "{index:?}");
    assert_eq!(
        index
            .voice("Music")
            .unwrap()
            .measures
            .iter()
            .map(|measure| (measure.measure_start, measure.measure_end))
            .collect::<Vec<_>>(),
        vec![(1, 1), (2, 2)]
    );
}

#[test]
fn named_voice_context_is_music_but_layout_context_is_not() {
    let source = r#"\score { \new Staff { \context Voice = "melody" { c'4 d'4 } } } \layout { \context { \Voice \override Stem.direction = #UP } }"#;
    let notes: Vec<_> = tokenize(source)
        .into_iter()
        .filter(|t| t.kind == TokenKind::Note)
        .map(|t| t.raw)
        .collect();
    assert_eq!(notes, ["c'4", "d'4"]);
}

#[test]
fn repeated_named_voice_fragments_are_indexed_by_measure() {
    let source = r#"\version "2.24"
\score { \new Staff = "P1" {
  << { << \context Voice = "ossia-voice-1" { c'2 d'2 }
             \context Voice = "ossia-voice-2" { e'1 } >> }
     \new Voice { \time 4/4 } >> \bar "|" %{ end measure 1 %}
  << { << \context Voice = "ossia-voice-1" { f'1 }
             \context Voice = "ossia-voice-2" { g'2 a'2 } >> }
     \new Voice { } >> \bar "|" %{ end measure 2 %}
} }"#;
    let index = build_index(source);
    assert_eq!(index.measure_count(), Ok(2), "{index:?}");
    let report = ossia_score::analyze_source(source);
    assert_eq!(report.events.len(), 6, "{report:?}");
    assert_eq!(
        report
            .events
            .iter()
            .filter(|event| event.measure == Some(2))
            .count(),
        3
    );
    let location = ossia_score::resolve_locator(
        &index,
        &ossia_score::Locator {
            staff_index: 0,
            measure_start: 2,
            measure_end: 2,
            voice: None,
        },
    )
    .unwrap();
    assert_eq!(location.spans.len(), 2);
    assert!(location.spans.iter().all(|span| {
        let text = &source[span.byte_start..span.byte_end];
        !text.contains("c'2") && !text.contains("e'1") && !text.contains('{') && !text.contains('}')
    }));
}

#[test]
fn segmented_voice_index_refuses_sequential_voices_and_transposition() {
    let sequential = r#"\score { \new Staff {
      << { { \context Voice = "ossia-voice-1" { c'1 }
             \context Voice = "ossia-voice-2" { d'1 } } }
         \new Voice { \time 4/4 } >> \bar "|"
    } }"#;
    assert!(build_index(sequential).measure_count().is_err());
    let repeated = r#"\score { \new Staff {
      \repeat volta 2 { << { \context Voice = "ossia-voice-1" { c'1 } }
        \new Voice { \time 4/4 } >> \bar "|" }
    } }"#;
    assert_eq!(build_index(repeated).measure_count(), Ok(1));
    let transposed = r#"\score { \new Staff { \transpose c d {
      << { \context Voice = "ossia-voice-1" { c'1 } }
         \new Voice { \time 4/4 } >> \bar "|"
    } } }"#;
    assert!(build_index(transposed).measure_count().is_err());
}

#[test]
fn staccato_prefix_does_not_extend_the_note_or_rest() {
    let source = r#"name_with_words = "g'2_." \score { { g'2_\staccato r4_\fermata a'4_. } }"#;
    let tokens = tokenize(source);
    assert_eq!(serialize(&tokens), source);
    assert_eq!(tokens[0].raw, "name_with_words");
    assert_eq!(
        tokens
            .iter()
            .filter(|t| matches!(t.kind, TokenKind::Note | TokenKind::Rest))
            .map(|t| t.raw.as_str())
            .collect::<Vec<_>>(),
        ["g'2", "r4", "a'4"]
    );
}
