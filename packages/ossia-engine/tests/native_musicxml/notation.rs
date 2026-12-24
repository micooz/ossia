use super::*;

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_musicxml_exports_multiple_chord_tracks() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::new(Duration::from_secs(120));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let source = r#"\version "2.26.0"
\score {
  \new StaffGroup <<
    \new ChordNames \chordmode { c2:maj9 g2:11 }
    \new ChordNames { \omit ChordName \chordmode { a2:m9/+b s2 } }
    \new PianoStaff << \new Staff { c'1 } \new Staff { c1 } >>
    \new StaffGroup <<
      \new ChordNames \chordmode { d1:m }
      \new Staff { d'1 }
    >>
  >>
}
"#;
    let xml = export(&engine, source, &run);
    validate_schema(&xml, work.path(), "multiple-chord-tracks");
    let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
    let parts = named(doc.root_element(), "part");
    assert_eq!(parts.len(), 2);
    let harmonies = named(named(parts[0], "measure")[0], "harmony");
    assert_eq!(
        harmonies
            .iter()
            .map(|&chord| value(chord, "kind"))
            .collect::<Vec<_>>(),
        ["major-ninth", "minor-ninth", "dominant-11th"]
    );
    assert_eq!(harmonies[0].attribute("print-object"), None);
    assert_eq!(harmonies[1].attribute("print-object"), Some("no"));
    assert_eq!(value(named(harmonies[1], "bass")[0], "bass-step"), "B");
    let divisions = value(
        named(named(parts[0], "measure")[0], "attributes")[0],
        "divisions",
    )
    .parse::<i64>()
    .unwrap();
    assert!(named(harmonies[0], "offset").is_empty());
    assert!(named(harmonies[1], "offset").is_empty());
    assert_eq!(value(harmonies[2], "offset"), (divisions * 2).to_string());
    let harmonies = named(named(parts[1], "measure")[0], "harmony");
    assert_eq!(harmonies.len(), 1);
    assert_eq!(value(harmonies[0], "kind"), "minor");
    validate_measure_timing(doc.root_element(), "multiple-chord-tracks");
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_musicxml_preserves_cross_bar_chords_and_scaled_rhythm() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let ly = r#"\version "2.26.0"
        \new Staff { \time 4/4 r2. <c' e'>2~ <c' e'>4 r1*5/2
            g'8*2/3 a'8*2/3 b'8*2/3 c''8*4 }"#;
    let xml = export(&engine, ly, &run);
    validate_schema(&xml, work.path(), "scaled");
    let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
    let root = doc.root_element();
    validate_measure_timing(root, "scaled");
    let bars = named(named(root, "part")[0], "measure");
    assert_eq!(bars.len(), 5);
    let q = value(named(bars[0], "attributes")[0], "divisions")
        .parse::<i64>()
        .unwrap();
    let notes = named(bars[1], "note");
    for n in &notes[..2] {
        assert_eq!(value(*n, "duration"), q.to_string());
        let ties = named(*n, "tie");
        assert_eq!(ties.len(), 2);
        assert_eq!(ties[0].attribute("type"), Some("stop"));
        assert_eq!(ties[1].attribute("type"), Some("start"));
    }
    let last = named(bars[4], "note");
    for note in &last[..3] {
        assert_eq!(value(*note, "duration").parse::<i64>().unwrap() * 3, q);
        let ratio = named(*note, "time-modification")[0];
        assert_eq!(value(ratio, "actual-notes"), "3");
        assert_eq!(value(ratio, "normal-notes"), "2");
    }
    assert_eq!(value(last[3], "type"), "half");
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_musicxml_keeps_resolved_spans_and_unison_heads() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let ly = r#"\version "2.26.0"
        \new Staff { c'4\=1( d'4\=2( e'4\=1) <f' f'>4\=2) g'4 ~ g'4 a'2 }"#;
    let xml = export(&engine, ly, &run);
    let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
    let elements = |name| doc.descendants().filter(|n| n.has_tag_name(name)).count();
    assert_eq!(elements("pitch"), 8);
    assert_eq!(elements("chord"), 1);
    for kind in ["tie", "tied"] {
        let endpoints: Vec<_> = doc
            .descendants()
            .filter(|n| n.has_tag_name(kind))
            .map(|n| n.attribute("type").unwrap())
            .collect();
        assert_eq!(endpoints, ["start", "stop"], "{kind}");
    }
    let slurs = doc
        .descendants()
        .filter(|n| n.has_tag_name("slur"))
        .map(|n| (n.attribute("type").unwrap(), n.attribute("number").unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        slurs,
        [("start", "1"), ("start", "2"), ("stop", "1"), ("stop", "2")]
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_marked_fragments_and_inline_signatures() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    for (name, source, tag, count) in [
        ("partial", r#"{ c'1 \partial 4 d'4 e'1 }"#, "measure", 3),
        ("attack", r#"{ c'2. d'2-. e'2. }"#, "staccato", 1),
        ("tremolo", r#"{ r2. c'2:32 d'2. }"#, "tremolo", 2),
        ("chord", r#"{ r2. <c' e'>2\arpeggio r2. }"#, "arpeggiate", 2),
        ("scaled", r#"{ c'8*4[ d'8*4] }"#, "beam", 0),
        ("mixed-beams", r#"{ c'8[ d'8*4 e'8] r4 }"#, "beam", 0),
        (
            "split-tuplet",
            r#"{ r2.. \tuplet 3/2 { c'8 d' e' } r2.. }"#,
            "tuplet",
            2,
        ),
        (
            "short-meter",
            r#"{ c'2 \time 2/4 d'4 e'4 f'2 }"#,
            "measure",
            3,
        ),
        ("scaled-accent", r#"{ c'8*4-> d'2 }"#, "accent", 1),
        ("meter", r#"{ c'4 \time 3/4 d'2 e'2. f'2. }"#, "time", 2),
        ("key", r#"{ c'4 \key g \major d'2. e'1 }"#, "key", 1),
    ] {
        let xml = export(&engine, source, &run);
        validate_schema(&xml, work.path(), name);
        let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
        validate_measure_timing(doc.root_element(), name);
        assert_eq!(
            doc.descendants().filter(|n| n.has_tag_name(tag)).count(),
            count,
            "{name}"
        );
        if matches!(name, "key" | "meter") {
            let change = doc
                .descendants()
                .rfind(|n| n.has_tag_name(tag))
                .unwrap()
                .parent()
                .unwrap();
            let seek = change.prev_sibling_element().unwrap();
            assert!(seek.has_tag_name("forward"));
            assert_eq!(
                value(seek, "duration"),
                doc.descendants()
                    .find(|n| n.has_tag_name("divisions"))
                    .unwrap()
                    .text()
                    .unwrap()
            );
        }
    }
}
