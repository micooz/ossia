use super::*;

#[test]
fn hairpins_switch_at_the_same_beat_and_stop_before_the_next_note() {
    let text = convert_part(
        r#"<measure number="1"><attributes><divisions>1</divisions></attributes>
        <direction placement="above"><direction-type><wedge type="crescendo"/></direction-type></direction>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration></note>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration></note>
        <direction><direction-type><wedge type="stop"/></direction-type></direction>
        <direction placement="below"><direction-type><wedge type="diminuendo"/></direction-type></direction>
        <note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration></note>
        <direction><direction-type><wedge type="stop"/></direction-type></direction>
        <note><pitch><step>F</step><octave>4</octave></pitch><duration>1</duration></note>
        </measure>"#,
    );
    assert!(
        text.contains(r"<>^\< c' 4 d' 4 <>\! <>_\> e' 4 <>\! f' 4"),
        "{text}"
    );
}

#[test]
fn hairpins_cross_bars_and_continue_without_restarting() {
    let text = convert_part(
        r#"<measure number="1"><attributes><divisions>1</divisions></attributes>
        <direction><direction-type><wedge type="diminuendo" number="3"/></direction-type></direction>
        <note><pitch><step>E</step><octave>4</octave></pitch><duration>4</duration><voice>1</voice></note>
        </measure><measure number="2">
        <direction><direction-type><wedge type="continue" number="3"/></direction-type></direction>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>2</duration></note>
        <direction><direction-type><wedge type="stop" number="3"/></direction-type></direction>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration></note></measure>"#,
    );
    let (first, second) = text.split_once("%{ end measure").unwrap();
    assert!(
        first.contains(r"<>_\> e' 1") && second.contains(r"d' 2 <>\! c' 2"),
        "{text}"
    );
    assert_eq!(text.matches(r"\>").count(), 1);
    assert_eq!(
        text.matches(r#"\context Voice = "ossia-voice-1""#).count(),
        2
    );
}

#[test]
fn hairpins_select_the_named_voice_after_backup_without_consuming_other_spanners() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>5</octave></pitch><duration>4</duration><voice>1</voice></note>
        <backup><duration>4</duration></backup>
        <direction><direction-type><pedal type="start"/></direction-type></direction>
        <direction><direction-type><wedge type="crescendo"/></direction-type><voice>2</voice></direction>
        <note><pitch><step>A</step><octave>3</octave></pitch><duration>2</duration><voice>2</voice></note>
        <direction><direction-type><wedge type="stop"/></direction-type></direction>
        <direction><direction-type><pedal type="stop"/></direction-type></direction>
        <note><pitch><step>B</step><octave>3</octave></pitch><duration>2</duration><voice>2</voice></note>
        </measure>"#,
    );
    assert!(text.contains(r"<>_\< a 2 <>\! b 2"), "{text}");
    assert!(
        text.contains(r"\sustainOn") && text.contains(r"\sustainOff"),
        "{text}"
    );
}

#[test]
fn missing_hairpin_endpoints_report_the_written_measure_without_changing_the_music() {
    let xml = |marks: &str| {
        format!(
            r#"<score-partwise>
        <part-list><score-part id="P1"><part-name>Music</part-name></score-part></part-list>
        <part id="P1"><measure number="7a"><attributes><divisions>1</divisions></attributes>
        <direction><direction-type>{marks}</direction-type></direction>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration></note>
        </measure></part></score-partwise>"#
        )
    };
    let plain = convert(&xml(""), Options::default()).unwrap();
    for marks in [
        r#"<wedge type="crescendo"/>"#,
        r#"<wedge type="stop"/>"#,
        r#"<wedge type="continue"/>"#,
        r#"<wedge type="diminuendo"/><wedge type="stop" number="2"/>"#,
        r#"<wedge type="crescendo"/><wedge type="stop"/>"#,
    ] {
        let report = convert_with_diagnostics(&xml(marks), Options::default()).unwrap();
        assert_eq!(report.diagnostics.len(), 1, "{marks}");
        let warning = &report.diagnostics[0];
        assert_eq!(warning.feature, "wedge");
        assert_eq!(warning.measure.as_deref(), Some("7a"));
        assert_eq!(report.source, plain, "{marks}");
    }
}

