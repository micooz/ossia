use super::resolve_pitches;
use crate::SourceMap;

#[test]
fn pedal_anchors_do_not_break_pitch_evidence() {
    let source = r"{ c'4 <>\sustainOn d'4 <>\sustainOff }";
    let span = SourceMap::new(source).span(0, source.len()).unwrap();
    let result = resolve_pitches(source, span).unwrap();
    assert_eq!(result.unsupported, None);
    assert_eq!(
        result
            .events
            .iter()
            .map(|event| event.pitches[0])
            .collect::<Vec<_>>(),
        [60, 62]
    );
}

#[test]
fn german_include_distinguishes_b_flat_and_h_natural() {
    let source = "\\include \"deutsch.ly\"\n{ b'4 h'4 }";
    let start = source.find('{').unwrap();
    let span = SourceMap::new(source).span(start, source.len()).unwrap();
    let result = resolve_pitches(source, span).unwrap();
    assert_eq!(result.unsupported, None);
    assert_eq!(
        result
            .events
            .iter()
            .map(|event| event.pitches[0])
            .collect::<Vec<_>>(),
        [70, 71]
    );
}

#[test]
fn transposed_relative_double_stops_keep_both_pitches() {
    let source = r#"\transpose g f \relative c'' { a4 b8 a g fis | <g b>2. | b'4 }"#;
    let span = SourceMap::new(source).span(0, source.len()).unwrap();
    let result = resolve_pitches(source, span).unwrap();
    assert_eq!(result.unsupported, None);
    let chord = result
        .events
        .iter()
        .find(|event| event.members.len() == 2)
        .unwrap();
    assert_eq!(chord.pitches, [65, 69]);
    assert_eq!(
        chord
            .members
            .iter()
            .map(|member| member.midi)
            .collect::<Vec<_>>(),
        [65, 69]
    );
}

#[test]
fn relative_pitch_continues_after_nested_sequential_music() {
    let source = r#"\relative c'' { c4 a8 g \tuplet 3/2 { c4 c8 } e4 }"#;
    let span = SourceMap::new(source).span(0, source.len()).unwrap();
    let result = resolve_pitches(source, span).unwrap();
    assert_eq!(result.unsupported, None);
    assert_eq!(
        result
            .events
            .iter()
            .map(|event| event.pitches[0])
            .collect::<Vec<_>>(),
        [72, 69, 67, 72, 72, 76]
    );
}

#[test]
fn grace_notes_update_relative_pitch_for_the_following_music() {
    let source = r"\relative c'' { c4 \slashedGrace { g,16 } c4 \grace { g,16 } c4 \acciaccatura { g,16 } c4 | \appoggiatura { g,16 } c4 \afterGrace c4 { g,16 } c4 c4 | }";
    let span = SourceMap::new(source).span(0, source.len()).unwrap();
    let result = resolve_pitches(source, span).unwrap();
    assert_eq!(result.unsupported, None);
    assert_eq!(
        result
            .events
            .iter()
            .map(|event| event.pitches[0])
            .collect::<Vec<_>>(),
        [72, 55, 60, 43, 48, 31, 36, 19, 24, 24, 7, 12, 12]
    );
}

#[test]
fn unknown_grace_music_is_not_reported_as_complete() {
    let source = r"\relative c' { c4 \grace \unknownGrace d4 }";
    let span = SourceMap::new(source).span(0, source.len()).unwrap();
    assert!(resolve_pitches(source, span).unwrap().unsupported.is_some());
}

#[test]
fn inline_relative_voices_follow_input_order_and_keep_branch_labels() {
    let source = r"\relative c' { c4 << { f'8 g } \\ { b' a16 } >> e }";
    let span = SourceMap::new(source).span(0, source.len()).unwrap();
    let result = resolve_pitches(source, span).unwrap();
    assert_eq!(result.unsupported, None);
    assert_eq!(
        result
            .events
            .iter()
            .map(|e| (e.pitches[0], e.voice))
            .collect::<Vec<_>>(),
        [
            (60, None),
            (77, Some(1)),
            (79, Some(1)),
            (95, Some(2)),
            (93, Some(2)),
            (88, None)
        ]
    );
}

#[test]
fn temporary_voice_numbers_restart_and_scoped_pitches_stay_local() {
    let source = r"{ c'4 << { <d' f'>4 } \\ { s4 } \\ { r4 } >> e'4 << { \transpose c d { c'4 } } \\ { g4 } >> f'4 }";
    let span = SourceMap::new(source).span(0, source.len()).unwrap();
    let result = resolve_pitches(source, span).unwrap();
    assert_eq!(result.unsupported, None);
    let events = result
        .events
        .iter()
        .map(|event| (event.voice, event.pitches.as_slice()))
        .collect::<Vec<_>>();
    assert_eq!(
        events,
        [
            (None, &[60][..]),
            (Some(1), &[62, 65][..]),
            (Some(2), &[][..]),
            (Some(3), &[][..]),
            (None, &[64][..]),
            (Some(1), &[62][..]),
            (Some(2), &[55][..]),
            (None, &[65][..])
        ]
    );
}

#[test]
fn adjacent_parallel_expressions_have_distinct_voices() {
    let source = r"{ c1 << { <c e>2 { d2 } } { r2 e2 } { s1 } >> g1 }";
    let result = resolve_pitches(
        source,
        SourceMap::new(source).span(0, source.len()).unwrap(),
    )
    .unwrap();
    assert_eq!(result.unsupported, None);
    assert_eq!(
        result
            .events
            .iter()
            .map(|event| event.voice)
            .collect::<Vec<_>>(),
        [None, Some(1), Some(1), Some(2), Some(2), Some(3), None]
    );
}
