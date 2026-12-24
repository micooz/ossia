use ossia_engine::*;
use serde_json::json;
use std::{fs, path::PathBuf, time::Duration};

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_convert_ly_migrates_an_independent_candidate() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let source = b"\\version \"2.14.2\"\n\\score { { \\times 2/3 { c'4 d' e' } } \\layout {} }\n";
    let report = engine.migrate_lilypond(source, &context).unwrap();
    assert_eq!(report.status, ImportStatus::Clean, "{:?}", report.blocking);
    assert_eq!(report.input_hash, ContentHash::of(source));
    let candidate = report.source.unwrap();
    assert!(candidate.contains(&format!("\\version \"{LILYPOND_VERSION}\"")));
    assert!(candidate.contains("\\tuplet 3/2"));
    assert!(engine
        .migrate_lilypond(b"\\version \"999.0.0\"", &context)
        .is_err());
    assert!(engine.migrate_lilypond(b"{ c'1 }", &context).is_err());
    let snapshot = SourceSnapshot::new(DocumentId::new(), candidate.into_bytes()).unwrap();
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                point_and_click: true,
            },
            &work.path().join("assets"),
            &context,
        )
        .unwrap();
    assert!(
        render.format_errors.is_empty(),
        "{:?}",
        render.format_errors
    );
    assert!(!render.pages.is_empty());
    let midi = fs::read(work.path().join("assets").join(render.midi.unwrap().path)).unwrap();
    let midi = ossia_score::parse_midi(&midi).unwrap();
    let ossia_score::MidiDivision::Ppqn { ticks_per_quarter } = midi.division else {
        panic!("expected metrical timing");
    };
    let span = u64::from(ticks_per_quarter) * 2 / 3;
    let notes: Vec<_> = midi
        .tracks
        .iter()
        .flat_map(|track| &track.notes)
        .map(|n| (n.note, n.time, n.duration))
        .collect();
    assert_eq!(
        notes,
        [
            (60, 0, Some(span)),
            (62, span, Some(span)),
            (64, 2 * span, Some(span))
        ]
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_starter_scores_identify_solo_instruments() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::new(Duration::from_secs(180));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    for (source, expected) in [
        (
            include_str!("../../ossia-backend/resources/starter/bach-bwv1004-05-chaconne.ly"),
            SampleInstrument::Violin,
        ),
        (
            include_str!("../../ossia-backend/resources/starter/ukulele-minuet-bwv-anh114.ly"),
            SampleInstrument::Ukulele,
        ),
    ] {
        let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
        let assets = work.path().join(format!("assets-{expected:?}"));
        let render = engine
            .compile(
                &snapshot,
                &CompileOptions {
                    formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                    point_and_click: true,
                },
                &assets,
                &context,
            )
            .unwrap();
        assert!(
            render.format_errors.is_empty(),
            "{:?}",
            render.format_errors
        );
        let midi =
            ossia_score::parse_midi(&fs::read(assets.join(render.midi.unwrap().path)).unwrap())
                .unwrap();
        let pages = render
            .pages
            .iter()
            .map(|page| {
                (
                    page.page,
                    fs::read_to_string(assets.join(&page.artifact.path)).unwrap(),
                )
            })
            .collect::<Vec<_>>();
        let index = ossia_score::build_index(source);
        let layout = ossia_score::build_layout(
            &index,
            &pages
                .iter()
                .map(|(page, svg)| ossia_score::SvgPage { page: *page, svg })
                .collect::<Vec<_>>(),
        )
        .unwrap();
        let playback =
            ossia_score::build_playback(&index, &layout, &midi, ContentHash::of(source.as_bytes()))
                .unwrap();
        assert!(!playback.notes.is_empty());
        assert!(
            playback
                .notes
                .iter()
                .all(|note| note.instrument == expected),
            "expected {expected:?}, parts: {:?}",
            playback.parts
        );
    }
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_playback_identifies_instruments_and_keeps_unison_parts() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::new(Duration::from_secs(180));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let source = r#"\version "2.26.0"
    \score { <<
      \new Staff = "partA" \with { instrumentName = "Ukulele" midiInstrument = "acoustic guitar (nylon)" } { c'4 d'4 }
      \new Staff = "partB" \with { instrumentName = "Violin" midiInstrument = "violin" } { c'4 e'4 }
    >> \layout {} \midi {} }"#;
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let assets = work.path().join("assets");
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                point_and_click: true,
            },
            &assets,
            &context,
        )
        .unwrap();
    assert!(
        render.format_errors.is_empty(),
        "{:?}",
        render.format_errors
    );
    let midi = ossia_score::parse_midi(&fs::read(assets.join(render.midi.unwrap().path)).unwrap())
        .unwrap();
    let pages = render
        .pages
        .iter()
        .map(|page| {
            (
                page.page,
                fs::read_to_string(assets.join(&page.artifact.path)).unwrap(),
            )
        })
        .collect::<Vec<_>>();
    let index = ossia_score::build_index(source);
    let layout = ossia_score::build_layout(
        &index,
        &pages
            .iter()
            .map(|(page, svg)| ossia_score::SvgPage { page: *page, svg })
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let playback =
        ossia_score::build_playback(&index, &layout, &midi, ContentHash::of(source.as_bytes()))
            .unwrap();
    let opening = playback
        .notes
        .iter()
        .filter(|note| note.pitch == 60 && note.start_seconds < 0.01)
        .collect::<Vec<_>>();
    assert_eq!(
        opening.len(),
        2,
        "parts: {:?}, notes: {:?}, MIDI: {:?}",
        playback.parts,
        playback.notes,
        midi.tracks
    );
    assert_ne!(opening[0].part_id, opening[1].part_id);
    assert!(
        opening
            .iter()
            .any(|note| note.instrument == SampleInstrument::Ukulele),
        "{:?}",
        playback.parts
    );
    assert!(
        opening
            .iter()
            .any(|note| note.instrument == SampleInstrument::Violin),
        "{:?}",
        playback.parts
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_notation_and_tab_do_not_double_the_same_performance() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::new(Duration::from_secs(180));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let source = r#"\version "2.26.0"
      music = { c'4 d'4 e'4 f'4 }
      \score { \new StaffGroup << \new Staff { \music } \new TabStaff { \music } >> \layout {} \midi {} }"#;
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let assets = work.path().join("assets");
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                point_and_click: true,
            },
            &assets,
            &context,
        )
        .unwrap();
    assert!(
        render.format_errors.is_empty(),
        "{:?}",
        render.format_errors
    );
    let midi = ossia_score::parse_midi(&fs::read(assets.join(render.midi.unwrap().path)).unwrap())
        .unwrap();
    assert_eq!(
        midi.tracks
            .iter()
            .map(|track| track.notes.len())
            .sum::<usize>(),
        8
    );
    let pages = render
        .pages
        .iter()
        .map(|page| {
            (
                page.page,
                fs::read_to_string(assets.join(&page.artifact.path)).unwrap(),
            )
        })
        .collect::<Vec<_>>();
    let index = ossia_score::build_index(source);
    let layout = ossia_score::build_layout(
        &index,
        &pages
            .iter()
            .map(|(page, svg)| ossia_score::SvgPage { page: *page, svg })
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let playback =
        ossia_score::build_playback(&index, &layout, &midi, ContentHash::of(source.as_bytes()))
            .unwrap();
    assert_eq!(playback.notes.len(), 4, "{:?}", playback.notes);
    assert_eq!(playback.parts.len(), 1, "{:?}", playback.parts);
    assert!(playback
        .notes
        .iter()
        .all(|note| note.instrument == SampleInstrument::Guitar));
    assert!(playback
        .groups
        .iter()
        .all(|group| group.element_ids.len() == 2));
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_midi_preserves_scaled_skip_timing() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::new(Duration::from_secs(180));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let source = "\\version \"2.26.0\" \\score { { c'4 \\skip 1*2 d'4 \\skip 4*3 e'4 } \\midi {} }";
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let assets = work.path().join("assets");
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Midi],
                point_and_click: true,
            },
            &assets,
            &context,
        )
        .unwrap();
    assert!(
        render.format_errors.is_empty(),
        "{:?}",
        render.format_errors
    );
    let parsed =
        ossia_score::parse_midi(&fs::read(assets.join(render.midi.unwrap().path)).unwrap())
            .unwrap();
    let ossia_score::MidiDivision::Ppqn { ticks_per_quarter } = parsed.division else {
        panic!("expected PPQN");
    };
    let notes = parsed
        .tracks
        .iter()
        .flat_map(|track| &track.notes)
        .collect::<Vec<_>>();
    assert_eq!(notes.len(), 3);
    assert_eq!(notes[0].time, 0);
    assert_eq!(notes[1].time, u64::from(ticks_per_quarter) * 9);
    assert_eq!(notes[2].time, u64::from(ticks_per_quarter) * 13);
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_playback_expands_folded_volta_on_the_same_printed_notes() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::new(Duration::from_secs(180));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let source =
        r#"\version "2.26.0" \score { \new Staff { \repeat volta 2 { c'4 d'4 e'2 } } \layout {} }"#;
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let assets = work.path().join("assets");
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                point_and_click: true,
            },
            &assets,
            &context,
        )
        .unwrap();
    assert!(
        render.format_errors.is_empty(),
        "{:?}",
        render.format_errors
    );
    let midi = ossia_score::parse_midi(&fs::read(assets.join(render.midi.unwrap().path)).unwrap())
        .unwrap();
    let pitches: Vec<_> = midi
        .tracks
        .iter()
        .flat_map(|track| &track.notes)
        .map(|note| note.note)
        .collect();
    assert_eq!(pitches, [60, 62, 64]);
    let pages = render
        .pages
        .iter()
        .map(|page| {
            (
                page.page,
                fs::read_to_string(assets.join(&page.artifact.path)).unwrap(),
            )
        })
        .collect::<Vec<_>>();
    let index = ossia_score::build_index(source);
    let layout = ossia_score::build_layout(
        &index,
        &pages
            .iter()
            .map(|(page, svg)| ossia_score::SvgPage { page: *page, svg })
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let playback =
        ossia_score::build_playback(&index, &layout, &midi, ContentHash::of(source.as_bytes()))
            .unwrap();
    assert_eq!(
        playback
            .notes
            .iter()
            .map(|note| note.pitch)
            .collect::<Vec<_>>(),
        [60, 62, 64, 60, 62, 64]
    );
    assert_eq!(playback.systems.len(), 2);
    for (i, span) in playback.systems.iter().enumerate() {
        assert_eq!((span.measure_start, span.measure_end), (1, 1));
        assert_eq!(span.repeat_passes.as_ref().unwrap()[0].pass, i + 1);
    }
    assert_eq!(playback.groups.len(), 6);
    for (first, second) in playback.groups[..3].iter().zip(&playback.groups[3..]) {
        assert!(!first.element_ids.is_empty());
        assert_eq!(first.element_ids, second.element_ids);
        assert!(first.start_seconds.unwrap() < second.start_seconds.unwrap());
    }
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_ossia_converter_lyrics_render_and_measures_are_locatable() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::new(Duration::from_secs(180));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let xml = include_str!("../../../tests/fixtures/musicxml-conversion/expressions.musicxml");
    let source = ossia_musicxml2ly::convert(xml, Default::default()).unwrap();
    let index = ossia_score::build_index(&source);
    assert_eq!(index.measure_count(), Ok(1), "{index:#?}");
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let assets = work.path().join("assets");
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                point_and_click: true,
            },
            &assets,
            &context,
        )
        .unwrap();
    assert!(
        render.format_errors.is_empty(),
        "{:?}",
        render.format_errors
    );
    let svg = fs::read_to_string(assets.join(&render.pages[0].artifact.path)).unwrap();
    assert!(svg.contains("Hello") && svg.contains("world"));
    assert!(!render
        .diagnostics
        .iter()
        .any(|d| d.message.contains("alignBelowContext")));
    let midi = ossia_score::parse_midi(&fs::read(assets.join(render.midi.unwrap().path)).unwrap())
        .unwrap();
    let layout = ossia_score::build_layout(
        &index,
        &[ossia_score::SvgPage {
            page: render.pages[0].page,
            svg: &svg,
        }],
    )
    .unwrap();
    let playback =
        ossia_score::build_playback(&index, &layout, &midi, ContentHash::of(source.as_bytes()))
            .unwrap();
    assert_eq!(
        playback
            .notes
            .iter()
            .map(|note| note.pitch)
            .collect::<Vec<_>>(),
        [67, 69]
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_overfull_piano_keeps_measure_and_playback_boundaries_aligned() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::new(Duration::from_secs(180));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let xml = include_str!("../../../tests/fixtures/musicxml-conversion/overfull-piano.musicxml");
    let source = ossia_musicxml2ly::convert(xml, Default::default()).unwrap();
    let index = ossia_score::build_index(&source);
    assert_eq!(index.measure_count(), Ok(3));
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let assets = work.path().join("assets");
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                point_and_click: true,
            },
            &assets,
            &context,
        )
        .unwrap();
    assert!(
        render.format_errors.is_empty(),
        "{:?}",
        render.format_errors
    );
    let svg = fs::read_to_string(assets.join(&render.pages[0].artifact.path)).unwrap();
    let midi = ossia_score::parse_midi(&fs::read(assets.join(render.midi.unwrap().path)).unwrap())
        .unwrap();
    let ppqn = match midi.division {
        ossia_score::MidiDivision::Ppqn { ticks_per_quarter } => u64::from(ticks_per_quarter),
        _ => panic!("expected PPQN timing"),
    };
    let third_bar = ppqn * 25 / 4;
    for pitch in [53, 77] {
        assert!(
            midi.tracks
                .iter()
                .flat_map(|track| &track.notes)
                .any(|note| note.note == pitch && note.time == third_bar),
            "pitch {pitch}, tick {third_bar}"
        );
    }
    let layout = ossia_score::build_layout(
        &index,
        &[ossia_score::SvgPage {
            page: render.pages[0].page,
            svg: &svg,
        }],
    )
    .unwrap();
    let playback =
        ossia_score::build_playback(&index, &layout, &midi, ContentHash::of(source.as_bytes()))
            .unwrap();
    assert_eq!(
        playback
            .systems
            .iter()
            .map(|system| system.measure_end)
            .max(),
        Some(3)
    );
}

