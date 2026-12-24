use super::*;

#[test]
fn recording_delay_requires_one_numeric_field() {
    let convert_delay = |values: &[&str]| {
        let fields = values.iter().map(|value| format!(
            r#"<miscellaneous-field name="ossia:playback-lead-in-ms">{value}</miscellaneous-field>"#
        )).collect::<String>();
        let xml = format!(
            r#"<score-partwise>
            <identification><miscellaneous>{fields}</miscellaneous></identification>
            <part-list><score-part id="P1"><part-name>Voice</part-name></score-part></part-list>
            <part id="P1"><measure number="1"><attributes><divisions>1</divisions></attributes>
            <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration>
            <type>quarter</type></note></measure></part></score-partwise>"#
        );
        convert(&xml, Options::default())
    };
    assert!(!convert_delay(&["0"]).unwrap().contains("Devnull"));
    assert!(
        convert_delay(&["328"])
            .unwrap()
            .contains(r"\grace { s4*328/225 }")
    );
    for value in ["-1", "4294967296", "2/3", r"1 \break"] {
        assert!(matches!(convert_delay(&[value]), Err(Error::Write(_))));
    }
    assert!(matches!(convert_delay(&["42", "42"]), Err(Error::Write(_))));
}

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

#[test]
fn reports_specific_losses_once_per_measure_without_changing_the_source() {
    let xml = r#"<score-partwise>
        <part-list><score-part id="P1"><part-name>Drums</part-name>
          <midi-instrument id="I1"><midi-unpitched>23</midi-unpitched></midi-instrument>
        </score-part></part-list><part id="P1"><measure number="7a">
          <attributes><divisions>1</divisions></attributes>
          <note><unpitched/><duration>1</duration><notations><ornaments><turn/></ornaments></notations></note>
          <note><unpitched/><duration>1</duration></note>
        </measure><measure number="8"><note><unpitched/><duration>1</duration></note></measure></part>
        </score-partwise>"#;
    let report = convert_with_diagnostics(xml, Options::default()).unwrap();
    assert_eq!(report.source, convert(xml, Options::default()).unwrap());
    let positions: Vec<_> = report
        .diagnostics
        .iter()
        .map(|item| (item.part.as_str(), item.measure.as_deref(), item.feature))
        .collect();
    assert_eq!(
        positions,
        [
            ("P1", None, "midi-unpitched"),
            ("P1", Some("7a"), "unpitched"),
            ("P1", Some("8"), "unpitched")
        ]
    );
    assert!(report.diagnostics[1].to_string().contains("7a"));
}

#[test]
fn a_simple_part_has_no_loss_diagnostics() {
    let xml = r#"<score-partwise><part-list><score-part id="P1"><part-name>Voice</part-name></score-part></part-list>
        <part id="P1"><measure number="1"><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration>
        <notations><articulations><tenuto/></articulations><ornaments><trill-mark/></ornaments></notations>
        </note></measure></part></score-partwise>"#;
    assert!(
        convert_with_diagnostics(xml, Options::default())
            .unwrap()
            .diagnostics
            .is_empty()
    );
}

#[test]
fn musicxml_byte_order_marks_are_decoded_strictly_before_parsing() {
    let score = r#"<score-partwise><work><work-title>练习 𝄞</work-title></work>
        <part-list><score-part id="P1"><part-name>Music</part-name></score-part></part-list>
        <part id="P1"><measure><attributes><divisions>1</divisions></attributes>
        <note><rest/><duration>4</duration></note></measure></part></score-partwise>"#;
    let xml = format!(r#"<?xml version="1.0" encoding="UTF-16"?>{score}"#);
    let expected = convert(score, Options::default()).unwrap();
    for encode in [u16::to_le_bytes, u16::to_be_bytes] {
        let bytes: Vec<_> = std::iter::once(0xfeff)
            .chain(xml.encode_utf16())
            .flat_map(encode)
            .collect();
        let decoded = decode_musicxml(&bytes).unwrap();
        assert!(!decoded.contains("UTF-16"));
        assert_eq!(convert(&decoded, Options::default()).unwrap(), expected);
    }
    assert_eq!(decode_musicxml(score.as_bytes()).unwrap(), score);
    assert_eq!(
        decode_musicxml(b"\xef\xbb\xbf<score/>").unwrap(),
        "<score/>"
    );
    for bytes in [&b"\xff\xfe\x00"[..], b"\xfe\xff\xd8\x00", b"\xff\x80"] {
        assert!(decode_musicxml(bytes).is_err());
    }
}

#[test]
fn reports_omitted_tempo_and_conflicting_note_lengths_at_the_written_measure() {
    let score = r#"<score-partwise>
      <part-list><score-part id="V"><part-name>Voice</part-name></score-part></part-list>
      <part id="V"><measure number="7b"><attributes><divisions>8</divisions></attributes>
        <direction><direction-type><metronome><beat-unit>quarter</beat-unit>
          <per-minute>ca. 100</per-minute></metronome></direction-type></direction>
        <note><grace/><pitch><step>B</step><octave>3</octave></pitch><type>16th</type></note>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>8</duration><type>half</type></note>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>8</duration><type>half</type></note>
      </measure></part></score-partwise>"#;
    let result = convert_with_diagnostics(score, Options::default()).unwrap();
    let losses: Vec<_> = result
        .diagnostics
        .iter()
        .map(|d| (d.measure.as_deref(), d.feature))
        .collect();
    assert_eq!(
        losses,
        [(Some("7b"), "per-minute"), (Some("7b"), "duration")]
    );

    let consistent = score.replace("ca. 100", "100").replace("half", "quarter");
    let result = convert_with_diagnostics(&consistent, Options::default()).unwrap();
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
}
