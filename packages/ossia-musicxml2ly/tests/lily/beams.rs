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

#[test]
fn missing_beam_starts_are_repaired_only_across_contiguous_attacks() {
    use crate::duration::{Duration, DurationType};
    use crate::notation::Beam;
    use crate::note::Note;
    for (end_at, expected_isolated) in [(0.5, 0), (1.0, 2)] {
        let mut stream = Stream::with_kind(StreamKind::Voice);
        for (at, kind) in [(0.0, BeamType::Continue), (end_at, BeamType::Stop)] {
            let mut note = Note::from_name("G4")
                .unwrap()
                .with_duration(Duration::from_type(DurationType::Eighth));
            let mut beams = Beams::new();
            beams.beams_mut().push(Beam::new(kind, None));
            note.set_beams(beams);
            stream.insert(at, note);
        }
        let (repaired, isolated) = repairs(&stream);
        assert_eq!(isolated, expected_isolated);
        assert_eq!(repaired.len(), 2);
        for (event, expected) in stream
            .events()
            .iter()
            .zip([BeamType::Start, BeamType::Stop])
        {
            let beams = &repaired[&(event.element() as *const StreamElement as usize)];
            if expected_isolated == 0 {
                assert_eq!(beams.beams()[0].beam_type(), Some(expected));
            } else {
                assert!(beams.is_empty());
            }
        }
    }
}
