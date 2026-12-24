use super::*;

#[test]
fn octave_lines_wrap_only_the_marked_notes_and_leave_pitches_intact() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note>
        <direction><direction-type><octave-shift type="down"/></direction-type></direction>
        <note><pitch><step>D</step><octave>6</octave></pitch><duration>1</duration></note>
        <note><pitch><step>E</step><octave>6</octave></pitch><duration>1</duration></note>
        <direction><direction-type><octave-shift type="stop"/></direction-type></direction>
        <note><pitch><step>F</step><octave>4</octave></pitch><duration>1</duration></note></measure>"#,
    );
    assert!(
        text.contains(r"c' 4 \ottava #1 d''' 4 e''' 4 \ottava #0 f' 4"),
        "{text}"
    );
}

#[test]
fn invalid_or_unpaired_octave_lines_report_the_written_measure() {
    for (start, stop) in [
        (
            r#"<octave-shift type="up" size="11"/>"#,
            r#"<octave-shift type="stop"/>"#,
        ),
        (
            r#"<octave-shift type="down"/>"#,
            r#"<octave-shift type="stop" size="27"/>"#,
        ),
        (
            r#"<octave-shift type="down" number="2"/>"#,
            r#"<octave-shift type="stop" number="1"/>"#,
        ),
        (r#"<octave-shift type="down"/>"#, ""),
        ("", r#"<octave-shift type="stop"/>"#),
        (r#"<octave-shift type="continue"/>"#, ""),
    ] {
        let xml = format!(
            r#"<score-partwise>
            <part-list><score-part id="P1"><part-name>Voice</part-name></score-part></part-list>
            <part id="P1"><measure number="7a"><attributes><divisions>1</divisions></attributes>
            <direction><direction-type>{start}</direction-type></direction>
            <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note>
            <direction><direction-type>{stop}</direction-type></direction>
            </measure></part></score-partwise>"#
        );
        let result = convert_with_diagnostics(&xml, Options::default()).unwrap();
        assert!(!result.source.contains(r"\ottava"));
        assert_eq!(result.diagnostics.len(), 1);
        let diagnostic = &result.diagnostics[0];
        assert_eq!(diagnostic.feature, "octave-shift");
        assert_eq!(diagnostic.measure.as_deref(), Some("7a"));
    }
}

#[test]
fn octave_lines_follow_the_named_voice_after_a_backup_and_stop_at_the_barline() {
    let text = convert_part(
        r#"<measure number="1"><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration><voice>1</voice></note>
        <backup><duration>4</duration></backup>
        <note><pitch><step>D</step><octave>6</octave></pitch><duration>4</duration><voice>2</voice></note>
        <backup><duration>4</duration></backup>
        <direction><direction-type><octave-shift type="down" size="22"/></direction-type><voice>2</voice></direction>
        </measure><measure number="2">
        <direction><direction-type><octave-shift type="stop"/></direction-type><voice>2</voice></direction>
        <note><pitch><step>E</step><octave>4</octave></pitch><duration>4</duration><voice>1</voice></note></measure>"#,
    );
    assert!(text.contains(r"\ottava #3 d''' 1 \ottava #0"), "{text}");
    assert_eq!(text.matches(r"\ottava").count(), 2);
}

#[test]
fn concurrent_octave_lines_with_the_same_number_stay_on_their_own_staff() {
    let text = convert_part(
        r#"<measure number="1"><attributes><divisions>1</divisions><staves>2</staves></attributes>
        <direction><direction-type><octave-shift type="up" number="2"/></direction-type><staff>2</staff></direction>
        <direction><direction-type><octave-shift type="down" number="2"/></direction-type><staff>1</staff></direction>
        <note><pitch><step>A</step><octave>5</octave></pitch><duration>4</duration><voice>1</voice><staff>1</staff></note>
        <direction><direction-type><octave-shift type="stop" number="2"/></direction-type><staff>1</staff></direction>
        <backup><duration>4</duration></backup>
        <note><pitch><step>C</step><octave>2</octave></pitch><duration>4</duration><voice>2</voice><staff>2</staff></note>
        <direction><direction-type><octave-shift type="stop" number="2"/></direction-type><staff>2</staff></direction>
        </measure>"#,
    );
    assert!(text.contains(r"\ottava #1 a'' 1 \ottava #0"), "{text}");
    assert!(text.contains(r"\ottava #-1 c, 1 \ottava #0"), "{text}");
}

#[test]
fn finale_includes_the_note_after_an_early_octave_stop() {
    let xml = r#"<score-partwise>
        <identification><encoding><software>Finale</software></encoding></identification>
        <part-list><score-part id="P1"><part-name>Music</part-name></score-part></part-list>
        <part id="P1"><measure number="1"><attributes><divisions>1</divisions></attributes>
        <direction><direction-type><octave-shift type="up" size="15"/></direction-type></direction>
        <note><pitch><step>C</step><octave>2</octave></pitch><duration>1</duration></note>
        <direction><direction-type><octave-shift type="continue"/></direction-type></direction>
        <direction><direction-type><octave-shift type="stop"/></direction-type></direction>
        <note><pitch><step>D</step><octave>2</octave></pitch><duration>1</duration></note>
        <note><pitch><step>E</step><octave>4</octave></pitch><duration>2</duration></note>
        </measure></part></score-partwise>"#;
    let result = convert_with_diagnostics(xml, Options::default()).unwrap();
    assert!(result.diagnostics.is_empty());
    let text = result
        .source
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        text.contains(r"\ottava #-2 c, 4 d, 4 \ottava #0 e' 2"),
        "{text}"
    );
}

#[test]
fn overlapping_and_empty_octave_lines_do_not_replace_or_extend_a_valid_line() {
    let xml = r#"<score-partwise>
        <part-list><score-part id="P1"><part-name>Music</part-name></score-part></part-list>
        <part id="P1"><measure number="1"><attributes><divisions>1</divisions></attributes>
        <direction><direction-type><octave-shift type="down"/></direction-type></direction>
        <direction><direction-type><octave-shift type="up" number="2"/></direction-type></direction>
        <note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration></note>
        <direction><direction-type><octave-shift type="stop"/></direction-type></direction>
        <direction><direction-type><octave-shift type="up"/></direction-type></direction>
        <direction><direction-type><octave-shift type="stop"/></direction-type></direction>
        <note><pitch><step>F</step><octave>4</octave></pitch><duration>1</duration></note>
        </measure></part></score-partwise>"#;
    let result = convert_with_diagnostics(xml, Options::default()).unwrap();
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].feature, "octave-shift");
    let text = result
        .source
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(text.contains(r"\ottava #1 c'' 4 \ottava #0 f' 4"), "{text}");
}
