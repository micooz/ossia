use super::*;

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_musicxml_refuses_unsupported_notation_and_respects_context() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    for (source, feature) in [
        (
            r#"\new Staff << { c'2 \repeat volta 2 { d'2 } e'1 } \\ { g1 a1 } >>"#,
            "repeat boundary",
        ),
        (
            r#"{ \set tieWaitForNote = ##t c'4~ d'4 c'2 }"#,
            "non-adjacent tie",
        ),
        (r#"{ c'4\=1( d'\=2( e'\=1) f' }"#, "unclosed slur"),
        (r#"{ c'4) d'2. }"#, "unmatched slur"),
        (
            r#"{ \tuplet 3/2 { c'8*5 d'8 e'8 } }"#,
            "scaled duration inside a tuplet",
        ),
        ("\\score {{ c'1 }} \\score {{ d'1 }}", "one unambiguous"),
        (r#"\new DrumStaff \drummode { tri1 }"#, "triangle"),
        (
            r#"\new DrumStaff \with { \override StaffSymbol.line-count = #0 } \drummode { bd1 }"#,
            "drum staff line count",
        ),
        (
            r#"\new DrumStaff \drummode { \clef bass bd1 }"#,
            "nonstandard drum clef",
        ),
        (r#"\new Staff { \clef percussion c'1 }"#, "percussion clef"),
        (
            r#"\new DrumStaff \with { drumStyleTable = #timbales-style } \drummode { bd1 }"#,
            "drum style",
        ),
        (
            r#"{ \repeat volta 2 { \repeat volta 2 { c'1 } } }"#,
            "nested volta",
        ),
        (
            r#"{ \repeat volta 3 { c'1 } \alternative { \volta 1,3 { d'1 } \volta 2 { e'1 } } }"#,
            "alternative endings that do not cover consecutive repeat passes",
        ),
        (
            r#"\new Staff << { \repeat volta 2 { c'2 } d'2 } \\ { g'1 } >>"#,
            "repeat boundary",
        ),
        (
            r#"\new StaffGroup <<
          \new Staff = "up" \new Voice { c'1 \change Staff = "down" d'1 }
          \new Staff = "down" { s1 s1 }
        >>"#,
            "cross-staff",
        ),
        ("{ \\repeat segno 2 { c'1 } }", "jump"),
        (r#"{ \grace { r16 c' } d'1 }"#, "grace rest"),
        (
            r#"\new TabStaff { c,,,1 }"#,
            "without a playable integer fret",
        ),
        (
            r#"\score { <<
              \new ChordNames \chordmode { c1 }
              \new FretBoards \chordmode { g1 }
              \new TabStaff { c'1 }
            >> }"#,
            "matching chord symbol",
        ),
    ] {
        let source = format!("\\version \"2.26.0\"\n{source}\n");
        let snapshot = SourceSnapshot::new(DocumentId::new(), source.into_bytes()).unwrap();
        let error = engine.export_musicxml(&snapshot, &run).unwrap_err();
        assert_eq!(
            error.code,
            ErrorCode::UnsupportedSource,
            "{source}: {error:?}",
            source = snapshot.source()
        );
        assert!(error.message.contains(feature), "{error:?}");
        if matches!(feature, "cross-staff" | "triangle" | "drum style") {
            assert!(
                error
                    .detail
                    .as_ref()
                    .and_then(|detail| detail.get("position"))
                    .is_some(),
                "{error:?}"
            );
        }
    }
    let snapshot = SourceSnapshot::new(DocumentId::new(), LEAD_SHEET.as_bytes().to_vec()).unwrap();
    let cancelled = RunContext::default();
    cancelled.cancellation.cancel();
    assert_eq!(
        engine
            .export_musicxml(&snapshot, &cancelled)
            .unwrap_err()
            .code,
        ErrorCode::Cancelled
    );
    let expired = RunContext::new(Duration::ZERO);
    assert_eq!(
        engine
            .export_musicxml(&snapshot, &expired)
            .unwrap_err()
            .detail
            .unwrap()["reason"],
        "timeout"
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn optional_slur_recovery_keeps_pairs_and_reports_omissions() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    for source in [
        r#"{ c'4) d'( e') f'( }"#,
        r#"{ c'4\=1( d'\=2( e'\=1) f'\=3) }"#,
    ] {
        let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
        assert!(engine.export_musicxml(&snapshot, &run).is_err());
        let xml = engine
            .export_musicxml_with_options(&snapshot, &run, true)
            .unwrap();
        validate_schema(&xml, work.path(), "slur-recovery");
        let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
        assert_eq!(
            doc.descendants()
                .filter(|n| n.attribute("name") == Some("ossia:export-warning"))
                .count(),
            2
        );
        assert_eq!(
            doc.descendants()
                .filter(|n| n.has_tag_name("slur"))
                .map(|n| n.attribute("type").unwrap())
                .collect::<Vec<_>>(),
            ["start", "stop"]
        );
    }
}
