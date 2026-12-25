use super::build_index;

#[test]
fn converter_numbered_slurs_keep_measure_locations() {
    let source = include_str!("../../../tests/fixtures/musicxml-conversion/overlapping-slurs.ly");
    let index = build_index(source);
    assert_eq!(index.measure_count(), Ok(2), "{index:#?}");
    let voice = index.voice(&index.staves[0].voices[0]).unwrap();
    let measures = voice.indexed_measures().collect::<Vec<_>>();
    assert_eq!(measures.len(), 2);
    assert!(source[measures[0].span.byte_start..measures[0].span.byte_end].contains("\\=1("));
    assert!(!source[measures[1].span.byte_start..measures[1].span.byte_end].contains("\\=1)"));
    assert!(source[measures[1].span.byte_start..measures[1].span.byte_end].contains("\\=2)"));
}

#[test]
fn converter_lyrics_and_repeated_measure_keep_source_locations() {
    let source = include_str!("../../../tests/fixtures/musicxml-conversion/expressions.ly");
    let index = build_index(source);
    assert_eq!(index.measure_count(), Ok(1), "{index:#?}");
    assert_eq!(index.staves.len(), 1);
    assert_eq!(index.staves[0].voices.len(), 1);
    let selection = crate::measure_selection(
        &index,
        &ossia_types::Locator {
            staff_index: 0,
            measure_start: 1,
            measure_end: 1,
            voice: None,
        },
    )
    .unwrap();
    assert!(selection
        .spans
        .iter()
        .any(|span| source[span.byte_start..span.byte_end].contains("g' 4")));
}

