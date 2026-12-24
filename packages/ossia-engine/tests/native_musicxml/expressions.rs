use super::*;

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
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
                let measure = all("measure")[0];
                let sequence: Vec<_> = measure
                    .children()
                    .filter(|n| n.is_element())
                    .filter_map(|n| {
                        if n.has_tag_name("note") {
                            Some(value(named(n, "pitch")[0], "step"))
                        } else if n.has_tag_name("direction") {
                            n.descendants()
                                .find(|d| d.has_tag_name("octave-shift"))
                                .and_then(|d| d.attribute("type"))
                        } else {
                            None
                        }
                    })
                    .collect();
                assert_eq!(sequence, ["down", "C", "D", "stop", "E", "F"]);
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
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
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
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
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
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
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
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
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
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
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
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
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

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn omitted_marks_positioned_rests_and_empty_voices_export_cleanly() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let source = r#"\version "2.26.0"
\score {
  \new PianoStaff <<
    \new Staff {
      << {
        << \context Voice = "v1" {
             \voiceOne
             \once \omit DynamicText <>\f
             \once \omit DynamicText <>\f
             \once \override Rest.staff-position = #4 r4
             \tuplet 3/2 { e'8( c' a) }
             \once \override Rest.staff-position = #4 r2
           }
           \context Voice = "v2" { \voiceTwo \once \omit DynamicText <>\f s1 } >>
      } \new Voice { \clef treble \time 4/4 <>\f <>\f } >>
      << {
        << \context Voice = "v1" { \oneVoice <d'' g''>4 <d'' b'' e''>2.\fermata } >>
      } \new Voice { \time 4/4 \once \omit Staff.TimeSignature \time 5/4 s1*5/4 } >>
      << {
        << \context Voice = "v3" {
             \voiceTwo
             \once \override Rest.staff-position = #-4 r4
             \tuplet 3/2 { f'8( d' b) }
             c''4\staccato
             \once \override Rest.staff-position = #-4 r4
           }
           \context Voice = "v4" { \voiceOne s1 } >>
      } \new Voice { \time 4/4 \once \omit Staff.TimeSignature \time 4/4 <>\mf <>\mf } >>
    }
    \new Staff {
      << {
        << \context Voice = "b1" { \voiceOne <a, e>4\staccato \once \override Rest.staff-position = #4 r4 r2 }
           \context Voice = "b2" { \voiceTwo s1 } >>
      } \new Voice { \clef bass \time 4/4 } >>
      << {
        << \context Voice = "b3" { \oneVoice e2.\fermata r4 } >>
      } \new Voice { \time 4/4 \once \omit Staff.TimeSignature \time 5/4 s1*5/4 } >>
      << {
        << \context Voice = "b1" { \voiceOne a,1 }
           \context Voice = "b2" { \voiceTwo s1 } >>
      } \new Voice { \time 4/4 \once \omit Staff.TimeSignature \time 4/4 } >>
    }
  >>
}
"#;
    let bytes = export(&engine, source, &run);
    validate_schema(&bytes, work.path(), "omitted-and-empty-voices");
    let doc = Document::parse(std::str::from_utf8(&bytes).unwrap()).unwrap();

    let all = |tag: &str| {
        doc.descendants()
            .filter(|n| n.has_tag_name(tag))
            .collect::<Vec<_>>()
    };
    let bars = all("measure");
    assert_eq!(bars.len(), 3);
    // Omitted and duplicated dynamics collapse to one visible dynamic per marking.
    assert_eq!(all("f").len(), 1);
    assert_eq!(all("mf").len(), 1);
    assert_eq!(value(all("direction")[0], "voice"), "1");
    assert_eq!(value(all("direction")[1], "voice"), "1");
    // Transient 1-bar hidden 5/4 override omits both hidden <time> elements,
    // leaving only the initial common-time signature.
    let times = all("time");
    assert_eq!(times.len(), 1);
    assert_eq!(times[0].attribute("print-object"), None);
    assert_eq!(times[0].attribute("symbol"), Some("common"));
    // Empty and inactive voices produce no redundant backup blocks (exactly one per bar between RH and LH).
    assert_eq!(all("backup").len(), 3);
    // Rests never carry <stem> and retain explicit staff-positions.
    for note in all("note") {
        if !named(note, "rest").is_empty() {
            assert!(named(note, "stem").is_empty(), "rest must not carry <stem>");
        }
    }
    let display_positions: Vec<_> = all("rest")
        .into_iter()
        .filter_map(|rest| {
            let step = named(rest, "display-step").first()?.text()?;
            let octave = named(rest, "display-octave").first()?.text()?;
            Some((step, octave))
        })
        .collect();
    assert_eq!(
        display_positions,
        [("F", "5"), ("F", "5"), ("A", "3"), ("E", "4"), ("E", "4")]
    );
    // VoiceTwo marks in measure 3 keep below placement.
    let m3_slurs: Vec<_> = bars[2]
        .descendants()
        .filter(|n| n.has_tag_name("slur"))
        .collect();
    assert_eq!(m3_slurs[0].attribute("placement"), Some("below"));
    let m3_tuplets: Vec<_> = bars[2]
        .descendants()
        .filter(|n| n.has_tag_name("tuplet"))
        .collect();
    assert_eq!(m3_tuplets[0].attribute("placement"), Some("below"));
    assert_eq!(m3_tuplets[0].attribute("bracket"), Some("no"));
    let m3_staccatos: Vec<_> = bars[2]
        .descendants()
        .filter(|n| n.has_tag_name("staccato"))
        .collect();
    assert_eq!(m3_staccatos[0].attribute("placement"), Some("below"));
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn scaled_skips_and_incomplete_tuplets_export_without_non_dyadic_forwards() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let source = r#"
\score {
  \new Staff {
    <<
      \context Voice = "main" {
        r4 e'8*2/3 [ s8*2/3 a8*2/3 ] r4 \tuplet 3/2 { f'8 [ b8 ] } s8*2/3
      }
      \new Voice { \time 4/4 s1*11/12 \clef bass }
    >>
  }
}
"#;
    let bytes = export(&engine, source, &run);
    validate_schema(&bytes, work.path(), "scaled-skips");
    let doc = Document::parse(std::str::from_utf8(&bytes).unwrap()).unwrap();
    validate_measure_timing(doc.root_element(), "scaled-skips");

    let all = |tag: &str| {
        doc.descendants()
            .filter(|n| n.has_tag_name(tag))
            .collect::<Vec<_>>()
    };
    // No voiced <forward> (only the voiceless mid-measure clef seek is allowed).
    for fwd in all("forward") {
        assert!(
            named(fwd, "voice").is_empty(),
            "scaled skips must not become voiced <forward>"
        );
    }
    let notes = all("note");
    assert_eq!(notes.len(), 8);
    // Both s8*2/3 skips materialize as print-object="no" triplet eighth rests.
    let hidden: Vec<_> = notes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.attribute("print-object") == Some("no"))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(hidden, [2, 7]);
    // Beat 2 gets an implicit hidden tuplet (bracket="no", show-number="none")
    // and Beat 4's beamed explicit tuplet emits bracket="no" and stops on the
    // completing hidden rest at index 7.
    let starts: Vec<_> = notes
        .iter()
        .enumerate()
        .filter_map(|(i, n)| {
            n.descendants()
                .find(|d| d.has_tag_name("tuplet") && d.attribute("type") == Some("start"))
                .map(|d| (i, d.attribute("bracket"), d.attribute("show-number")))
        })
        .collect();
    assert_eq!(
        starts,
        [(1, Some("no"), Some("none")), (5, Some("no"), None)]
    );
    let stops: Vec<_> = notes
        .iter()
        .enumerate()
        .filter(|(_, n)| {
            n.descendants()
                .any(|d| d.has_tag_name("tuplet") && d.attribute("type") == Some("stop"))
        })
        .map(|(i, _)| i)
        .collect();
    assert_eq!(stops, [3, 7]);
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn timed_dynamics_in_lyrics_keep_their_staff_and_position() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let source = r#"\version "2.26.0"
\score { \new PianoStaff <<
  \new Staff { c''1 }
  \new Staff <<
    { c4 d e f }
    \new Lyrics \lyricmode { \skip 4 \markup { \dynamic "pp" }4 "<"4 \markup \dynamic "f"4 }
  >>
>> }"#;
    let xml = export(&engine, source, &run);
    let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
    validate_measure_timing(doc.root(), "timed dynamics");
    assert_eq!(
        doc.descendants()
            .filter(|n| n.has_tag_name("lyric"))
            .count(),
        0
    );
    let divisions = doc
        .descendants()
        .find(|n| n.has_tag_name("divisions"))
        .unwrap()
        .text()
        .unwrap()
        .parse::<i64>()
        .unwrap();
    for (tag, beat) in [("pp", 1), ("words", 2), ("f", 3)] {
        let mark = doc.descendants().find(|n| n.has_tag_name(tag)).unwrap();
        let direction = mark
            .ancestors()
            .find(|node| node.has_tag_name("direction"))
            .unwrap();
        assert_eq!(value(direction, "staff"), "1");
        assert_eq!(
            value(direction, "offset").parse::<i64>().unwrap(),
            divisions * beat
        );
        if tag == "words" {
            assert_eq!(mark.text(), Some("<"));
        }
    }
}
