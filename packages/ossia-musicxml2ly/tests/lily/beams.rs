use super::*;
use crate::notation::BeamType;

#[test]
fn repairs_missing_boundaries_per_voice_across_measures() {
    let xml = r#"<score-partwise version="4.0"><part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list><part id="P1">
        <measure number="1"><attributes><divisions>2</divisions><time><beats>2</beats><beat-type>4</beat-type></time></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type><beam number="1">begin</beam></note>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type><beam number="1">continue</beam></note>
        <note><pitch><step>E</step><octave>4</octave></pitch><duration>2</duration><voice>1</voice><type>quarter</type></note>
        </measure><measure number="2">
        <note><pitch><step>F</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type><beam number="1">begin</beam></note>
        <note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type><beam number="1">end</beam></note>
        <note><pitch><step>A</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type><beam number="1">begin</beam></note>
        <note><pitch><step>B</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type><beam number="1">continue</beam></note>
        </measure><measure number="3">
        <note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type><beam number="1">end</beam></note>
        </measure></part></score-partwise>"#;
    let score = crate::musicxml::from_musicxml_for_lilypond(xml).unwrap();
    let (repaired, isolated) = repairs(&score);
    assert_eq!(isolated, 0);
    assert_eq!(repaired.len(), 2);
    let b = repaired
        .values()
        .find(|b| b.beams()[0].beam_type() == Some(BeamType::Stop))
        .unwrap();
    assert_eq!(b.beams()[0].beam_type(), Some(BeamType::Stop));
}
#[test]
fn complete_beam_over_rest_is_not_rewritten() {
    let xml = r#"<score-partwise version="4.0"><part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list><part id="P1"><measure number="1"><attributes><divisions>2</divisions></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type><beam number="1">begin</beam></note>
        <note><rest/><duration>1</duration><voice>1</voice><type>eighth</type></note>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type><beam number="1">end</beam></note>
        </measure></part></score-partwise>"#;
    let score = crate::musicxml::from_musicxml_for_lilypond(xml).unwrap();
    let (repaired, isolated) = repairs(&score);
    assert!(repaired.is_empty());
    assert_eq!(isolated, 0);
}

#[test]
fn isolated_beam_is_reported_in_lilypond() {
    let xml = r#"<score-partwise version="4.0"><part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list><part id="P1"><measure number="1"><attributes><divisions>2</divisions></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type><beam number="1">begin</beam></note>
        <note><rest/><duration>1</duration><voice>1</voice><type>eighth</type></note>
        </measure></part></score-partwise>"#;
    let lily = crate::convert(xml, Default::default()).unwrap();
    assert!(lily.contains("omitted 1 isolated beam marks"));
}
