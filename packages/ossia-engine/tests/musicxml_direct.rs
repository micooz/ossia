use super::{overfull_measures, unsupported_features};

#[test]
fn reports_observed_missing_musicxml_notation() {
    let xml = include_bytes!("../../../tests/fixtures/musicxml-conversion/expressions.musicxml");
    assert_eq!(
        unsupported_features(xml, &crate::RunContext::default()).unwrap(),
        [
            "articulations",
            "dynamics",
            "pedal markings",
            "repeats",
            "slurs"
        ]
    );
}

#[test]
fn ignores_similar_text_and_reads_namespaced_elements() {
    let xml = br#"<score-partwise xmlns:m="urn:test"><credit><words>slur pedal</words></credit><m:slur type="start"/></score-partwise>"#;
    assert_eq!(
        unsupported_features(xml, &crate::RunContext::default()).unwrap(),
        ["slurs"]
    );
}

#[test]
fn preserves_piano_group_and_chord_arpeggiation() {
    let xml = r#"<?xml version="1.0"?><score-partwise version="4.0">
      <part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list>
      <part id="P1"><measure number="1">
        <attributes><divisions>1</divisions><staves>2</staves><time><beats>4</beats><beat-type>4</beat-type></time>
          <clef number="1"><sign>G</sign><line>2</line></clef><clef number="2"><sign>F</sign><line>4</line></clef></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration><voice>1</voice><type>whole</type><staff>1</staff><notations><arpeggiate/></notations></note>
        <note><chord/><pitch><step>E</step><octave>4</octave></pitch><duration>4</duration><voice>1</voice><type>whole</type><staff>1</staff><notations><arpeggiate/></notations></note>
        <backup><duration>4</duration></backup>
        <note><pitch><step>C</step><octave>3</octave></pitch><duration>4</duration><voice>2</voice><type>whole</type><staff>2</staff></note>
      </measure></part></score-partwise>"#;
    let ly = ossia_musicxml2ly::convert(xml, Default::default()).unwrap();
    assert!(ly.contains("\\new PianoStaff"), "{ly}");
    assert_eq!(ly.matches("\\arpeggio").count(), 1, "{ly}");
}

#[test]
fn finds_overfull_measures_without_counting_chords_twice() {
    let xml = br#"<score-partwise><part id="P1">
      <measure number="1"><attributes><divisions>4</divisions><time><beats>6</beats><beat-type>8</beat-type></time></attributes>
      <note><duration>12</duration></note><note><chord/><duration>12</duration></note></measure>
      <measure number="2"><note><duration>13</duration></note><backup><duration>13</duration></backup><note><duration>12</duration></note></measure>
      </part></score-partwise>"#;
    assert_eq!(
        overfull_measures(xml, &crate::RunContext::default()).unwrap(),
        ["2"]
    );
}

#[test]
fn overfull_piano_measure_preserves_bar_timing() {
    let xml = include_str!("../../../tests/fixtures/musicxml-conversion/overfull-piano.musicxml");
    let ly = ossia_musicxml2ly::convert(xml, Default::default()).unwrap();
    assert!(ly.contains("\\time 13/16"), "{ly}");
    assert_eq!(ossia_score::build_index(&ly).measure_count().unwrap(), 3);
}

#[test]
fn overfull_opening_does_not_hide_original_time_signature() {
    let xml = include_str!("../../../tests/fixtures/musicxml-conversion/overfull-piano.musicxml")
        .replacen(
            "<backup><duration>12</duration></backup>",
            "<note><pitch><step>E</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>16th</type><staff>1</staff></note><backup><duration>13</duration></backup>",
            1,
        );
    let ly = ossia_musicxml2ly::convert(&xml, Default::default()).unwrap();
    assert!(ly.contains("\\time 6/8"));
    assert!(!ly.contains("\\time 13/16"));
}

