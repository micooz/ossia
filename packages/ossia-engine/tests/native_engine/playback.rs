use super::*;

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
            &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../resources/audio"),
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