#[test]
fn hairpin_offsets_order_both_ends_inside_a_held_note() {
    let text = convert_part(
        r##"<measure number="1"><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration></note>
        <direction><direction-type><wedge type="stop" spread="20"/></direction-type><offset>-1</offset></direction>
        <direction><direction-type><wedge type="crescendo" color="#123456" niente="yes"/></direction-type><offset>-3</offset></direction>
        </measure>"##,
    );
    assert_eq!(text.matches(r"\after ").count(), 2);
    assert!(
        text.contains(
            r##"-\tweak color "#123456" -\tweak circled-tip ##t -\tweak height #1 _\< \after"##
        ),
        "{text}"
    );
    assert!(text.contains(r"\! { c' 1 }"), "{text}");
}

#[test]
fn hairpins_on_two_staves_with_the_same_number_close_independently() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions><staves>2</staves></attributes>
        <direction placement="above"><direction-type><wedge type="crescendo"/></direction-type><staff>1</staff></direction>
        <direction><direction-type><wedge type="diminuendo"/></direction-type><staff>2</staff></direction>
        <note><pitch><step>C</step><octave>5</octave></pitch><duration>4</duration><voice>1</voice><staff>1</staff></note>
        <direction><direction-type><wedge type="stop"/></direction-type><staff>1</staff></direction>
        <backup><duration>4</duration></backup>
        <note><pitch><step>D</step><octave>3</octave></pitch><duration>2</duration><voice>2</voice><staff>2</staff></note>
        <direction><direction-type><wedge type="stop"/></direction-type><staff>2</staff></direction>
        <note><rest/><duration>2</duration><voice>2</voice><staff>2</staff></note></measure>"#,
    );
    assert!(text.contains(r"<>^\< c'' 1 <>\!"), "{text}");
    assert!(text.contains(r"<>_\> d 2 <>\! r 2"), "{text}");
}

#[test]
fn hairpins_without_a_voice_prefer_the_next_attack_after_backup() {
    for duration in [3, 4] {
        let text = convert_part(&format!(
            r#"<measure><attributes><divisions>1</divisions></attributes>
            <note><pitch><step>C</step><octave>5</octave></pitch><duration>4</duration><voice>1</voice></note>
            <backup><duration>{duration}</duration></backup>
            <direction><direction-type><wedge type="crescendo"/></direction-type></direction>
            <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><voice>2</voice></note>
            <direction><direction-type><wedge type="stop"/></direction-type></direction>
            </measure>"#,
        ));
        assert!(text.contains(r"<>_\< d' 4 <>\!"), "{text}");
    }
}

#[test]
fn hairpin_stopping_at_the_next_barline_closes_after_the_previous_note() {
    let text = convert_part(
        r#"<measure number="1"><attributes><divisions>1</divisions></attributes>
        <direction><direction-type><wedge type="crescendo"/></direction-type></direction>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration></note>
        </measure><measure number="2">
        <direction><direction-type><wedge type="stop"/></direction-type></direction>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>4</duration></note>
        </measure>"#,
    );
    assert!(text.contains(r"<>_\< c' 1 <>\!"), "{text}");
    assert_eq!(text.matches(r"\!").count(), 1);
}

#[test]
fn hairpin_spans_only_the_graces_between_its_marks_at_the_same_offset() {
    let text = convert_part(
        r#"<measure><attributes><divisions>1</divisions></attributes>
        <note><grace slash="no"/><pitch><step>G</step><octave>4</octave></pitch><type>16th</type></note>
        <direction><direction-type><wedge type="diminuendo"/></direction-type></direction>
        <note><grace slash="no"/><pitch><step>F</step><octave>4</octave></pitch><type>16th</type></note>
        <note><grace slash="no"/><pitch><step>E</step><octave>4</octave></pitch><type>16th</type></note>
        <direction><direction-type><wedge type="stop" niente="yes"/></direction-type></direction>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration></note>
        </measure>"#,
    );
    assert!(
        text.contains(
            r"g' 16 } \grace { <>-\tweak circled-tip ##t _\> f' 16 } \grace { e' 16 <>\! } d' 4"
        ),
        "{text}"
    );
}

#[test]
fn hairpin_decimal_offset_is_relative_to_divisions() {
    let text = convert_part(
        r#"<measure><attributes><divisions>8</divisions></attributes>
        <direction><direction-type><wedge type="diminuendo"/></direction-type><offset>8.1</offset></direction>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>32</duration></note>
        <direction><direction-type><wedge type="stop"/></direction-type></direction>
        </measure>"#,
    );
    assert!(
        text.contains(r"\after 1*81/320 _\> { c' 1 } <>\!"),
        "{text}"
    );
}

