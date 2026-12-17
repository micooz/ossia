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
