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
