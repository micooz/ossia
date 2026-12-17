use super::*;

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn expressions_survive_extraction_without_changing_notes() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let mut missing = Vec::new();
    for (label, music, expected) in [
        (
            "ornaments",
            r#"c'4\trill d'\turn e'\mordent f'\fermata"#,
            &["trill-mark", "turn", "mordent", "fermata"][..],
        ),
        (
            "bows",
            r#"c'4\upbow d'\downbow e'\flageolet f'\open"#,
            &["up-bow", "down-bow", "harmonic", "open-string"],
        ),
        ("fingers", "c'4-1 d'-2 e'-3 f'-4", &["fingering"]),
        (
            "words",
            r#"c'4^"dolce & lento" d' e'_\markup { "sul G" } f'"#,
            &["words"],
        ),
        (
            "rehearsal",
            r#"\mark \default c'4 d' \mark "Trio" e' f'"#,
            &["rehearsal"],
        ),
        (
            "ottava",
            r#"\ottava #1 c'4 d' \ottava #0 e' f'"#,
            &["octave-shift"],
        ),
        (
            "glissando",
            r#"c'4\glissando d'\glissando e' f'"#,
            &["glissando"],
        ),
        (
            "trill-line",
            r#"c'4\startTrillSpan d' e'\stopTrillSpan f'"#,
            &["wavy-line"],
        ),
        (
            "pedals",
            r#"c'4\unaCorda d'\treCorde e'\sostenutoOn f'\sostenutoOff"#,
            &["sound"],
        ),
    ] {
        let bytes = export(&engine, &format!("{{ {music} }}"), &run);
        validate_schema(&bytes, work.path(), label);
        let doc = Document::parse(std::str::from_utf8(&bytes).unwrap()).unwrap();
        validate_measure_timing(doc.root_element(), label);
        let all = |tag: &str| {
            doc.descendants()
                .filter(|n| n.has_tag_name(tag))
                .collect::<Vec<_>>()
        };
        let texts = |tag: &str| {
            all(tag)
                .into_iter()
                .map(|n| n.text().unwrap())
                .collect::<Vec<_>>()
        };
        let kinds = |tag: &str| {
            all(tag)
                .into_iter()
                .map(|n| n.attribute("type").unwrap())
                .collect::<Vec<_>>()
        };
        assert_eq!(texts("step"), ["C", "D", "E", "F"]);
        assert_eq!(texts("octave"), ["4"; 4]);
        assert!(all("note").iter().all(|n| value(*n, "duration") == "1"));
        for tag in expected {
            if all(tag).is_empty() {
                missing.push((label, *tag));
            }
        }
        if missing.last().is_some_and(|(l, _)| *l == label) {
            continue;
        }
        match label {
            "fingers" => assert_eq!(texts("fingering"), ["1", "2", "3", "4"]),
            "words" => {
                assert_eq!(texts("words"), ["dolce & lento", "sul G"]);
                assert_eq!(texts("offset"), ["2"]);
                assert_eq!(all("direction")[1].attribute("placement"), Some("below"));
            }
            "rehearsal" => assert_eq!(texts("rehearsal"), ["A", "Trio"]),
            "ottava" => {
                assert_eq!(kinds("octave-shift"), ["down", "stop"]);
                assert_eq!(value(all("forward")[0], "duration"), "2");
            }
            "glissando" => assert_eq!(kinds("glissando"), ["start", "stop", "start", "stop"]),
            "trill-line" => assert_eq!(kinds("wavy-line"), ["start", "stop"]),
            "pedals" => {
                let sounds = all("sound");
                assert_eq!(sounds.len(), 4);
                for (pair, key) in sounds.chunks(2).zip(["soft-pedal", "sostenuto-pedal"]) {
                    assert_eq!(pair[0].attribute(key), Some("yes"));
                    assert_eq!(pair[1].attribute(key), Some("no"));
                }
            }
            _ => {}
        }
    }
    assert!(missing.is_empty(), "lost notation: {missing:?}");
}

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn chord_digits_and_explicit_breaks_keep_their_anchors() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let bytes = export(
        &engine,
        r#"{ <c'-1 e'-3 g'-5>1 \break a'1 \pageBreak b'1 }"#,
        &run,
    );
    validate_schema(&bytes, work.path(), "chord-digits");
    let doc = Document::parse(std::str::from_utf8(&bytes).unwrap()).unwrap();
    let notes = doc
        .descendants()
        .filter(|n| n.has_tag_name("note"))
        .collect::<Vec<_>>();
    for (n, digit) in notes.iter().zip(["1", "3", "5"]) {
        assert_eq!(
            n.descendants()
                .find(|n| n.has_tag_name("fingering"))
                .and_then(|n| n.text()),
            Some(digit)
        );
    }
    let bars = doc
        .descendants()
        .filter(|n| n.has_tag_name("measure"))
        .collect::<Vec<_>>();
    for (bar, attr) in bars[1..].iter().zip(["new-system", "new-page"]) {
        assert_eq!(named(*bar, "print")[0].attribute(attr), Some("yes"));
    }
}

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn after_grace_groups_belong_to_previous_attack_even_at_a_barline() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let bytes = export(
        &engine,
        r#"{ \afterGrace c'2 { b16 a } \afterGrace 1/1 d'2 { cis'16 } e'1 }"#,
        &run,
    );
    validate_schema(&bytes, work.path(), "after-grace");
    let doc = Document::parse(std::str::from_utf8(&bytes).unwrap()).unwrap();
    validate_measure_timing(doc.root_element(), "after-grace");
    let bars = doc
        .descendants()
        .filter(|n| n.has_tag_name("measure"))
        .collect::<Vec<_>>();
    assert_eq!(named(bars[0], "note").len(), 5);
    assert_eq!(named(bars[1], "note").len(), 1);
    let grace = doc
        .descendants()
        .filter(|n| n.has_tag_name("grace"))
        .collect::<Vec<_>>();
    assert_eq!(grace.len(), 3);
    for (n, percent) in grace.iter().zip(["12.5", "12.5", "0"]) {
        assert_eq!(n.attribute("steal-time-previous"), Some(percent));
        assert!(named(n.parent().unwrap(), "duration").is_empty());
    }
}

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn nested_tuplets_keep_display_and_sounding_ratios_separate() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let bytes = export(
        &engine,
        r#"{ \tuplet 3/2 { c'4 \tuplet 3/2 { d'8 e' f' } g'4 } r2 }"#,
        &run,
    );
    validate_schema(&bytes, work.path(), "nested");
    let doc = Document::parse(std::str::from_utf8(&bytes).unwrap()).unwrap();
    validate_measure_timing(doc.root_element(), "nested");
    let marks = doc
        .descendants()
        .filter(|n| n.has_tag_name("tuplet"))
        .map(|n| (n.attribute("type").unwrap(), n.attribute("number").unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        marks,
        [("start", "1"), ("start", "2"), ("stop", "2"), ("stop", "1")]
    );
    let ratios = doc
        .descendants()
        .filter(|n| n.has_tag_name("time-modification"))
        .map(|n| (value(n, "actual-notes"), value(n, "normal-notes")))
        .collect::<Vec<_>>();
    assert_eq!(
        ratios,
        [("3", "2"), ("9", "4"), ("9", "4"), ("9", "4"), ("3", "2")]
    );
}

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn grace_skip_is_silent_and_does_not_delay_the_next_note() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let bytes = export(&engine, r#"{ c'4 \grace { d'16 } s4 e'2 }"#, &run);
    validate_schema(&bytes, work.path(), "grace-skip");
    let doc = Document::parse(std::str::from_utf8(&bytes).unwrap()).unwrap();
    validate_measure_timing(doc.root_element(), "grace-skip");
    let notes = doc
        .descendants()
        .filter(|n| n.has_tag_name("note"))
        .collect::<Vec<_>>();
    assert_eq!(notes.len(), 4);
    assert_eq!(named(notes[1], "grace").len(), 1);
    assert_eq!(notes[2].attribute("print-object"), Some("no"));
    assert_eq!(named(notes[2], "rest").len(), 1);
    assert_eq!(value(notes[2], "duration"), value(notes[0], "duration"));
    assert_eq!(value(named(notes[3], "pitch")[0], "step"), "E");
}

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn nested_repeats_with_distinct_boundaries_keep_inner_counts() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let bytes = export(
        &engine,
        r#"{ \repeat volta 2 { c'1 \repeat volta 3 { d'1 e'1 } f'1 } g'1 }"#,
        &run,
    );
    validate_schema(&bytes, work.path(), "nested-volta");
    let doc = Document::parse(std::str::from_utf8(&bytes).unwrap()).unwrap();
    validate_measure_timing(doc.root_element(), "nested-volta");
    let repeats = doc
        .descendants()
        .filter(|n| n.has_tag_name("repeat"))
        .map(|n| {
            (
                n.parent()
                    .unwrap()
                    .parent()
                    .unwrap()
                    .attribute("number")
                    .unwrap(),
                n.attribute("direction").unwrap(),
                n.attribute("times"),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        repeats,
        [
            ("1", "forward", None),
            ("2", "forward", None),
            ("3", "backward", Some("3")),
            ("4", "backward", Some("2"))
        ]
    );
}

#[test]
#[ignore = "requires native LilyPond 2.26.0"]
fn chord_extensions_and_parallel_glissandi_survive_extraction() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let source = r#"<< \new ChordNames \chordmode { c1:1.3.5.9 c:7.9- c:maj7.11+^5 c:13 c:7sus4 }
        \new Staff { <c' e'>2\glissando <d' f'>2 c'1\prallmordent c'1 c'1 c'1 } >>"#;
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let result = engine
        .export_musicxml_report(&snapshot, &run, false)
        .unwrap();
    validate_schema(&result.musicxml, work.path(), "extensions");
    let doc = Document::parse(std::str::from_utf8(&result.musicxml).unwrap()).unwrap();
    validate_measure_timing(doc.root_element(), "extensions");
    assert_eq!(result.diagnostics.len(), 1);
    assert!(result.diagnostics[0]
        .diagnostic
        .message
        .contains("prallmordent"));
    assert_eq!(
        result.diagnostics[0]
            .diagnostic
            .position
            .as_ref()
            .unwrap()
            .line,
        2
    );
    let gliss = doc
        .descendants()
        .filter(|n| n.has_tag_name("glissando"))
        .map(|n| (n.attribute("type").unwrap(), n.attribute("number").unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        gliss,
        [("start", "1"), ("start", "2"), ("stop", "1"), ("stop", "2")]
    );
    let degrees = doc
        .descendants()
        .filter(|n| n.has_tag_name("degree"))
        .map(|n| {
            (
                value(n, "degree-value"),
                value(n, "degree-alter"),
                value(n, "degree-type"),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        degrees,
        [
            ("9", "0", "add"),
            ("9", "-1", "add"),
            ("5", "0", "subtract"),
            ("11", "1", "add"),
            ("13", "0", "add"),
            ("7", "0", "add")
        ]
    );
}
