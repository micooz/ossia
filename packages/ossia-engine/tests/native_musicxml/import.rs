use super::*;

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_musicxml_import_renders_orphan_slashed_grace() {
    use ossia_engine::{CompileOptions, RenderFormat};
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let mut run = RunContext::default();
    run.musicxml_converter = Some(ossia_types::MusicXmlConverter::LilyPond);
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let report = engine
        .convert(
            include_bytes!("../../../../tests/fixtures/musicxml/orphan-slashed-grace.musicxml"),
            InputFormat::MusicXml,
            None,
            &run,
        )
        .unwrap();
    let source = report.source.unwrap();
    assert!(source.contains("\\slashedGrace { d8 }"), "{source}");
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.into_bytes()).unwrap();
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                point_and_click: true,
            },
            &work.path().join("assets"),
            &run,
        )
        .unwrap();
    assert!(
        render.format_errors.is_empty(),
        "{:?}",
        render.format_errors
    );
    assert!(!render.pages.is_empty());
    assert!(render.midi.is_some());
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_musicxml_import_keeps_inline_clef_and_tied_note() {
    use ossia_engine::{CompileOptions, RenderFormat};
    use ossia_score::{parse_midi, MidiDivision};

    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let mut run = RunContext::default();
    run.musicxml_converter = Some(ossia_types::MusicXmlConverter::LilyPond);
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let report = engine
        .convert(
            include_bytes!("../../../../tests/fixtures/musicxml/inline-clef.musicxml"),
            InputFormat::MusicXml,
            None,
            &run,
        )
        .unwrap();
    let source = report.source.unwrap();
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let assets = work.path().join("assets");
    let rendered = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Midi],
                point_and_click: false,
            },
            &assets,
            &run,
        )
        .unwrap();
    let midi =
        parse_midi(&std::fs::read(assets.join(rendered.midi.unwrap().path)).unwrap()).unwrap();
    let MidiDivision::Ppqn { ticks_per_quarter } = midi.division else {
        panic!("expected MIDI ticks per quarter");
    };
    let mut notes: Vec<_> = midi
        .tracks
        .iter()
        .flat_map(|track| &track.notes)
        .map(|note| (note.note, note.time, note.duration.unwrap()))
        .collect();
    notes.sort_unstable();
    let beat = u64::from(ticks_per_quarter);
    assert_eq!(notes, [(55, 4 * beat, 4 * beat), (72, 0, 8 * beat)]);

    let roundtrip = export(&engine, &source, &run);
    let doc = Document::parse(std::str::from_utf8(&roundtrip).unwrap()).unwrap();
    let part = named(doc.root_element(), "part")[0];
    let bars = named(part, "measure");
    let divisions = value(named(bars[0], "attributes")[0], "divisions");
    let inline = named(bars[1], "attributes")
        .into_iter()
        .find(|&attrs| !named(attrs, "clef").is_empty())
        .expect("the imported upper staff must still change clef");
    let clef = named(inline, "clef")[0];
    assert_eq!(clef.attribute("number"), Some("1"));
    assert_eq!(value(clef, "sign"), "F");
    assert_eq!(value(clef, "line"), "4");
    let seek = inline.prev_sibling_element().unwrap();
    assert!(seek.has_tag_name("forward"));
    assert_eq!(value(seek, "duration"), divisions);
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_musicxml_import_preserves_beamed_grace_attacks() {
    use ossia_engine::{CompileOptions, RenderFormat};
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let source = r#"\version "2.26.0"
        \score { \new Staff { c'4 \acciaccatura { d'32[ e'32] } f'2. } \layout {} \midi {} }"#;
    let xml = export(&engine, source, &run);
    let converted =
        ossia_musicxml2ly::convert(std::str::from_utf8(&xml).unwrap(), Default::default()).unwrap();
    let roundtrip = export(&engine, &converted, &run);
    let doc = Document::parse(std::str::from_utf8(&roundtrip).unwrap()).unwrap();
    let notes = doc
        .descendants()
        .filter(|n| n.has_tag_name("note"))
        .collect::<Vec<_>>();
    assert_eq!(notes.len(), 4);
    for (note, edge) in [(notes[1], "begin"), (notes[2], "end")] {
        assert_eq!(value(note, "type"), "32nd");
        assert_eq!(named(note, "grace").len(), 1);
        let beams = named(note, "beam");
        assert_eq!(beams.len(), 3);
        assert!(beams.iter().all(|b| b.text() == Some(edge)));
    }
    let playback = |ly: &str, name: &str| {
        let assets = work.path().join(name);
        let snapshot = SourceSnapshot::new(DocumentId::new(), ly.as_bytes().to_vec()).unwrap();
        let render = engine
            .compile(
                &snapshot,
                &CompileOptions {
                    formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                    point_and_click: false,
                },
                &assets,
                &run,
            )
            .unwrap();
        assert!(!render.pages.is_empty());
        let bytes = std::fs::read(assets.join(render.midi.unwrap().path)).unwrap();
        let midi = ossia_score::parse_midi(&bytes).unwrap();
        let notes = midi
            .tracks
            .iter()
            .flat_map(|t| &t.notes)
            .map(|n| (n.note, n.time, n.duration))
            .collect::<Vec<_>>();
        (midi.division, notes)
    };
    let original = playback(source, "original");
    assert_eq!(original.1.len(), 4);
    assert_eq!(playback(&converted, "converted"), original);
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_musicxml_import_keeps_meter_through_grace_group() {
    use ossia_engine::{CompileOptions, RenderFormat};

    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let xml = r#"<score-partwise><part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list>
      <part id="P1">
      <measure number="1"><attributes><divisions>1</divisions><time><beats>2</beats><beat-type>4</beat-type></time></attributes>
      <note><rest/><duration>2</duration><type>half</type></note></measure>
      <measure number="2"><attributes><time><beats>3</beats><beat-type>4</beat-type></time></attributes>
      <note><grace/><pitch><step>D</step><octave>4</octave></pitch><type>32nd</type></note>
      <note><grace/><pitch><step>E</step><octave>4</octave></pitch><type>32nd</type></note>
      <note><pitch><step>F</step><octave>4</octave></pitch><duration>3</duration><type>half</type><dot/></note></measure>
      <measure number="3"><attributes><time><beats>2</beats><beat-type>4</beat-type></time></attributes>
      <note><rest/><duration>2</duration><type>half</type></note></measure>
      </part></score-partwise>"#;
    let source = ossia_musicxml2ly::convert(xml, Default::default()).unwrap()
        .replace(r"\layout {", r#"\layout { \context { \Staff \override TimeSignature.output-attributes = #'((class . "meter")) }"#);
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let assets = work.path().join("assets");
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                point_and_click: false,
            },
            &assets,
            &run,
        )
        .unwrap();
    let svg = std::fs::read_to_string(assets.join(&render.pages[0].artifact.path)).unwrap();
    assert_eq!(svg.matches("class=\"meter\"").count(), 3, "{source}");
    let bytes = std::fs::read(assets.join(render.midi.unwrap().path)).unwrap();
    let midi = ossia_score::parse_midi(&bytes).unwrap();
    let ossia_score::MidiDivision::Ppqn { ticks_per_quarter } = midi.division else {
        panic!()
    };
    let beat = u64::from(ticks_per_quarter);
    assert_eq!(
        midi.time_signatures
            .iter()
            .map(|m| (m.tick, m.numerator, m.denominator))
            .collect::<Vec<_>>(),
        [(0, 2, 4), (2 * beat, 3, 4), (5 * beat, 2, 4)]
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_musicxml_exports_editable_notation() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let mut run = RunContext::new(Duration::from_secs(120));
    run.musicxml_converter = Some(ossia_types::MusicXmlConverter::LilyPond);
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let imported = engine
        .convert(
            include_bytes!("../../../../tests/fixtures/musicxml/xml-clean.musicxml"),
            InputFormat::MusicXml,
            None,
            &run,
        )
        .unwrap();
    let source = imported.source.unwrap();
    assert!(source.contains("c1"));
    let mut source = source.replacen("c1", "es1", 1);
    source.push_str("\n\\header { title = \"Edited XML source\" }\n");
    let edited = export(&engine, &source, &run);
    let text = std::str::from_utf8(&edited).unwrap();
    let doc = Document::parse(text).unwrap();
    assert!(text.contains("Edited XML source"));
    let pitch = doc
        .descendants()
        .find(|node| node.has_tag_name("pitch"))
        .unwrap();
    assert_eq!(value(pitch, "step"), "E");
    assert_eq!(value(pitch, "alter"), "-1");
    validate_schema(&edited, work.path(), "edited-import");
}
