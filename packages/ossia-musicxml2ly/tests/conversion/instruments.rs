use super::*;

#[test]
fn instrument_change_resets_concert_pitch_without_rewriting_notes() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions>
        <transpose><diatonic>-1</diatonic><chromatic>-2</chromatic></transpose></attributes>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration></note></measure>
        <measure><attributes><transpose><chromatic>0</chromatic></transpose></attributes>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration></note></measure>"#,
    );
    let (before, after) = text.split_once("%{ end measure").unwrap();
    assert!(
        before.contains(r"\transposition bes") && before.contains("d' 4"),
        "{text}"
    );
    assert!(
        after.contains(r"\transposition c'") && after.contains("d' 4"),
        "{text}"
    );
}

#[test]
fn unpitched_strokes_and_mixed_chords_keep_their_positions_and_gaps() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><unpitched><display-step>F</display-step><display-octave>5</display-octave></unpitched><duration>1</duration></note>
        <note><unpitched><display-step>A</display-step><display-octave>4</display-octave></unpitched><duration>2</duration></note>
        <note><chord/><pitch><step>C</step><octave>5</octave></pitch><duration>2</duration></note>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration></note></measure>"#,
    );
    assert!(text.contains("f'' 4 < a' c'' > 2 d' 4"), "{text}");
}

#[test]
fn transposition_tracks_the_staff_and_the_exact_beat() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions><staves>2</staves>
      <transpose number="1"><chromatic>-2</chromatic></transpose>
      <transpose number="2"><chromatic>0</chromatic><octave-change>-1</octave-change></transpose></attributes>
      <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><staff>1</staff></note>
      <attributes><transpose number="1"><chromatic>0</chromatic></transpose></attributes>
      <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><staff>1</staff></note>
      <backup><duration>2</duration></backup>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><staff>2</staff></note></measure>"#,
    );
    let staves: Vec<_> = text.split(r"\new Staff ").skip(1).collect();
    assert_eq!(staves.len(), 2, "{text}");
    assert!(
        staves[0].contains(r"\transposition bes s1*65536/262144 \transposition c'"),
        "{text}"
    );
    assert!(
        staves[1].contains(r"\transposition c ")
            && staves[1].matches(r"\transposition").count() == 1,
        "{text}"
    );
}

#[test]
fn blank_instrument_names_do_not_create_empty_staff_identifiers() {
    let xml = r#"<score-partwise>
        <part-list><score-part id="P1"><part-name>
        </part-name><score-instrument id="I"><instrument-name>
        </instrument-name></score-instrument></score-part></part-list>
        <part id="P1"><measure><attributes><divisions>1</divisions></attributes>
        <note><rest/><duration>4</duration></note></measure></part></score-partwise>"#;
    let text = convert(xml, Options::default()).unwrap();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(!text.contains(r"\new Staff = {"), "{text}");
}

#[test]
fn mapped_kit_keeps_the_melody_and_resolves_each_chord_member_by_id() {
    let xml = include_str!("../fixtures/drum-kit.musicxml");
    let result = convert_with_diagnostics(xml, Options::default()).unwrap();
    let ly = result
        .source
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        ly.contains(r"\new DrumStaff") && ly.contains(r"\drummode"),
        "{ly}"
    );
    assert!(ly.contains(r"\new Staff") && ly.contains("d' 1"), "{ly}");
    assert!(
        ly.contains("< sn hhc >") && ly.matches("bd2").count() == 2,
        "{ly}"
    );
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
}

#[test]
fn drum_identity_uses_explicit_midi_then_name_and_never_display_position() {
    let xml = r#"<score-partwise><part-list><score-part id="D"><part-name>Kit</part-name>
        <score-instrument id="S"><instrument-name>Snare Drum</instrument-name></score-instrument>
        </score-part></part-list><part id="D"><measure number="1">
        <attributes><divisions>1</divisions></attributes>
        <note><unpitched/><duration>1</duration><notehead parentheses="yes">normal</notehead></note>
        </measure></part></score-partwise>"#;
    for (assignment, expected) in [("", "sn"), ("37", "bd"), ("0", ""), ("128", "")] {
        let midi = if assignment.is_empty() {
            String::new()
        } else {
            format!(
                r#"<midi-instrument id="S"><midi-unpitched>{assignment}</midi-unpitched></midi-instrument>"#
            )
        };
        let input = xml.replace("</score-part>", &format!("{midi}</score-part>"));
        let result = convert_with_diagnostics(&input, Options::default()).unwrap();
        if expected.is_empty() {
            assert!(!result.source.contains("DrumStaff"));
            assert!(result.diagnostics.iter().any(|d| d.feature == "unpitched"));
        } else {
            assert!(
                result
                    .source
                    .contains(&format!(r"\parenthesize {expected}4")),
                "{}",
                result.source
            );
        }
    }
}

#[test]
fn ambiguous_or_non_kit_instruments_keep_their_notation() {
    for definition in [
        r#"<score-instrument id="A"><instrument-name>Snare</instrument-name></score-instrument>
           <score-instrument id="A"><instrument-name>Kick</instrument-name></score-instrument>"#,
        r#"<score-instrument id="A"><instrument-name>Snare</instrument-name></score-instrument>
           <midi-instrument id="A"><midi-unpitched>39</midi-unpitched></midi-instrument>
           <midi-instrument id="A"><midi-unpitched>37</midi-unpitched></midi-instrument>"#,
        r#"<score-instrument id="A"><instrument-name>Triangle</instrument-name></score-instrument>
           <midi-instrument id="A"><midi-unpitched>82</midi-unpitched></midi-instrument>"#,
        r#"<score-instrument id="A"><instrument-name>Unknown</instrument-name>
           <instrument-sound>strings.snare</instrument-sound></score-instrument>"#,
    ] {
        let xml = format!(
            r#"<score-partwise><part-list><score-part id="P"><part-name>Percussion</part-name>
            {definition}</score-part></part-list><part id="P"><measure number="3">
            <attributes><divisions>1</divisions></attributes>
            <note><unpitched><display-step>F</display-step><display-octave>5</display-octave></unpitched>
            <duration>1</duration><instrument id="A"/><notehead parentheses="yes">diamond</notehead></note>
            </measure></part></score-partwise>"#
        );
        let result = convert_with_diagnostics(&xml, Options::default()).unwrap();
        assert!(!result.source.contains("DrumStaff"), "{}", result.source);
        assert!(result.source.contains("f'' 4"), "{}", result.source);
        assert!(
            result.source.contains("\\parenthesize") && result.source.contains("harmonic-mixed"),
            "{}",
            result.source
        );
        assert!(
            result
                .diagnostics
                .iter()
                .any(|d| d.feature == "unpitched" && d.measure.as_deref() == Some("3"))
        );
    }
}
