use super::*;

#[test]
fn invalid_xml_and_unsupported_roots_report_read_errors() {
    for xml in ["<score-partwise>", "<score-timewise/>"] {
        let error = convert(xml, Options::default()).unwrap_err();
        let Error::Read(message) = &error else {
            panic!("expected a read error for {xml}")
        };
        assert!(!message.is_empty());
        assert_eq!(error.to_string(), *message);
    }
}

#[test]
fn a_pitch_without_an_octave_reports_a_write_error() {
    let xml = r#"<score-partwise>
        <part-list><score-part id="P1"><part-name>Voice</part-name></score-part></part-list>
        <part id="P1"><measure number="1">
            <attributes><divisions>1</divisions></attributes>
            <note><pitch><step>C</step></pitch><duration>1</duration><type>quarter</type></note>
        </measure></part>
    </score-partwise>"#;
    let error = convert(xml, Options::default()).unwrap_err();
    let Error::Write(message) = &error else {
        panic!("expected a write error")
    };
    assert!(message.contains("octave"));
    assert_eq!(error.to_string(), *message);
}
