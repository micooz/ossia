use super::*;

#[test]
fn trill_extensions_share_one_symbol_and_end_on_the_written_grace() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration>
          <notations><ornaments><trill-mark placement="below"/><wavy-line type="start"/></ornaments></notations></note>
        <note><pitch><step>D</step><octave>5</octave></pitch><duration>1</duration>
          <notations><ornaments><wavy-line type="continue" number="1"/></ornaments></notations></note>
        <note><grace/><pitch><step>E</step><octave>5</octave></pitch><type>16th</type>
          <notations><ornaments><wavy-line type="stop"/></ornaments></notations></note>
        </measure>"#,
    );
    assert_eq!(text.matches(r"\startTrillSpan").count(), 1, "{text}");
    assert!(!text.contains(r"\trill"), "{text}");
    assert!(text.contains(r"c'' 4 _\startTrillSpan"), "{text}");
    assert!(
        text.contains(r"\afterGrace { d'' 4 } { e'' 16 \stopTrillSpan }"),
        "{text}"
    );
}

#[test]
fn wavy_lines_without_trill_symbols_restart_on_the_same_note() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration>
          <notations><ornaments><wavy-line type="start"/></ornaments></notations></note>
        <note><pitch><step>D</step><octave>5</octave></pitch><duration>1</duration>
          <notations><ornaments><wavy-line type="stop"/><wavy-line type="start" placement="below"/></ornaments></notations></note>
        <note><pitch><step>E</step><octave>5</octave></pitch><duration>1</duration>
          <notations><ornaments><wavy-line type="stop"/></ornaments></notations></note>
        </measure>"#,
    );
    assert_eq!(text.matches(r"\startTrillSpan").count(), 2, "{text}");
    assert_eq!(text.matches("bound-details.left.text ##f").count(), 2);
    assert!(text.contains(r"d'' 4 \stopTrillSpan -\tweak"), "{text}");
    assert!(
        text.contains(r"_\startTrillSpan e'' 4 \stopTrillSpan"),
        "{text}"
    );
}

#[test]
fn slide_and_glissando_use_the_starting_style_and_escape_the_label() {
    let text = convert_part(
        r##"<measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration>
          <notations><slide type="start" color="#ff0000" line-type="dashed">"a" \b</slide></notations></note>
        <note><pitch><step>D</step><octave>5</octave></pitch><duration>1</duration>
          <notations><slide type="stop" line-type="solid"/><glissando type="start"/></notations></note>
        <note><pitch><step>E</step><octave>5</octave></pitch><duration>1</duration>
          <notations><glissando type="stop"/></notations></note>
        </measure>"##,
    );
    assert_eq!(text.matches(r"\glissando").count(), 2, "{text}");
    assert!(text.contains(r##"color "#FF0000""##), "{text}");
    assert!(text.contains(r#""\"a\" \\b""#), "{text}");
    assert!(
        text.contains("style #'dashed-line") && text.contains("style #'zigzag"),
        "{text}"
    );
}

#[test]
fn missing_note_line_endpoints_leave_standalone_ornaments_intact() {
    let xml = r#"<score-partwise><part-list><score-part id="P1"><part-name>Music</part-name></score-part></part-list>
        <part id="P1"><measure number="1"><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration>
        <notations><slide type="stop"/><ornaments><trill-mark/><wavy-line type="start"/></ornaments></notations></note>
        </measure></part></score-partwise>"#;
    let report = convert_with_diagnostics(xml, Options::default()).unwrap();
    assert_eq!(report.diagnostics.len(), 2);
    assert!(report.source.contains(r"\trill"));
    assert!(!report.source.contains(r"\startTrillSpan") && !report.source.contains(r"\glissando"));
}

#[test]
fn trill_ends_inside_the_tuplet_on_its_last_note() {
    let xml = include_str!("../fixtures/cross-staff-tuplet.musicxml")
        .replace(
            r#"<tuplet type="start"/>"#,
            r#"<tuplet type="start"/><ornaments><wavy-line type="start"/></ornaments>"#,
        )
        .replace(
            r#"<tuplet type="stop"/>"#,
            r#"<tuplet type="stop"/><ornaments><wavy-line type="stop"/></ornaments>"#,
        )
        .replace("<staff>1</staff>", "<staff>2</staff>");
    let text = convert(&xml, Options::default()).unwrap();
    let (_, triplet) = text.split_once(r"\tuplet 3/2").unwrap();
    assert!(
        triplet
            .split('}')
            .next()
            .unwrap()
            .contains(r"\stopTrillSpan"),
        "{text}"
    );
}

#[test]
fn slides_follow_adjacent_attacks_in_their_own_voice_after_backup() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice>
          <notations><slide type="start"/></notations></note>
        <backup><duration>1</duration></backup>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><voice>2</voice></note>
        <note><pitch><step>G</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice>
          <notations><slide type="stop"/></notations></note>
        </measure>"#,
    );
    assert_eq!(text.matches(r"\glissando").count(), 1, "{text}");
}

#[test]
fn single_trill_has_separate_symbol_and_line_colors_and_ignores_hidden_endpoints() {
    let text = convert_part(
        r##"<measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration>
          <notations><ornaments><trill-mark color="#FF0000"/><wavy-line type="start" color="#008800"/>
          <wavy-line type="stop"/></ornaments></notations></note>
        <note><pitch><step>B</step><octave>4</octave></pitch><duration>1</duration>
          <notations><slide type="start"/></notations></note>
        <note print-object="no"><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration>
          <notations><slide type="stop"/></notations></note>
        </measure>"##,
    );
    assert!(
        text.contains(r##"\with-color "#FF0000""##) && text.contains(r##"\tweak color "#008800""##),
        "{text}"
    );
    assert!(text.contains(r"\startTrillSpan <>\stopTrillSpan"), "{text}");
    assert!(!text.contains(r"\glissando"), "{text}");
}