#[test]
fn reports_same_pitch_overlaps_on_the_same_staff() {
    let xml = br#"<score-partwise><part id="P1"><measure number="12"><attributes><divisions>4</divisions></attributes>
    <note><pitch><step>G</step><alter>1</alter><octave>5</octave></pitch><duration>12</duration><staff>1</staff></note>
    <backup><duration>6</duration></backup>
    <note><pitch><step>A</step><alter>-1</alter><octave>5</octave></pitch><duration>2</duration><staff>1</staff></note>
    </measure><measure number="13"><note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><staff>1</staff></note>
    <backup><duration>2</duration></backup><note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><staff>2</staff></note>
    </measure></part></score-partwise>"#;
    assert_eq!(
        crate::musicxml_overlap::overlapping_notes(xml, &crate::RunContext::default()).unwrap(),
        ["12"]
    );
}

#[test]
fn overlap_detector_respects_chords_boundaries_and_divisions_changes() {
    let xml = br#"<score-partwise><part id="P1"><measure number="1"><attributes><divisions>4</divisions></attributes>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration></note>
      <note><chord/><pitch><step>E</step><octave>4</octave></pitch><duration>4</duration></note>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration></note>
      </measure><measure number="2">
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration></note>
      <attributes><divisions>8</divisions></attributes><backup><duration>4</duration></backup>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration></note>
      </measure></part></score-partwise>"#;
    assert!(
        crate::musicxml_overlap::overlapping_notes(xml, &crate::RunContext::default())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn ignores_overfull_analysis_for_mid_measure_divisions_or_meter_changes() {
    let xml = br#"<score-partwise><part id="P1">
      <measure number="1"><attributes><divisions>8</divisions><time><beats>2</beats><beat-type>4</beat-type></time></attributes><note><duration>8</duration></note><attributes><divisions>4</divisions></attributes><note><duration>4</duration></note></measure>
      <measure number="2"><note><duration>9</duration></note></measure>
      <measure number="3"><note><duration>4</duration></note><attributes><time><beats>1</beats><beat-type>4</beat-type></time></attributes><note><duration>4</duration></note></measure>
    </part></score-partwise>"#;
    assert_eq!(
        overfull_measures(xml, &crate::RunContext::default()).unwrap(),
        ["2"]
    );
}

#[test]
fn overlap_analysis_does_not_compare_incompatible_divisions_after_backup() {
    let xml = br#"<score-partwise><part id="P1"><measure number="1"><attributes><divisions>8</divisions></attributes>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>8</duration></note><backup><duration>8</duration></backup>
      <attributes><divisions>4</divisions></attributes><note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration></note>
    </measure></part></score-partwise>"#;
    assert!(
        crate::musicxml_overlap::overlapping_notes(xml, &crate::RunContext::default())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn forward_without_divisions_keeps_exact_spacer_and_pickup() {
    // The standalone forward fixtures use the reader's default 10080 ticks
    // per quarter. Their lengths in whole notes are 48/40320 and 84/40320.
    for (xml, duration) in [
        (
            include_str!(
                "../../../benchmarks/cases/musicxml/fixtures/debussy-f10-forward.musicxml"
            ),
            "1*1/840",
        ),
        (
            include_str!(
                "../../../benchmarks/cases/musicxml/fixtures/debussy-f21-forward.musicxml"
            ),
            "1*1/480",
        ),
    ] {
        let ly = ossia_musicxml2ly::convert(xml, Default::default()).unwrap();
        assert!(ly.contains(&format!("\\partial {duration}")), "{ly}");
        assert!(ly.contains(&format!("s {duration}")), "{ly}");
    }
}

#[test]
fn part_missing_divisions_uses_the_shared_time_unit() {
    let xml = r#"<score-partwise version="4.0">
      <part-list><score-part id="P1"><part-name>A</part-name></score-part>
      <score-part id="P2"><part-name>B</part-name></score-part></part-list>
      <part id="P1"><measure number="1"><attributes><divisions>48</divisions></attributes>
      <note><rest/><duration>192</duration><type>whole</type></note></measure></part>
      <part id="P2"><measure number="1"><forward><duration>48</duration></forward>
      <note><pitch><step>D</step><octave>4</octave></pitch><duration>48</duration>
      <type>quarter</type></note></measure></part></score-partwise>"#;
    let ly = ossia_musicxml2ly::convert(xml, Default::default()).unwrap();
    assert!(ly.contains("s 4 ") && ly.contains("d' 4 "), "{ly}");
    assert!(ly.contains("\\partial 32*16"), "{ly}");
}
