use super::overlapping_notes;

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
        overlapping_notes(
            xml,
            ossia_types::MusicXmlConverter::Ossia,
            &crate::RunContext::default()
        )
        .unwrap(),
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
    assert!(overlapping_notes(
        xml,
        ossia_types::MusicXmlConverter::Ossia,
        &crate::RunContext::default()
    )
    .unwrap()
    .is_empty());
}

#[test]
fn overlap_analysis_does_not_compare_incompatible_divisions_after_backup() {
    let xml = br#"<score-partwise><part id="P1"><measure number="1"><attributes><divisions>8</divisions></attributes>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>8</duration></note><backup><duration>8</duration></backup>
      <attributes><divisions>4</divisions></attributes><note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration></note>
    </measure></part></score-partwise>"#;
    assert!(overlapping_notes(
        xml,
        ossia_types::MusicXmlConverter::Ossia,
        &crate::RunContext::default()
    )
    .unwrap()
    .is_empty());
}

#[test]
fn lilypond_checks_voice_intervals_across_staves_and_resets_each_measure() {
    let xml = br#"<score-partwise><part id="P1">
    <measure number="1"><attributes><divisions>4</divisions></attributes>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration></note>
      <backup><duration>3</duration></backup><forward><duration>1</duration></forward>
      <note><pitch><step>D</step><octave>5</octave></pitch><duration>4</duration><voice>1</voice><staff>2</staff></note>
    </measure><measure number="2">
      <note><unpitched/><duration>4</duration><voice>A</voice></note>
      <note><chord/><unpitched/><duration>4</duration><voice>A</voice><staff>2</staff></note>
      <backup><duration>4</duration></backup>
      <note><grace/><unpitched/><voice>A</voice></note>
      <note><unpitched/><duration>4</duration><voice>B</voice></note>
      <note><unpitched/><duration>4</duration><voice>A</voice></note>
    </measure><measure number="3">
      <note><rest/><duration>4</duration></note>
      <backup><duration>4</duration></backup>
      <note><unpitched/><duration>4</duration></note>
    </measure><measure number="4">
      <note><unpitched/><duration>4</duration><voice>B</voice></note>
      <backup><duration>4</duration></backup>
      <note><unpitched/><duration>1</duration><voice>B</voice></note>
    </measure></part></score-partwise>"#;
    assert_eq!(
        overlapping_notes(
            xml,
            ossia_types::MusicXmlConverter::LilyPond,
            &crate::RunContext::default()
        )
        .unwrap(),
        ["1", "4"]
    );
    assert!(overlapping_notes(
        xml,
        ossia_types::MusicXmlConverter::Ossia,
        &crate::RunContext::default()
    )
    .unwrap()
    .is_empty());
}
