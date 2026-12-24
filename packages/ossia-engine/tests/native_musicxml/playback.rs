use super::*;

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_musicxml_roundtrips_plain_sustain_across_a_barline() {
    use ossia_engine::{CompileOptions, RenderFormat};
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let mut run = RunContext::default();
    run.musicxml_converter = Some(ossia_types::MusicXmlConverter::LilyPond);
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let source = r#"\version "2.26.0"
      \score { \new Staff << { \time 4/4 c'2. d'2 e'4 fis'2 }
        \\ { g'1 a'1 } >> \layout {} \midi {} }"#;
    let xml = export(&engine, source, &run);
    let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
    let elements = |tag| doc.descendants().filter(|n| n.has_tag_name(tag)).count();
    assert_eq!(elements("measure"), 2);
    assert_eq!(elements("tie"), 2);
    let converted = engine
        .convert(&xml, InputFormat::MusicXml, None, &run)
        .unwrap()
        .source
        .unwrap();
    let pitches = |ly: &str, name: &str| {
        let snapshot = SourceSnapshot::new(DocumentId::new(), ly.as_bytes().to_vec()).unwrap();
        let out = work.path().join(name);
        let rendered = engine
            .compile(
                &snapshot,
                &CompileOptions {
                    formats: vec![RenderFormat::Midi],
                    point_and_click: false,
                },
                &out,
                &run,
            )
            .unwrap();
        let data = std::fs::read(out.join(rendered.midi.unwrap().path)).unwrap();
        let midi = ossia_score::parse_midi(&data).unwrap();
        let mut notes = midi
            .tracks
            .iter()
            .flat_map(|t| &t.notes)
            .map(|n| (n.note, n.time, n.duration))
            .collect::<Vec<_>>();
        notes.sort_unstable();
        notes
    };
    let original = pitches(source, "original");
    assert_eq!(original.len(), 6);
    assert_eq!(pitches(&converted, "roundtrip"), original);
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_inferred_piano_triplets_render_and_play_at_the_written_subdivisions() {
    use ossia_engine::{CompileOptions, RenderFormat};
    use ossia_midi2xml::{
        quantize_piano_performance, write_musicxml_with_pickup, NotationGrid, NotationInstrument,
        PerformanceNote, TimeSignature,
    };
    let grid = NotationGrid::new(vec![0.0, 1.0], vec![0.0, 1.0]).unwrap();
    let meter = [TimeSignature {
        tick: 0,
        numerator: 2,
        denominator: 4,
    }];
    let mut expected = vec![
        (45_u8, 0_u64, 960_u64),
        (76, 0, 160),
        (77, 480, 480),
        (64, 720, 240),
        (72, 840, 120),
    ];
    for (start, step, pitches) in [
        (0, 160, [60, 61, 62]),
        (480, 80, [61, 60, 59]),
        (720, 40, [60, 61, 62]),
        (960, 160, [72, 74, 76]),
        (1440, 160, [77, 76, 74]),
    ] {
        for (j, pitch) in pitches.into_iter().enumerate() {
            expected.push((pitch, start + j as u64 * step, step));
        }
    }
    let input: Vec<_> = expected
        .iter()
        .map(|&(pitch, tick, duration)| {
            // The second bar is played late with a gradually decreasing delay.
            let delay = if tick < 960 {
                0
            } else {
                40 - (tick - 960) / 40
            };
            PerformanceNote {
                pitch,
                velocity: 72,
                start_seconds: (tick + delay) as f64 / 480.0,
                end_seconds: (tick + delay + duration - 3) as f64 / 480.0,
            }
        })
        .collect();
    let (quantized, _) = quantize_piano_performance(&grid, &input, &[], None, &meter, 0).unwrap();
    let xml =
        write_musicxml_with_pickup(&quantized.notes, &meter, 0, NotationInstrument::Piano).unwrap();
    assert_eq!(xml.matches("<time-modification>").count(), 16);

    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let mut run = RunContext::default();
    run.musicxml_converter = Some(ossia_types::MusicXmlConverter::LilyPond);
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let report = engine
        .convert(xml.as_bytes(), InputFormat::MusicXml, None, &run)
        .unwrap();
    let snapshot =
        SourceSnapshot::new(DocumentId::new(), report.source.unwrap().into_bytes()).unwrap();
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
    assert!(
        render.format_errors.is_empty(),
        "{:?}",
        render.format_errors
    );
    assert!(!render.pages.is_empty());
    let midi =
        ossia_score::parse_midi(&std::fs::read(assets.join(render.midi.unwrap().path)).unwrap())
            .unwrap();
    let ossia_score::MidiDivision::Ppqn { ticks_per_quarter } = midi.division else {
        panic!("expected MIDI ticks per quarter");
    };
    let mut actual: Vec<_> = midi
        .tracks
        .iter()
        .flat_map(|track| &track.notes)
        .map(|n| (n.note, n.time * 480, n.duration.unwrap() * 480))
        .collect();
    for (_, tick, duration) in &mut expected {
        *tick *= u64::from(ticks_per_quarter);
        *duration *= u64::from(ticks_per_quarter);
    }
    actual.sort_unstable();
    expected.sort_unstable();
    assert_eq!(actual, expected);
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn silent_lead_in_keeps_pickup_separate_from_the_first_full_measure() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let xml = export(
        &engine,
        r#"\version "2.26.0"
\score { <<
  \new Devnull { \grace { s4*1040/225 } s1*1/1920 }
  \new Staff { \partial 8 \time 3/4 \tempo 4 = 120 c'8 | d'2. | e'2. | }
>> \layout {} }"#,
        &run,
    );
    validate_schema(&xml, work.path(), "delayed-pickup");
    let text = std::str::from_utf8(&xml).unwrap();
    let doc = Document::parse(text).unwrap();
    let bars = named(named(doc.root_element(), "part")[0], "measure");
    assert_eq!(bars.len(), 3);
    assert_eq!(bars[0].attribute("implicit"), Some("yes"));
    assert_eq!(bars[1].attribute("implicit"), None);
    let ly = ossia_musicxml2ly::convert(text, Default::default()).unwrap();
    assert_eq!(ossia_score::playback_lead_in_ms(&ly), 1040);
    assert!(ly.contains(r"\partial"), "{ly}");
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_devnull_playback_tempos_at_score_positions() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let xml = export(
        &engine,
        r#"\version "2.26.0"
\score {
  <<
    \new Devnull {
      \grace { s4*1250/225 }
      s1*720/1920
      \once \omit Score.MetronomeMark \tempo 4 = 90
      s1*1200/1920
      \once \omit Score.MetronomeMark \tempo 4 = 108
      s1*1/1920
    }
    \new Staff { \tempo 4 = 132 c'1 | d'1 }
  >>
  \layout {}
}"#,
        &run,
    );
    validate_schema(&xml, work.path(), "playback-tempos");
    let source =
        ossia_musicxml2ly::convert(std::str::from_utf8(&xml).unwrap(), Default::default()).unwrap();
    assert!(source.contains(r"\grace { s4*1250/225 }"), "{source}");
    let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
    let parts = named(doc.root_element(), "part");
    assert_eq!(parts.len(), 1);
    let bars = named(parts[0], "measure");
    assert_eq!(bars.len(), 2);
    let divisions: i64 = value(named(bars[0], "attributes")[0], "divisions")
        .parse()
        .unwrap();
    let mut tempos = Vec::new();
    for (index, bar) in bars.iter().enumerate() {
        assert_eq!(named(*bar, "note").len(), 1);
        for sound in bar.descendants().filter(|n| n.has_tag_name("sound")) {
            let direction = sound.parent().unwrap();
            let offset = named(direction, "offset").first().map_or(0, |n| {
                assert_eq!(n.attribute("sound"), Some("yes"));
                n.text().unwrap().parse::<i64>().unwrap()
            });
            tempos.push((index, offset, sound.attribute("tempo").unwrap()));
        }
    }
    assert_eq!(
        tempos,
        [(0, 0, "132"), (0, divisions * 3 / 2, "90"), (1, 0, "108")]
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn exports_sustain_pedal_per_staff_with_precise_playback_offsets() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let source = r#"\version "2.26.0"
\score {
  \new PianoStaff <<
    \new Staff <<
      \new Voice { c''1 d''1 }
      \new Voice { s4*7/11 <>\sustainOn s4*37/11 <>\sustainOff <>\sustainOn s2 <>\sustainOff }
    >>
    \new Staff { \clef bass c1\sustainOn d1\sustainOff }
  >>
  \layout {}
}"#;
    let xml = export(&engine, source, &run);
    validate_schema(&xml, work.path(), "sustain");
    let doc = Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
    let part = named(doc.root_element(), "part")[0];
    let bars = named(part, "measure");
    let divisions: i64 = value(named(bars[0], "attributes")[0], "divisions")
        .parse()
        .unwrap();
    let mut pedals = Vec::new();
    for (bar, measure) in bars.iter().enumerate() {
        for mark in measure.descendants().filter(|n| n.has_tag_name("pedal")) {
            let direction = mark.parent().unwrap().parent().unwrap();
            let offset = named(direction, "offset").first().map_or(0, |n| {
                assert_eq!(n.attribute("sound"), Some("yes"));
                n.text().unwrap().parse::<i64>().unwrap()
            });
            let staff = value(direction, "staff");
            let kind = mark.attribute("type").unwrap();
            assert_eq!(mark.attribute("number"), Some(staff));
            assert_eq!(
                named(direction, "sound")[0].attribute("damper-pedal"),
                Some(if kind == "start" { "yes" } else { "no" })
            );
            pedals.push((staff, bar, offset, kind));
        }
    }
    pedals.sort_by_key(|&(staff, bar, offset, _)| (staff, bar, offset));
    assert_eq!(
        pedals,
        [
            ("1", 0, divisions * 7 / 11, "start"),
            ("1", 1, 0, "stop"),
            ("1", 1, 0, "start"),
            ("1", 1, divisions * 2, "stop"),
            ("2", 0, 0, "start"),
            ("2", 1, 0, "stop"),
        ]
    );

    let reimported =
        ossia_musicxml2ly::convert(std::str::from_utf8(&xml).unwrap(), Default::default()).unwrap();
    let playback = |text: &str, name: &str| {
        let snapshot = SourceSnapshot::new(DocumentId::new(), text.as_bytes().to_vec()).unwrap();
        let assets = work.path().join(name);
        let rendered = engine
            .compile(
                &snapshot,
                &ossia_engine::CompileOptions {
                    formats: vec![ossia_engine::RenderFormat::Midi],
                    point_and_click: false,
                },
                &assets,
                &run,
            )
            .unwrap();
        let bytes = std::fs::read(assets.join(rendered.midi.unwrap().path)).unwrap();
        let mut midi = ossia_score::parse_midi(&bytes).unwrap();
        midi.sustain.sort_by_key(|e| (e.time, e.channel));
        (midi.division, midi.sustain)
    };
    let before = playback(source, "before");
    assert_eq!(before.1.len(), pedals.len());
    assert_eq!(playback(&reimported, "after"), before);
}
