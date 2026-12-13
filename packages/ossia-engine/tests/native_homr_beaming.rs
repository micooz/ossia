use ossia_engine::{ConvertOptions, Engine, InputFormat, RunContext};
use std::path::PathBuf;

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with prepared LilyPond resources"]
fn infer_beaming_preserves_default_conversion_and_enables_automatic_beams() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let mut context = RunContext::default();
    context.musicxml_converter = Some(ossia_types::MusicXmlConverter::LilyPond);
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let xml = br#"<score-partwise version="4.0"><part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list><part id="P1"><measure number="1"><attributes><divisions>2</divisions><time><beats>2</beats><beat-type>4</beat-type></time><clef><sign>G</sign><line>2</line></clef></attributes><note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><type>eighth</type></note><note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><type>eighth</type></note><note><pitch><step>E</step><octave>4</octave></pitch><duration>2</duration><type>quarter</type></note></measure></part></score-partwise>"#;
    let default = engine
        .convert(xml, InputFormat::MusicXml, None, &context)
        .unwrap()
        .source
        .unwrap();
    let inferred = engine
        .convert_with_options(
            xml,
            InputFormat::MusicXml,
            None,
            &context,
            ConvertOptions {
                infer_beaming: true,
                ..ConvertOptions::default()
            },
        )
        .unwrap()
        .source
        .unwrap();
    assert!(default.contains("autoBeaming = ##f"));
    assert!(!inferred.contains("autoBeaming = ##f"));
    assert!(default.contains("c8 d8 e4"));
    assert!(inferred.contains("c8 d8 e4"));
}