#[test]
fn unmatched_slur_stop_does_not_create_a_fake_slur() {
    let xml = include_str!("../../../tests/fixtures/musicxml-conversion/unmarked-tuplet.musicxml");
    let marked = xml.replacen(
        "<notations/>",
        "<notations><slur type=\"stop\" number=\"1\"/></notations>",
        1,
    );
    let plain = ossia_musicxml2ly::convert(xml, Default::default()).unwrap();
    let with_stop = ossia_musicxml2ly::convert(&marked, Default::default()).unwrap();
    assert_eq!(plain, with_stop);
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_unmarked_tuplet_retains_musicxml_timing() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::new(Duration::from_secs(180));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let xml = include_str!("../../../tests/fixtures/musicxml-conversion/unmarked-tuplet.musicxml");
    let source = ossia_musicxml2ly::convert(xml, Default::default()).unwrap();
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let assets = work.path().join("assets");
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Midi],
                point_and_click: true,
            },
            &assets,
            &context,
        )
        .unwrap();
    let midi = ossia_score::parse_midi(&fs::read(assets.join(render.midi.unwrap().path)).unwrap())
        .unwrap();
    let ppqn = match midi.division {
        ossia_score::MidiDivision::Ppqn { ticks_per_quarter } => u64::from(ticks_per_quarter),
        _ => panic!("expected PPQN"),
    };
    let notes: Vec<_> = midi.tracks.iter().flat_map(|track| &track.notes).collect();
    for (pitch, start, length) in [
        (69, ppqn * 5 / 2, ppqn / 3),
        (71, ppqn * 17 / 6, ppqn / 6),
        (72, ppqn * 3, ppqn * 3),
    ] {
        assert!(
            notes.iter().any(|note| note.note == pitch
                && note.time == start
                && note.duration == Some(length)),
            "missing {pitch} at {start} for {length}: {notes:?}"
        );
    }
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT and OSSIA_TEST_LY_INPUTS"]
fn native_midi_export_from_external_sources() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let paths = std::env::split_paths(&std::env::var_os("OSSIA_TEST_LY_INPUTS").unwrap())
        .collect::<Vec<_>>();
    assert!(!paths.is_empty());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::new(Duration::from_secs(180));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    for path in paths {
        let source = fs::read_to_string(&path).unwrap();
        let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
        let assets = work.path().join("assets");
        let render = engine
            .compile(
                &snapshot,
                &CompileOptions {
                    formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                    point_and_click: true,
                },
                &assets,
                &context,
            )
            .unwrap();
        assert!(
            render.format_errors.is_empty(),
            "{}: {:?}",
            path.display(),
            render.format_errors
        );
        assert!(!render.pages.is_empty(), "{}", path.display());
        let midi = render.midi.expect("MIDI artifact");
        let parsed = ossia_score::parse_midi(&fs::read(assets.join(midi.path)).unwrap()).unwrap();
        assert!(
            parsed.tracks.iter().any(|track| !track.notes.is_empty()),
            "{}",
            path.display()
        );
        let pages = render
            .pages
            .iter()
            .map(|page| {
                (
                    page.page,
                    fs::read_to_string(assets.join(&page.artifact.path)).unwrap(),
                )
            })
            .collect::<Vec<_>>();
        let index = ossia_score::build_index(&source);
        let layout = ossia_score::build_layout(
            &index,
            &pages
                .iter()
                .map(|(page, svg)| ossia_score::SvgPage { page: *page, svg })
                .collect::<Vec<_>>(),
        )
        .unwrap();
        let playback = ossia_score::build_playback(
            &index,
            &layout,
            &parsed,
            ContentHash::of(source.as_bytes()),
        )
        .unwrap();
        assert!(!playback.notes.is_empty(), "{}", path.display());
        let wav = render_wav(
            &playback,
            &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ui/public/audio"),
            &context,
        )
        .unwrap();
        assert!(wav.starts_with(b"RIFF"));
        assert!(wav[44..].iter().any(|byte| *byte != 0));
        let progress = context.progress().unwrap();
        assert_eq!(progress.phase, "audio");
        assert_eq!((progress.completed, progress.total), (Some(100), Some(100)));
        eprintln!(
            "{}: MIDI notes {}, playback notes {}, {:.1}s, WAV {} bytes",
            path.display(),
            parsed
                .tracks
                .iter()
                .map(|track| track.notes.len())
                .sum::<usize>(),
            playback.notes.len(),
            playback.duration_seconds,
            wav.len()
        );
    }
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_conversion_compilation_cache_and_original_mapping() {
    let root = PathBuf::from(
        std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").expect("set OSSIA_TEST_LILYPOND_ROOT"),
    );
    let work = tempfile::tempdir().unwrap();
    fn copy_tree(from: &std::path::Path, to: &std::path::Path) {
        fs::create_dir(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                copy_tree(&entry.path(), &to.join(entry.file_name()));
            } else {
                fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
            }
        }
    }
    let relocated = work.path().join("中文 engine with spaces");
    copy_tree(&root, &relocated);
    let root = relocated;
    let scratch = work.path().join("中文 scratch");
    let mut context = RunContext::new(Duration::from_secs(180));
    context.musicxml_converter = Some(ossia_types::MusicXmlConverter::LilyPond);
    let engine = Engine::verify(&root, &scratch, &context).unwrap();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let document = "10000000-0000-4000-8000-000000000001".parse().unwrap();
    let options = CompileOptions {
        formats: vec![RenderFormat::Svg, RenderFormat::Pdf, RenderFormat::Midi],
        point_and_click: true,
    };
    let assets = work.path().join("产物 assets");
    let mut evidence = Vec::new();
    for (file, format, expected) in [
        ("polyphonic-pages.ly", InputFormat::Ly, ImportStatus::Clean),
        ("unicode-crlf-bom.ly", InputFormat::Ly, ImportStatus::Clean),
        ("standard-include.ly", InputFormat::Ly, ImportStatus::Clean),
        (
            "xml-clean.musicxml",
            InputFormat::MusicXml,
            ImportStatus::Clean,
        ),
        ("xml-clean.mxl", InputFormat::Mxl, ImportStatus::Clean),
        (
            "xml-rehearsal.musicxml",
            InputFormat::MusicXml,
            ImportStatus::Clean,
        ),
        (
            "xml-loss.musicxml",
            InputFormat::MusicXml,
            ImportStatus::NeedsConfirmation,
        ),
        (
            "xml-negative-skip.musicxml",
            InputFormat::MusicXml,
            ImportStatus::NeedsConfirmation,
        ),
        (
            "midi-valid.mid",
            InputFormat::Midi,
            ImportStatus::NeedsConfirmation,
        ),
    ] {
        let bytes = fs::read(fixtures.join("inputs").join(file)).unwrap();
        let before = ContentHash::of(&bytes);
        let report = engine.convert(&bytes, format, None, &context).unwrap();
        assert_eq!(report.status, expected, "{file}: {report:?}");
        if file == "xml-negative-skip.musicxml" {
            assert!(report.confirmation.is_some());
            assert!(report
                .losses
                .iter()
                .any(|line| line.contains("overlap within one MusicXML voice (measures: 1)")));
            assert!(!report
                .losses
                .iter()
                .any(|line| line.contains("Negative skip")));
        }
        if format == InputFormat::Midi {
            assert!(report.confirmation.is_some());
            assert!(report
                .losses
                .iter()
                .any(|loss| loss.contains("quantized the original MIDI timing")));
        }
        let again = engine.convert(&bytes, format, None, &context).unwrap();
        assert_eq!(
            report.source, again.source,
            "conversion source must not depend on scratch path"
        );
        assert_eq!(report.confirmation, again.confirmation);
        if expected == ImportStatus::Refused {
            assert!(report.source.is_none());
            assert_eq!(
                engine
                    .convert(&bytes, format, Some(&before), &context)
                    .unwrap_err()
                    .code,
                ErrorCode::ImportRefused
            );
            evidence.push(json!({"input":file,"report":report}));
            continue;
        }
        if let Some(token) = &report.confirmation {
            let confirmed = engine
                .convert(&bytes, format, Some(token), &context)
                .unwrap();
            assert!(confirmed.confirmed);
            assert_eq!(
                engine
                    .convert(&bytes, format, Some(&before), &context)
                    .unwrap_err()
                    .code,
                ErrorCode::Conflict
            );
        }
        let source = report.source.as_ref().unwrap();
        let snapshot = SourceSnapshot::new(document, source.as_bytes().to_vec()).unwrap();
        let manifest = engine
            .compile(&snapshot, &options, &assets, &context)
            .unwrap();
        assert!(!manifest.pages.is_empty(), "{file}: {manifest:?}");
        assert!(manifest.pdf.is_some(), "{file}: {manifest:?}");
        assert!(manifest.midi.is_some(), "{file}: {manifest:?}");
        assert!(manifest.format_errors.is_empty(), "{file}: {manifest:?}");
        if file == "polyphonic-pages.ly" {
            assert_eq!(manifest.pages.len(), 2);
        }
        let index = ossia_score::build_index(source);
        let svg: Vec<_> = manifest
            .pages
            .iter()
            .map(|p| fs::read_to_string(assets.join(&p.artifact.path)).unwrap())
            .collect();
        let pages: Vec<_> = svg
            .iter()
            .enumerate()
            .map(|(i, s)| ossia_score::SvgPage {
                page: i as u32 + 1,
                svg: s,
            })
            .collect();
        let layout = ossia_score::build_layout(&index, &pages).unwrap();
        assert!(
            layout
                .pages
                .iter()
                .any(|p| p.elements.iter().any(|e| e.anchor.is_some())),
            "{file}: missing anchors"
        );
        for page in &layout.pages {
            for anchor in page.elements.iter().filter_map(|e| e.anchor.as_ref()) {
                assert!(
                    ossia_score::SourceMap::new(source)
                        .anchor_byte(anchor.line, anchor.char_offset)
                        .is_some(),
                    "{file}: {anchor:?}"
                );
            }
        }
        for text in &svg {
            assert!(!text.contains(&work.path().to_string_lossy().to_string()));
        }
        let fresh = Engine::verify(&root, &scratch, &context).unwrap();
        assert_eq!(
            fresh
                .compile(&snapshot, &options, &assets, &context)
                .unwrap(),
            manifest
        );
        let first = assets.join(&manifest.pages[0].artifact.path);
        fs::write(&first, "damaged").unwrap();
        assert_eq!(
            engine
                .compile(&snapshot, &CompileOptions::default(), &assets, &context)
                .unwrap()
                .pages,
            manifest.pages
        );
        fs::remove_file(&first).unwrap();
        assert_eq!(
            engine
                .compile(&snapshot, &CompileOptions::default(), &assets, &context)
                .unwrap()
                .pages,
            manifest.pages
        );
        assert_eq!(snapshot.bytes(), source.as_bytes());
        assert_eq!(
            ContentHash::of(&fs::read(fixtures.join("inputs").join(file)).unwrap()),
            before
        );
        evidence.push(json!({"input":file,"report":report,"render":manifest,"sourceUnchanged":true,"cacheAfterRestart":true,"damagedAndMissingRebuilt":true}));
    }
    // A source error after the derivation point must still refer to original source bytes.
    let invalid = "\\version \"2.26.0\"\r\n\\pointAndClickOff\r\n\\score { { \\mark \\markup { \"中文😀\" }\t\\unknownProbe c'1 } \\layout {} }\r\n";
    let snapshot = SourceSnapshot::new(document, invalid.as_bytes().to_vec()).unwrap();
    let result = engine
        .compile(&snapshot, &options, &assets, &context)
        .unwrap();
    assert!(!result.format_errors.is_empty());
    assert!(
        result.diagnostics.iter().any(|d| d
            .position
            .is_some_and(|p| invalid[p.byte..].starts_with("\\unknownProbe"))),
        "{result:?}"
    );
    assert!(fs::read_dir(&scratch).unwrap().next().is_none());
    if let Some(output) = std::env::var_os("OSSIA_NATIVE_EVIDENCE") {
        fs::write(output, format!("{}\n", serde_json::to_string_pretty(&json!({"target":host_target().unwrap(),"engineBuildId":engine.build_id(),"cases":evidence,"diagnosticSourceMapping":true,"relocatedResourcesWithUnicodeAndSpaces":true})).unwrap())).unwrap();
    }
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn chord_names_do_not_contribute_to_midi() {
    let root = PathBuf::from(
        std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").expect("set OSSIA_TEST_LILYPOND_ROOT"),
    );
    let work = tempfile::tempdir().unwrap();
    let engine =
        Engine::verify(&root, &work.path().join("scratch"), &RunContext::default()).unwrap();
    let source = r#"\version "2.26.0"
harmonies = \chordmode { d1 }
\score { <<
  \new ChordNames { \chordmode { c1 } }
  \new ChordNames \harmonies
  \new Staff { c'1 }
>> \layout {} \midi {} }
"#;
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let artifacts = work.path().join("artifacts");
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Midi],
                point_and_click: false,
            },
            &artifacts,
            &RunContext::default(),
        )
        .unwrap();
    assert!(
        render.format_errors.is_empty(),
        "{:?}",
        render.format_errors
    );
    let midi = ossia_score::parse_midi(
        &fs::read(artifacts.join(&render.midi.as_ref().unwrap().path)).unwrap(),
    )
    .unwrap();
    let notes: Vec<_> = midi.tracks.iter().flat_map(|track| &track.notes).collect();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0].note, 60);
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn pdf_renders_with_bundled_ghostscript() {
    let root = PathBuf::from(
        std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").expect("set OSSIA_TEST_LILYPOND_ROOT"),
    );
    let work = tempfile::tempdir().unwrap();
    let engine =
        Engine::verify(&root, &work.path().join("scratch"), &RunContext::default()).unwrap();
    let source = r#"\version "2.26.0"
\score { \new Staff { c'4 d' e' f' | } \layout {} }
"#;
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let artifacts = work.path().join("artifacts");
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Pdf],
                point_and_click: false,
            },
            &artifacts,
            &RunContext::default(),
        )
        .unwrap();

    assert!(
        render.format_errors.is_empty(),
        "{:?}",
        render.format_errors
    );
    let pdf = render.pdf.expect("PDF should be produced");
    assert!(fs::read(artifacts.join(pdf.path))
        .unwrap()
        .starts_with(b"%PDF-"));
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn omr_conversion_can_drop_musicxml_page_layout() {
    let root = PathBuf::from(
        std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").expect("set OSSIA_TEST_LILYPOND_ROOT"),
    );
    let work = tempfile::tempdir().unwrap();
    let engine =
        Engine::verify(&root, &work.path().join("scratch"), &RunContext::default()).unwrap();
    let source = br#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="4.0">
  <defaults>
    <scaling><millimeters>6.4347</millimeters><tenths>40</tenths></scaling>
    <page-layout>
      <page-height>2006</page-height>
      <page-width>1465</page-width>
    </page-layout>
  </defaults>
  <part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list>
  <part id="P1">
    <measure number="1">
      <attributes><divisions>1</divisions><key><fifths>0</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time><clef><sign>G</sign><line>2</line></clef></attributes>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration><type>whole</type></note>
    </measure>
  </part>
</score-partwise>
"#;
    let mut context = RunContext::default();
    context.musicxml_converter = Some(MusicXmlConverter::LilyPond);
    let layout = engine
        .convert(source, InputFormat::MusicXml, None, &context)
        .unwrap();
    assert!(layout.source.unwrap().contains("paper-width"));
    let compact = engine
        .convert_with_options(
            source,
            InputFormat::MusicXml,
            None,
            &context,
            ConvertOptions {
                ignore_page_layout: true,
                ..ConvertOptions::default()
            },
        )
        .unwrap();
    let compact = compact.source.unwrap();
    assert!(!compact.contains("paper-width"));
    assert!(!compact.contains("paper-height"));
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_ossia_converter_repaired_beam_playback_is_locatable() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::new(Duration::from_secs(180));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let xml = r#"<score-partwise version="4.0"><part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list><part id="P1"><measure number="1"><attributes><divisions>2</divisions><time><beats>2</beats><beat-type>4</beat-type></time></attributes>
<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type><beam number="1">begin</beam></note>
<note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type><beam number="1">continue</beam></note>
<note><pitch><step>E</step><octave>4</octave></pitch><duration>2</duration><voice>1</voice><type>quarter</type></note></measure></part></score-partwise>"#;
    let source = ossia_musicxml2ly::convert(xml, Default::default()).unwrap();
    let index = ossia_score::build_index(&source);
    assert_eq!(index.measure_count(), Ok(1), "{index:#?}");
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let assets = work.path().join("assets");
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                point_and_click: true,
            },
            &assets,
            &context,
        )
        .unwrap();
    assert!(
        render.format_errors.is_empty(),
        "{:?}",
        render.format_errors
    );
    let svg = fs::read_to_string(assets.join(&render.pages[0].artifact.path)).unwrap();
    assert!(!svg.is_empty());
    let midi = ossia_score::parse_midi(&fs::read(assets.join(render.midi.unwrap().path)).unwrap())
        .unwrap();
    let layout = ossia_score::build_layout(
        &index,
        &[ossia_score::SvgPage {
            page: render.pages[0].page,
            svg: &svg,
        }],
    )
    .unwrap();
    let playback =
        ossia_score::build_playback(&index, &layout, &midi, ContentHash::of(source.as_bytes()))
            .unwrap();
    assert!(source.contains("]"), "{source}");
    assert!(
        render
            .diagnostics
            .iter()
            .all(|d| !d.message.contains("beam")),
        "{:?}",
        render.diagnostics
    );
    for pitch in [60, 62, 64] {
        assert!(
            playback
                .groups
                .iter()
                .any(|group| group.pitches.contains(&pitch)
                    && !group.element_ids.is_empty()
                    && group.start_seconds.is_some()),
            "{:#?}",
            playback.groups
        );
    }
    assert_eq!(
        playback
            .notes
            .iter()
            .map(|note| note.pitch)
            .collect::<Vec<_>>(),
        [60, 62, 64]
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_ossia_converter_cross_staff_slurs_preserve_playback_and_location() {
    let xml = include_str!("../../../tests/fixtures/musicxml-cross-staff-slurs.musicxml");
    assert_cross_voice_slurs(xml);

    // The last slur ends on the second pitch of the chord, rather than its first.
    let chord_endpoint = xml.replace(
        "<step>G</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type><staff>1</staff><notations><slur type=\"stop\" number=\"3\"/></notations></note>\n      <note><chord/><pitch><step>B</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type><staff>1</staff></note>",
        "<step>G</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type><staff>1</staff></note>\n      <note><chord/><pitch><step>B</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type><staff>1</staff><notations><slur type=\"stop\" number=\"3\"/></notations></note>",
    );
    assert_ne!(chord_endpoint, xml);
    let source = ossia_musicxml2ly::convert(&chord_endpoint, Default::default()).unwrap();
    assert!(source.lines().any(|line| line.contains("Note_performer")
        && line.contains("b'1*")
        && line.contains("\\=3 )")));
    assert_cross_voice_slurs(&chord_endpoint);

    // The same voice can also move to the other staff.
    let same_voice = xml.replace("<voice>2</voice>", "<voice>1</voice>");
    assert_cross_voice_slurs(&same_voice);
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_ossia_converter_same_staff_cross_voice_slurs_preserve_playback_and_location() {
    let xml = include_str!("../../../tests/fixtures/musicxml-cross-staff-slurs.musicxml")
        .replace("<staves>2</staves>", "<staves>1</staves>")
        .replace("<clef number=\"2\"><sign>F</sign><line>4</line></clef>", "")
        .replace("<staff>2</staff>", "<staff>1</staff>");
    assert_cross_voice_slurs(&xml);
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_ossia_converter_grace_cross_voice_slurs_preserve_playback_and_location() {
    let xml =
        include_str!("../../ossia-musicxml2ly/tests/fixtures/cross-voice-grace-slurs.musicxml");
    assert_cross_voice_slurs_with_expectations(xml, 1, None, 2);
    let same_staff = xml
        .replace("<staves>2</staves>", "<staves>1</staves>")
        .replace("<clef number=\"2\"><sign>F</sign><line>4</line></clef>", "")
        .replace("<staff>2</staff>", "<staff>1</staff>");
    assert_cross_voice_slurs_with_expectations(&same_staff, 1, None, 2);
    let same_voice = xml.replace("<voice>2</voice>", "<voice>1</voice>");
    assert_cross_voice_slurs_with_expectations(&same_voice, 1, None, 2);
    let unslashed = xml.replace("<grace slash=\"yes\"/>", "<grace slash=\"no\"/>");
    assert_cross_voice_slurs_with_expectations(&unslashed, 1, None, 2);

    // A grace-note start and its principal-note end can share a main beat.
    let same_beat = xml.replace(
        "<step>G</step><octave>3</octave></pitch><duration>2</duration><voice>2</voice><type>quarter</type><staff>2</staff></note>",
        "<step>G</step><octave>3</octave></pitch><duration>2</duration><voice>2</voice><type>quarter</type><staff>2</staff><notations><slur type=\"stop\" number=\"1\"/></notations></note>",
    ).replace(
        "<step>A</step><octave>3</octave></pitch><duration>2</duration><voice>2</voice><type>quarter</type><staff>2</staff><notations><slur type=\"stop\" number=\"1\"/></notations></note>",
        "<step>A</step><octave>3</octave></pitch><duration>2</duration><voice>2</voice><type>quarter</type><staff>2</staff></note>",
    );
    assert_ne!(same_beat, xml);
    assert_cross_voice_slurs_with_expectations(&same_beat, 1, None, 2);

    // Both ends may be grace notes on different beats.
    let both_grace = xml
        .replace(
            "<slur type=\"start\" number=\"1\"/>",
            "<slur type=\"start\" number=\"1\"/><slur type=\"start\" number=\"2\"/>",
        )
        .replace(
            "<staff>1</staff><notations><slur type=\"start\" number=\"2\"/></notations></note>",
            "<staff>1</staff></note>",
        );
    assert_ne!(both_grace, xml);
    assert_cross_voice_slurs_with_expectations(&both_grace, 1, None, 2);

    // Preserve the position of an endpoint within a run of grace notes.
    let multi_grace = xml.replace(
        "<note><grace slash=\"yes\"/><pitch><step>D</step>",
        "<note><grace slash=\"yes\"/><pitch><step>F</step><octave>4</octave></pitch><voice>1</voice><type>16th</type><staff>1</staff></note>\n      <note><grace slash=\"yes\"/><pitch><step>D</step>",
    ).replace(
        "<note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><voice>1</voice>",
        "<note><grace slash=\"yes\"/><pitch><step>G</step><octave>4</octave></pitch><voice>1</voice><type>16th</type><staff>1</staff></note>\n      <note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><voice>1</voice>",
    ).replace(
        "<note><grace slash=\"yes\"/><pitch><step>B</step>",
        "<note><grace slash=\"yes\"/><pitch><step>A</step><octave>3</octave></pitch><voice>2</voice><type>16th</type><staff>2</staff></note>\n      <note><grace slash=\"yes\"/><pitch><step>B</step>",
    );
    assert_ne!(multi_grace, xml);
    let source = ossia_musicxml2ly::convert(&multi_grace, Default::default()).unwrap();
    assert!(source.lines().any(
        |line| line.contains("Note_performer") && line.contains("\\grace { s16 d'8\\=1 ( s16")
    ));
    assert!(source
        .lines()
        .any(|line| line.contains("Note_performer") && line.contains("\\grace { s16 b8\\=2 )")));
    assert_cross_voice_slurs_with_expectations(&multi_grace, 1, None, 2);

    // Two grace endpoints may share a main beat but occupy different grace moments.
    let same_beat_graces = xml.replace(
        "<note><grace slash=\"yes\"/><pitch><step>D</step>",
        "<note><grace slash=\"yes\"/><pitch><step>F</step><octave>4</octave></pitch><voice>1</voice><type>16th</type><staff>1</staff><notations><slur type=\"start\" number=\"2\"/></notations></note>\n      <note><grace slash=\"yes\"/><pitch><step>D</step>",
    ).replace(
        "<staff>1</staff><notations><slur type=\"start\" number=\"2\"/></notations></note>\n      <note><pitch><step>F</step>",
        "<staff>1</staff></note>\n      <note><pitch><step>F</step>",
    ).replace(
        "<note><grace slash=\"yes\"/><pitch><step>B</step><octave>3</octave></pitch><voice>2</voice><type>eighth</type><staff>2</staff><notations><slur type=\"stop\" number=\"2\"/></notations></note>",
        "",
    ).replace(
        "<note><pitch><step>G</step><octave>3</octave>",
        "<note><grace slash=\"yes\"/><pitch><step>B</step><octave>3</octave></pitch><voice>2</voice><type>eighth</type><staff>2</staff><notations><slur type=\"stop\" number=\"2\"/></notations></note>\n      <note><pitch><step>G</step><octave>3</octave>",
    );
    assert_ne!(same_beat_graces, xml);
    assert_cross_voice_slurs_with_expectations(&same_beat_graces, 1, None, 2);

    // MusicXML can list the lower voice before the upper voice.
    let voices_start = same_beat_graces.find("      <note>").unwrap();
    let backup = same_beat_graces
        .find("      <backup><duration>8</duration></backup>")
        .unwrap();
    let voices_end = same_beat_graces.find("    </measure>").unwrap();
    let before = &same_beat_graces[..voices_start];
    let upper = &same_beat_graces[voices_start..backup];
    let lower_start = backup + "      <backup><duration>8</duration></backup>".len();
    let lower = &same_beat_graces[lower_start..voices_end];
    let after = &same_beat_graces[voices_end..];
    let reversed =
        format!("{before}{lower}      <backup><duration>8</duration></backup>\n{upper}{after}");
    assert_cross_voice_slurs_with_expectations(&reversed, 1, None, 2);
}

fn assert_cross_voice_slurs(xml: &str) {
    assert_cross_voice_slurs_with_expectations(xml, 2, Some(12), 4);
}

fn assert_cross_voice_slurs_with_expectations(
    xml: &str,
    measures: u32,
    expected_notes: Option<usize>,
    expected_slur_pieces: usize,
) {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::new(Duration::from_secs(180));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let no_slurs = regex::Regex::new(r#"<slur type="(?:start|stop)" number="[123]"/>"#)
        .unwrap()
        .replace_all(xml, "");
    let mut results = Vec::new();
    let slur_start = regex::Regex::new(r"\\=\d+\s*(\()").unwrap();
    let slur_anchor =
        regex::Regex::new(r#"<a data-ossia-kind="Slur"[^>]*data-ossia-id="([^"]+)"[^>]*>"#)
            .unwrap();
    for (name, input) in [("slurs", xml), ("plain", no_slurs.as_ref())] {
        let source = ossia_musicxml2ly::convert(input, Default::default()).unwrap();
        let index = ossia_score::build_index(&source);
        assert_eq!(index.measure_count(), Ok(measures), "{index:#?}");
        let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
        let assets = work.path().join(name);
        let render = engine
            .compile(
                &snapshot,
                &CompileOptions {
                    formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                    point_and_click: true,
                },
                &assets,
                &context,
            )
            .unwrap();
        assert!(
            render.format_errors.is_empty(),
            "{:?}",
            render.format_errors
        );
        let pages: Vec<_> = render
            .pages
            .iter()
            .map(|page| {
                (
                    page.page,
                    fs::read_to_string(assets.join(&page.artifact.path)).unwrap(),
                )
            })
            .collect();
        if name == "slurs" {
            let mut line_start = 0;
            let mut found = 0;
            for line in source.split_inclusive('\n') {
                if line.contains("Note_performer") {
                    for capture in slur_start.captures_iter(line) {
                        let start = line_start + capture.get(0).unwrap().start();
                        let anchor = regex::Regex::new(&format!(
                            r#"<a data-ossia-kind="Slur"[^>]*data-ossia-source="{}:{}""#,
                            start,
                            start + 1,
                        ))
                        .unwrap();
                        assert!(
                            pages.iter().any(|(_, svg)| anchor.is_match(svg)),
                            "no SVG slur for auxiliary endpoint at byte {start}, anchors: {:?}",
                            pages
                                .iter()
                                .flat_map(|(_, svg)| svg.lines())
                                .filter(|line| line.contains("data-ossia-kind=\"Slur\"")
                                    && !line.contains("data-ossia-hit"))
                                .collect::<Vec<_>>()
                        );
                        found += 1;
                    }
                }
                line_start += line.len();
            }
            assert!(
                found >= expected_slur_pieces.min(2),
                "missing auxiliary slurs"
            );
        }
        let midi = ossia_score::parse_midi(
            &fs::read(assets.join(render.midi.as_ref().unwrap().path.clone())).unwrap(),
        )
        .unwrap();
        let layout = ossia_score::build_layout(
            &index,
            &pages
                .iter()
                .map(|(page, svg)| ossia_score::SvgPage { page: *page, svg })
                .collect::<Vec<_>>(),
        )
        .unwrap();
        let playback =
            ossia_score::build_playback(&index, &layout, &midi, ContentHash::of(source.as_bytes()))
                .unwrap();
        let notes = playback
            .notes
            .iter()
            .map(|note| {
                (
                    note.pitch,
                    note.start_seconds.to_bits(),
                    note.duration_seconds.to_bits(),
                )
            })
            .collect::<Vec<_>>();
        let mut groups = playback
            .groups
            .iter()
            .map(|group| {
                (
                    group.pitches.clone(),
                    group.staff_index,
                    group.start_seconds.map(f64::to_bits),
                    group.duration_seconds.map(f64::to_bits),
                    group.element_ids.len(),
                )
            })
            .collect::<Vec<_>>();
        groups.sort();
        let slur_warnings: Vec<_> = render
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.message.contains("slur"))
            .map(|diagnostic| diagnostic.message.clone())
            .collect();
        let slur_pieces = pages
            .iter()
            .map(|(_, svg)| {
                slur_anchor
                    .captures_iter(svg)
                    .map(|capture| capture[1].to_string())
                    .collect::<std::collections::HashSet<_>>()
                    .len()
            })
            .sum::<usize>();
        results.push((notes, groups, slur_warnings, slur_pieces));
    }
    if let Some(expected_notes) = expected_notes {
        assert_eq!(results[0].0.len(), expected_notes);
    }
    assert!(!results[0].0.is_empty());
    assert_eq!(results[0].0, results[1].0, "cross-staff slurs changed MIDI");
    assert_eq!(
        results[0].1, results[1].1,
        "cross-staff slurs changed note locations"
    );
    assert!(results[0].2.is_empty(), "{:?}", results[0].2);
    assert!(
        results[0].3 >= expected_slur_pieces,
        "expected at least {expected_slur_pieces} slur pieces; found {}",
        results[0].3
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_fifteen_instrument_channels_remain_playable() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::new(Duration::from_secs(180));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let voices: String = (0..15).map(|i| {
        let instrument = if i % 2 == 0 { "flute" } else { "violin" };
        format!("\\new Staff \\with {{ midiInstrument = \"{instrument}\" }} \\new Voice {{ c'1 }}\n")
    }).collect();
    let source = format!("\\version \"2.26.0\"\n\\score {{ <<\n{voices}\n>> \\layout {{ }} \\midi {{ \\context {{ \\Staff \\remove \"Staff_performer\" }} \\context {{ \\Voice \\consists \"Staff_performer\" }} }} }}");
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.into_bytes()).unwrap();
    let result = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Midi],
                point_and_click: true,
            },
            &work.path().join("assets"),
            &context,
        )
        .unwrap();
    assert!(result.midi.is_some(), "{:?}", result.format_errors);
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_polyphonic_pedal_remains_playable() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::new(Duration::from_secs(180));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let source = r#"\version "2.26.0" \score { \new Staff << \new Voice { c'1\sustainOn c'1\sustainOff } \new Voice { r2 c'4 r4 R1 } >> }"#;
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let assets = work.path().join("assets");
    let result = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Midi],
                point_and_click: true,
            },
            &assets,
            &context,
        )
        .unwrap();
    let artifact = result
        .midi
        .unwrap_or_else(|| panic!("MIDI should be available: {:?}", result.format_errors));
    let midi = ossia_score::parse_midi(&fs::read(assets.join(artifact.path)).unwrap()).unwrap();
    assert!(midi.sustain.iter().any(|event| event.down));
    assert!(midi.sustain.iter().any(|event| !event.down));
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_shared_midi_channel_allows_global_instrument_change() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::new(Duration::from_secs(180));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let source = r#"\version "2.26.0"
\score {
\new Staff <<
  \context Voice = "a" { \set Voice.midiInstrument = "acoustic grand" c'4 r4 c'4 }
  \context Voice = "b" { r4 \set Voice.midiInstrument = "violin" e'4 r4 }
>>
\midi {
  \context { \Staff \remove "Staff_performer" }
  \context { \Voice \consists "Staff_performer" }
  \context { \Score midiChannelMapping = #(string->symbol "voice") }
}
}"#;
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let assets = work.path().join("assets");
    let result = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Midi],
                point_and_click: true,
            },
            &assets,
            &context,
        )
        .unwrap();
    let artifact = result
        .midi
        .unwrap_or_else(|| panic!("MIDI should be available: {:?}", result.format_errors));
    let midi = ossia_score::parse_midi(&fs::read(assets.join(artifact.path)).unwrap()).unwrap();
    let notes: Vec<_> = midi
        .tracks
        .iter()
        .flat_map(|track| &track.notes)
        .filter(|note| note.note == 60)
        .collect();
    assert_eq!(notes.len(), 2);
    assert_eq!(
        ossia_score::midi_program_at(&midi, notes[0].channel, notes[0].time),
        Some(0)
    );
    assert_eq!(
        ossia_score::midi_program_at(&midi, notes[1].channel, notes[1].time),
        Some(40)
    );
}