#[test]
fn overlapping_or_styled_hairpins_report_loss_without_dropping_the_valid_span() {
    for (start, loss) in [
        (
            r#"<wedge type="crescendo"/><wedge type="diminuendo" number="2"/>"#,
            "overlapping",
        ),
        (
            r#"<wedge type="crescendo" line-type="dashed"/>"#,
            "line style",
        ),
    ] {
        let xml = format!(
            r#"<score-partwise>
            <part-list><score-part id="P1"><part-name>Music</part-name></score-part></part-list>
            <part id="P1"><measure number="5"><attributes><divisions>1</divisions></attributes>
            <direction><direction-type>{start}</direction-type></direction>
            <note><pitch><step>D</step><octave>4</octave></pitch><duration>2</duration></note>
            <direction><direction-type><wedge type="stop"/></direction-type></direction>
            </measure></part></score-partwise>"#
        );
        let report = convert_with_diagnostics(&xml, Options::default()).unwrap();
        assert_eq!(report.diagnostics.len(), 1);
        assert_eq!(report.diagnostics[0].feature, "wedge");
        assert!(report.diagnostics[0].message.contains(loss));
        assert_eq!(report.source.matches(r"\<").count(), 1);
        assert_eq!(report.source.matches(r"\!").count(), 1);
        assert!(!report.source.contains(r"\>"));
    }
}

#[test]
fn ambiguous_hairpin_stop_does_not_close_either_voice() {
    let xml = r#"<score-partwise>
        <part-list><score-part id="P1"><part-name>Music</part-name></score-part></part-list>
        <part id="P1"><measure number="1"><attributes><divisions>1</divisions></attributes>
        <direction><direction-type><wedge type="crescendo"/></direction-type><voice>1</voice></direction>
        <note><pitch><step>C</step><octave>5</octave></pitch><duration>4</duration><voice>1</voice></note>
        <backup><duration>4</duration></backup>
        <direction><direction-type><wedge type="diminuendo"/></direction-type><voice>2</voice></direction>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>4</duration><voice>2</voice></note>
        <direction><direction-type><wedge type="stop"/></direction-type><offset>-1</offset></direction>
        <direction><direction-type><wedge type="stop"/></direction-type><voice>2</voice></direction>
        <direction><direction-type><wedge type="stop"/></direction-type><voice>1</voice></direction>
        </measure></part></score-partwise>"#;
    let report = convert_with_diagnostics(xml, Options::default()).unwrap();
    assert_eq!(report.diagnostics.len(), 1);
    assert!(report.diagnostics[0].message.contains("ambiguous"));
    assert_eq!(report.source.matches(r"\!").count(), 2);
    assert!(!report.source.contains(r"\after "));
}

#[test]
fn empty_hairpin_between_attacks_does_not_span_the_notes_in_reverse() {
    let xml = r#"<score-partwise>
        <part-list><score-part id="P1"><part-name>Music</part-name></score-part></part-list>
        <part id="P1"><measure number="3"><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration></note>
        <direction><direction-type><wedge type="crescendo"/><wedge type="stop"/></direction-type></direction>
        <note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration></note>
        </measure></part></score-partwise>"#;
    let report = convert_with_diagnostics(xml, Options::default()).unwrap();
    assert_eq!(report.diagnostics.len(), 1);
    assert_eq!(report.diagnostics[0].message, "empty hairpin omitted");
    assert!(!report.source.contains(r"\<"));
    assert!(!report.source.contains(r"\!"));
}

#[test]
fn delayed_hairpins_use_written_time_inside_the_tuplet_and_real_time_outside() {
    let xml = include_str!("../fixtures/tuplet-hairpin.musicxml");
    let report = convert_with_diagnostics(xml, Options::default()).unwrap();
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    let text = report
        .source
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        text.contains(r"\tuplet 3/2 { \after 1*16384/262144 _\<"),
        "{text}"
    );
    assert!(
        text.contains(r"\after 1*16384/262144 \! { e'' 8 } }"),
        "{text}"
    );
    assert!(
        text.contains(r"\after 1*65536/262144 _\> { f'' 4 }"),
        "{text}"
    );

    // Without a displayed tuplet, the writer puts the ratio on the note only.
    let implicit = xml
        .replace(r#"<tuplet type="start"/>"#, "")
        .replace(r#"<tuplet type="stop"/>"#, "");
    let plain = convert(&implicit, Options::default()).unwrap();
    assert_eq!(plain.matches(r"\after 1*1/24").count(), 2, "{plain}");
}