#[test]
fn converter_repeat_tracks_each_measure_and_rejects_nested_repeat() {
    let source = r#"\score { \new Staff = "P" {
      \repeat volta 2 {
        << { << \context Voice = "ossia-voice-1" { c'1 } \addlyrics { "one" } >> } \new Voice { \time 4/4 } >> \bar "|"
        << { << \context Voice = "ossia-voice-1" { d'1 } \addlyrics { "two" } >> } \new Voice { <>\p } >>
      }
      << { << \context Voice = "ossia-voice-1" { e'1 } >> } \new Voice { } >> \bar "|."
    } }"#;
    let index = build_index(source);
    assert_eq!(index.measure_count(), Ok(3), "{index:#?}");
    let voice = index.voice(&index.staves[0].voices[0]).unwrap();
    let measures = voice.indexed_measures().collect::<Vec<_>>();
    assert_eq!(measures.len(), 3);
    for (measure, pitch) in measures.iter().zip(["c'1", "d'1", "e'1"]) {
        assert!(source[measure.span.byte_start..measure.span.byte_end].contains(pitch));
    }
    let nested = source.replace("d'1", "\\repeat volta 2 { d'1 }");
    assert!(build_index(&nested).measure_count().is_err());
}

#[test]
fn scaled_silence_preserves_a_shared_span_and_the_following_number() {
    let source = r#"Music = { \time 3/4 c'2. s2.*2*2 | d'2. | } \score { \new Staff \Music }"#;
    let index = build_index(source);
    assert_eq!(index.measure_count(), Ok(6));
    let voice = index.voice("Music").unwrap();
    let spans = voice
        .indexed_measures()
        .map(|m| {
            (
                m.measure_start,
                m.measure_end,
                source[m.span.byte_start..m.span.byte_end].trim(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        spans,
        [
            (1, 1, "\\time 3/4 c'2."),
            (2, 5, "s2.*2*2 |"),
            (6, 6, "d'2. |")
        ]
    );
}

#[test]
fn indexes_tuplets_grace_notes_and_scaled_skips_with_explicit_bars() {
    let source = r#"Music = { \time 4/4 \slashedGrace { b'16 } \tuplet 3/2 { c'8 d'8 e'8 } s1*3/4 | f'1 | } \score { \new Staff \Music }"#;
    let index = build_index(source);
    assert_eq!(index.measure_count(), Ok(2), "{index:#?}");
    let selection = crate::measure_selection(
        &index,
        &ossia_types::Locator {
            staff_index: 0,
            measure_start: 2,
            measure_end: 2,
            voice: None,
        },
    )
    .unwrap();
    assert!(selection
        .spans
        .iter()
        .any(|span| source[span.byte_start..span.byte_end].contains("f'1")));
}

#[test]
fn indexes_after_grace_with_scaled_skips() {
    for source in [
        r#"Music = { \time 4/4 \afterGrace c'4 { d'16 } s1*3/4 | f'1 | } \score { \new Staff \Music }"#,
        r#"Music = { \time 4/4 \afterGrace 15/16 <c' e'>4*2 { d'16 } s1*1/2 | f'1 | } \score { \new Staff \Music }"#,
        r#"Music = { \time 4/4 \afterGrace { c'4 } { d'16 } s1*3/4 | f'1 | } \score { \new Staff \Music }"#,
        r#"Music = { \time 4/4 \afterGrace { \afterGrace c'4 { d'16 } e'4 } { f'16 } s1*1/2 | g'1 | } \score { \new Staff \Music }"#,
    ] {
        let index = build_index(source);
        assert_eq!(index.measure_count(), Ok(2), "{index:#?}");
    }
    let unsupported = r#"Music = { \time 4/4 \afterGrace \unknown { d'16 } s1*3/4 | f'1 | } \score { \new Staff \Music }"#;
    assert!(build_index(unsupported).measure_count().is_err());
}

#[test]
fn tuplet_and_scaled_multimeasure_skip_keep_following_measure_numbers() {
    let source = r#"Music = { \time 4/4 \times 2/3 { c'4 d'4 e'4 } s1*1/2 | s1*2 | f'1 | } \score { \new Staff \Music }"#;
    let index = build_index(source);
    assert_eq!(index.measure_count(), Ok(4), "{index:#?}");
    let spans = index
        .voice("Music")
        .unwrap()
        .indexed_measures()
        .map(|m| (m.measure_start, m.measure_end))
        .collect::<Vec<_>>();
    assert_eq!(spans, [(1, 1), (2, 3), (4, 4)]);
}

#[test]
fn incomplete_tuplet_scope_does_not_claim_measure_locations() {
    let source = r#"Music = { \time 4/4 \tuplet 3/2 { c'4 s1*1/2 | d'4 e'4 } | } \score { \new Staff \Music }"#;
    assert!(build_index(source).measure_count().is_err());
}

#[test]
fn common_engraving_commands_preserve_measure_index() {
    let source =
        r#"notes = { \tupletSpan 8 \stemUp c'4\trill d' e' f' | } \score { \new Staff \notes }"#;
    let index = build_index(source);
    assert_eq!(index.measure_count(), Ok(1));
}

#[test]
fn parallel_voices_are_not_concatenated_into_rendered_measures() {
    let source = r#"upper = { c'1 | d'1 | } lower = { e'1 | f'1 | } \score { \new Staff << \new Voice \upper \new Voice \lower >> }"#;
    let index = build_index(source);
    assert_eq!(index.measure_count(), Ok(2));
    assert!(index.rendered_measure_sequence().is_empty());
}

#[test]
fn repeated_references_cannot_silently_lose_measures() {
    let source = r#"notes = { c'1 | } \score { \new Staff { \notes \notes } }"#;
    let index = build_index(source);
    assert_eq!(index.measure_count(), Ok(2));
}

#[test]
fn repeated_references_in_parallel_music_do_not_claim_a_count() {
    let source = r#"a = { c'1 | } b = { e'1 | } \score { \new Staff << { \a \a } { \b \b } >> }"#;
    assert!(build_index(source).measure_count().is_err());
}

#[test]
fn repeats_and_multiple_scores_do_not_return_guessed_counts() {
    let unfolded =
        r#"music = { \partial 16 c'16 | \repeat unfold 2 { c'1 | } } \score { \new Staff \music }"#;
    let unmarked = r#"music = { \repeat volta 2 { c'1 d'1 } } \score { \new Staff \music }"#;
    let overfull = r#"music = { \repeat volta 2 { c'1 | d'1 e'1 } } \score { \new Staff \music }"#;
    let multiple =
        r#"music = { c'1 | } \score { \new Staff \music } \score { \new Staff \music \midi {} }"#;
    assert!(build_index(unfolded).measure_count().is_err());
    assert!(build_index(unmarked).measure_count().is_err());
    assert!(build_index(overfull).measure_count().is_err());
    assert!(build_index(multiple).measure_count().is_err());
}

#[test]
fn named_voice_assignment_keeps_the_staff_and_folded_music() {
    let source = r#"
theme = \new Voice = "theme" \relative c' {
  \repeat volta 2 { \partial 4 c4 | d1 | e2. }
  \repeat volta 2 { f4 | g1 | a2. }
}
\score { \new Staff { \theme } }
"#;
    let index = build_index(source);
    assert_eq!(index.staves[0].voices, ["theme"]);
    assert_eq!(index.measure_count(), Ok(6));
    let locator = ossia_types::Locator {
        staff_index: 0,
        measure_start: 3,
        measure_end: 4,
        voice: None,
    };
    let selection = crate::measure_selection(&index, &locator).unwrap();
    assert_eq!(
        selection
            .spans
            .iter()
            .map(|span| source[span.byte_start..span.byte_end].trim())
            .collect::<Vec<_>>(),
        ["e2.", "f4 |"]
    );
}

#[test]
fn a_midi_only_score_block_does_not_override_the_engraved_staff_map() {
    let source = r#"
notes = { c'1 | }
\score { \new Staff \notes \layout {} }
\score { \new Staff \notes \midi {} }
"#;
    let index = build_index(source);
    assert_eq!(index.staves.len(), 1);
    assert_eq!(index.reason, None);
    assert_eq!(index.measure_count(), Ok(1));
}

#[test]
fn staff_contexts_in_referenced_variables_are_discovered() {
    let source = r#"
upper = { c'1 | }
lower = { g1 | }
notes = \context Staff << \context Voice = "upper" \upper \context Voice = "lower" \lower >>
staff = \context Staff << \notes >>
\score { \staff }
"#;
    let index = build_index(source);
    assert_eq!(index.staves.len(), 1);
    assert_eq!(index.staves[0].voices, ["upper", "lower"]);
}

#[test]
fn cyclic_staff_references_are_reported() {
    let source = r#"one = { \two } two = { \one } \score { \one }"#;
    let index = build_index(source);
    assert!(index
        .reason
        .as_deref()
        .is_some_and(|reason| reason.contains("cyclic")));
}

#[test]
fn sequential_variables_get_engraved_measure_numbers() {
    let source = r#"
intro = { \time 4/4 c'1 | d'1 | }
main = { e'1 | f'1 | g'1 | }
one = { a'1 | b'1 | }
two = { c''1 | d''1 | }
\score {
  \new Staff {
    \intro
    \repeat volta 2 { \main }
    \alternative { \one \two }
  }
}
"#;
    let index = build_index(source);
    let sequence = index.rendered_measure_sequence();
    let labels = sequence
        .iter()
        .map(|measure| {
            let item = &measure.measures[0];
            (item.voice.as_str(), item.measure)
        })
        .collect::<Vec<_>>();
    assert_eq!(
        labels,
        vec![
            ("intro", 1),
            ("intro", 2),
            ("main", 1),
            ("main", 2),
            ("main", 3),
            ("one", 1),
            ("one", 2),
            ("two", 1),
            ("two", 2),
        ]
    );
    assert_eq!(index.rendered_measure("intro", 2, None), Some(2));
    assert_eq!(index.rendered_measure("main", 2, None), Some(4));
    assert_eq!(index.rendered_measure("two", 1, None), Some(8));
    let selection = crate::measure_selection(
        &index,
        &ossia_types::Locator {
            staff_index: 0,
            measure_start: 7,
            measure_end: 8,
            voice: None,
        },
    )
    .unwrap();
    assert_eq!(
        selection
            .spans
            .iter()
            .map(|span| source[span.byte_start..span.byte_end].trim())
            .collect::<Vec<_>>(),
        ["b'1 |", "c''1 |"]
    );
}

#[test]
fn drum_staff_resolves_inline_chords_and_parallel_variables() {
    for (source, voices, hits) in [
        (
            r"\drums << \new DrumVoice { hh4 hh hh hh | } \new DrumVoice { bd4 r bd r | } >>",
            2,
            6,
        ),
        (
            r"\new DrumStaff \drummode { <bd hh>8 hh <sn hh> hh <bd hh> hh <sn hh> hh | }",
            1,
            12,
        ),
        (r"\drums { bassdrum4 snare hihat openhihat | }", 1, 4),
        (
            r#"hands = \drummode { hh8 hh <hh sn> hh hh hh <hh sn> hh | }
feet = \drummode { bd4 r4 bd4 r4 | }
\score { \new DrumStaff = "kit" <<
\new DrumVoice = "hands" { \voiceOne \hands }
\new DrumVoice = "feet" { \voiceTwo \feet }
>> }"#,
            2,
            12,
        ),
        (
            r#"\new DrumStaff << \new DrumVoice = "hand" \drummode { hh4 hh hh hh | }
\new DrumVoice = "foot" \drummode { bd2 bd | } >>"#,
            2,
            6,
        ),
    ] {
        let index = build_index(source);
        assert_eq!(index.measure_count(), Ok(1), "{index:#?}");
        assert_eq!(index.staves.len(), 1);
        assert_eq!(index.staves[0].voices.len(), voices);
        let analysis = crate::analyze_source(source);
        assert_eq!(
            analysis
                .events
                .iter()
                .map(|ev| ev.pitch_tokens.len())
                .sum::<usize>(),
            hits,
            "{analysis:#?}"
        );
    }
}

#[test]
fn change_one_drum_voice_in_one_measure_of_an_ensemble() {
    let source = r#"\score { <<
      \new Staff = "piano" { c'1 | d'1 | }
      \new DrumStaff = "kit" <<
        \new DrumVoice = "hands" \drummode { hh4 hh <sn hh> hh | hh4 hh <sn hh> hho | }
        \new DrumVoice = "feet" \drummode { bd4 r bd r | bd4 r8 bd bd4 r | }
      >>
    >> }"#;
    let index = build_index(source);
    let locator = ossia_types::Locator {
        staff_index: 1,
        measure_start: 2,
        measure_end: 2,
        voice: Some("hands".into()),
    };
    let selection = crate::measure_selection(&index, &locator).unwrap();
    assert_eq!(selection.spans.len(), 1);
    let span = selection.spans[0];
    let range = span.byte_start..span.byte_end;
    let body = &source[range.clone()];
    assert_eq!(body.trim(), "hh4 hh <sn hh> hho |");
    let mut edited = source.to_owned();
    edited.replace_range(range, &body.replace("sn", "ss"));
    assert_eq!(edited, source.replace("<sn hh> hho", "<ss hh> hho"));
    let analysis = crate::analyze_source(&edited);
    assert_eq!(analysis.measures, Some(2));
    let hit = analysis
        .events
        .iter()
        .find(|event| {
            event.voice == "hands" && event.measure == Some(2) && event.pitches.len() == 2
        })
        .unwrap();
    assert_eq!(
        hit.unpitched,
        Some(vec![
            ossia_types::DrumSound::SideStick.into(),
            ossia_types::DrumSound::HiHat.into()
        ])
    );
    assert_eq!(hit.pitches, [37, 42]);
}

#[test]
fn inline_splits_preserve_outer_bars_and_standalone_branches_keep_their_own() {
    let score = |body: &str| {
        build_index(&format!(
            r#"music = {{ {body} }} \score {{ \new Staff \music }}"#
        ))
    };
    let inline = score(r"<< { c1 } \\ { e1 } >> | d1 | << { f1 } \\ { a1 } >> |");
    assert_eq!(inline.measure_count(), Ok(3));
    let standalone = score(r"\key c \major << { c1 | d1 | } \\ { e1 | f1 | } >> |");
    assert_eq!(standalone.measure_count(), Ok(2));
    assert_eq!(standalone.voice("music").unwrap().measure_groups.len(), 2);
    let mixed = score(r"c1 | << { d1 | e1 | } \\ { f1 | g1 | } >> | a1 |");
    assert!(mixed.measure_count().is_err());
}

#[test]
fn quoted_markup_styles_do_not_hide_unknown_music_commands() {
    for style in ["italic", "huge", "smaller"] {
        let source = format!(r#"\score {{ \new Staff {{ c1^\markup \{style} "text" | d1 | }} }}"#);
        assert_eq!(build_index(&source).measure_count(), Ok(2));
        assert!(build_index(&source.replace(r"\markup", ""))
            .measure_count()
            .is_err());
    }
}

#[test]
fn parallel_durations_keep_written_order_without_summing_overlapping_voices() {
    let tokens = crate::tokenize(r"{ c4 << { f'8 g } \\ { b' a16 } >> e }");
    let durations = super::rhythm::event_durations(&tokens).unwrap();
    assert_eq!(
        durations
            .into_iter()
            .map(|(_, _, n, d)| (n, d))
            .collect::<Vec<_>>(),
        [(1, 4), (1, 8), (1, 8), (1, 8), (1, 16), (1, 16)]
    );
    assert_eq!(super::rhythm::fits_in_one_measure(&tokens, 0), None);
}

#[test]
fn compress_and_expand_empty_measures_keep_reliable_measure_ranges() {
    let source = r#"\score { \new Staff { \time 4/4 \compressEmptyMeasures R1*4 | \expandEmptyMeasures R1*2 | c'1 | } }"#;
    let index = build_index(source);
    assert_eq!(index.measure_count(), Ok(7));
    let voice = &index.voices[0];
    assert_eq!(
        voice
            .measures
            .iter()
            .map(|m| (m.measure_start, m.measure_end))
            .collect::<Vec<_>>(),
        [(1, 4), (5, 6), (7, 7)]
    );
}

#[test]
fn note_events_count_hidden_playback_but_exclude_silent_spanner_anchors() {
    let source = r#"
        << \new Voice { \once \hideNotes c'4 d'4 }
           \new Voice \with { \remove "Note_performer" } {
               \hideNotes { c'4~ c'4 }
           }
           \new Voice \with { \remove "Note_performer" } { e'2 }
        >>"#;
    assert_eq!(build_index(source).note_events, 3);
}

#[test]
fn staff_names_are_local_to_their_enclosing_groups() {
    for kind in ["PianoStaff", "StaffGroup", "ChoirStaff", "GrandStaff"] {
        let source = r#"\score { <<
            \new GROUP <<
                \context Staff = "upper" { c'1 }
                \context Staff = "lower" { c1 }
                \context Staff = "upper" { d'1 }
            >>
            \new GROUP <<
                \context Staff = "upper" { e'1 }
                \context Staff = "lower" { e1 }
            >>
        >> }"#
            .replace("GROUP", kind);
        let index = build_index(&source);
        assert_eq!(index.staves.len(), 4, "{kind}");
        assert_eq!(index.staves[0].voices.len(), 2);
        assert_eq!(index.staves[2].voices.len(), 1);
    }
}

#[test]
fn reopening_a_named_group_finds_its_local_staff() {
    let index = build_index(
        r#"\score { <<
        \new PianoStaff = "a" << \context Staff = "top" { c'1 } >>
        \new PianoStaff = "b" << \context Staff = "top" { e'1 } >>
        \context PianoStaff = "a" << \context Staff = "top" { g'1 } >>
    >> }"#,
    );
    assert_eq!(index.staves.len(), 2);
    assert_eq!(index.staves[0].voices.len(), 2);
    assert_eq!(index.staves[1].voices.len(), 1);
}
