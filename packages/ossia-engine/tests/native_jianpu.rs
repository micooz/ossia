use ossia_engine::{
    CompileOptions, DocumentId, Engine, ErrorCode, RenderFormat, RunContext, SourceSnapshot,
};
use ossia_score::{
    build_index, build_layout, build_playback, parse_midi, LocationCapability, SvgPage,
};
use std::{fs, path::PathBuf, time::Duration};

const PRELUDE: &str = include_str!("../../../tests/fixtures/jianpu/piano-prelude.ly");
const MARKER: &str = "% ossia:notation=jianpu\n";

#[test]
#[ignore = "requires native LilyPond and OSSIA_TEST_LILYPOND_ROOT"]
fn jianpu_draws_each_underline_once() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::new(Duration::from_secs(60));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let assets = work.path().join("artifacts");

    for (name, music, expected) in [
        (
            "mixed and separate groups",
            r"\new Staff { \autoBeamOff c'8[ d'16 e'] f'16[ g' a' b'] c''4 d''8.[ e''16] }",
            (5, 1, 0),
        ),
        (
            "automatic groups and noBeam",
            r"\new Staff { \time 2/4 \set Timing.beamExceptions = #'()
                \set Timing.beatStructure = 1,1 c'8 d' e' f' | c'8 d' e'\noBeam f' }",
            (3, 2, 0),
        ),
        (
            "secondary beam subdivisions",
            r"\new Staff { c'16[ d' \set stemLeftBeamCount = 1 e' f'] g'2. }",
            (3, 0, 0),
        ),
        (
            "explicit and isolated rests",
            r"\new Staff { c'8[ r8 e' f'] g'8 r8 a'8 r8 }",
            (1, 4, 0),
        ),
        (
            "chord, tuplet and grace groups",
            r"\new Staff { \time 2/4 \grace { a'16[ b'] }
                \tuplet 3/2 { <c' e'>8[ d' e'] } f'4 }",
            (1, 1, 2),
        ),
        (
            "independent voices",
            r"\new Staff << { c'8[ d'] e'4 f'2 } \\ { a8 b4 c'8[ b] a4. } >>",
            (2, 1, 0),
        ),
        (
            "staff changes",
            r#"\new PianoStaff <<
                \new Staff = "up" \new Voice { \time 2/4 c'8[ d' \change Staff = "down" e' f'] }
                \new Staff = "down" { s2 }
            >>"#,
            (2, 0, 0),
        ),
        (
            "forced system break",
            r"\new Staff { \override Beam.breakable = ##t \time 2/8 c'8[ d' | \break e' f'] }",
            (2, 0, 0),
        ),
        (
            "system break leaving single notes",
            r"\new Staff { \override Beam.breakable = ##t \time 1/8 c'8[ | \break d'] }",
            (0, 2, 0),
        ),
    ] {
        let source =
            format!("{MARKER}\\version \"2.26.0\"\n\\score {{ {music} \\layout {{ }} }}\n");
        let snapshot = SourceSnapshot::new(DocumentId::new(), source.into_bytes()).unwrap();
        let score = engine
            .compile(
                &snapshot,
                &CompileOptions {
                    formats: vec![RenderFormat::Svg],
                    point_and_click: true,
                },
                &assets,
                &context,
            )
            .unwrap();
        assert!(
            score.format_errors.is_empty(),
            "{name}: {:?}",
            score.format_errors
        );

        let mut joined = 0;
        let mut single = 0;
        let mut grace_joined = 0;
        for page in score.pages {
            let svg = fs::read_to_string(assets.join(page.artifact.path)).unwrap();
            let tree = roxmltree::Document::parse(&svg).unwrap();
            for line in tree.descendants().filter(|node| node.has_tag_name("line")) {
                if line.attribute("y1") != line.attribute("y2") {
                    continue;
                }
                let coordinate = |axis| line.attribute(axis).unwrap().parse::<f64>().unwrap();
                let length = (coordinate("x2") - coordinate("x1")).abs();
                match line.attribute("stroke-width") {
                    Some("0.1100") if length > 1.2 => joined += 1,
                    Some("0.1100") => single += 1,
                    Some("0.0715") if length > 0.7 => grace_joined += 1,
                    _ => {}
                }
            }
        }
        assert_eq!((joined, single, grace_joined), expected, "{name}");
    }
}

#[test]
#[ignore = "requires native LilyPond and OSSIA_TEST_LILYPOND_ROOT"]
fn prelude_jianpu_preserves_midi_and_maps_all_measures() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::new(Duration::from_secs(60));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let assets = work.path().join("artifacts");
    let snapshot =
        SourceSnapshot::new(DocumentId::new(), format!("{MARKER}{PRELUDE}").into_bytes()).unwrap();
    let original = SourceSnapshot::new(DocumentId::new(), PRELUDE.as_bytes().to_vec()).unwrap();
    let compile = |snapshot, formats| {
        engine
            .compile(
                snapshot,
                &CompileOptions {
                    formats,
                    point_and_click: true,
                },
                &assets,
                &context,
            )
            .unwrap()
    };
    let jianpu = compile(
        &snapshot,
        vec![RenderFormat::Svg, RenderFormat::Pdf, RenderFormat::Midi],
    );
    assert!(
        jianpu.format_errors.is_empty(),
        "{:?}",
        jianpu.format_errors
    );
    assert!(jianpu
        .diagnostics
        .iter()
        .all(|diagnostic| !diagnostic.message.contains("cyclic dependency")));
    assert!(jianpu.pdf.is_some());
    let staff = compile(&original, vec![RenderFormat::Midi]);
    let jianpu_midi = fs::read(assets.join(jianpu.midi.unwrap().path)).unwrap();
    assert_eq!(
        jianpu_midi,
        fs::read(assets.join(staff.midi.unwrap().path)).unwrap()
    );

    let pages = jianpu
        .pages
        .iter()
        .map(|p| {
            let svg = fs::read_to_string(assets.join(&p.artifact.path)).unwrap();
            assert!(svg.contains("data-ossia-kind=\"JianpuStaff\""));
            (p.page, svg)
        })
        .collect::<Vec<_>>();
    let index = build_index(snapshot.source());
    let layout = build_layout(
        &index,
        &pages
            .iter()
            .map(|(page, svg)| SvgPage { page: *page, svg })
            .collect::<Vec<_>>(),
    )
    .unwrap();
    assert_eq!(
        layout.capability,
        LocationCapability::Measure,
        "{:?}; {:?}",
        layout.reason,
        layout
            .pages
            .iter()
            .map(|p| (&p.reason, p.systems.len()))
            .collect::<Vec<_>>()
    );
    let measures = layout
        .columns
        .iter()
        .filter_map(|c| c.measure_start.zip(c.measure_end))
        .flat_map(|(start, end)| start..=end)
        .collect::<Vec<_>>();
    assert_eq!(measures, (1..=35).collect::<Vec<_>>());

    let midi = parse_midi(&jianpu_midi).unwrap();
    let playback = build_playback(&index, &layout, &midi, snapshot.source_hash().clone()).unwrap();
    assert!(playback.systems.iter().any(|system| system.page == 2));
    let first_page = &layout.pages[0];
    let bass = first_page
        .objects
        .iter()
        .find(|object| {
            object.staff_index == Some(1)
                && object.note.as_ref().is_some_and(|note| note.numerator == 0)
        })
        .unwrap();
    let upper_voice_rest = first_page
        .objects
        .iter()
        .find(|object| {
            object.kind == "Rest"
                && object.staff_index == Some(1)
                && object.timing.is_some_and(|timing| timing.numerator == 0)
        })
        .unwrap();
    let center_x = |bbox: ossia_score::BBox| (bbox.x0 + bbox.x1) / 2.;
    assert!((center_x(bass.bbox) - center_x(upper_voice_rest.bbox)).abs() < 0.1);
    assert!(bass.bbox.y0 > upper_voice_rest.bbox.y1);
    let final_page = layout.pages.last().unwrap();
    assert!(final_page
        .objects
        .iter()
        .any(|object| object.kind == "Arpeggio"));
    assert!(playback
        .groups
        .iter()
        .any(|group| !group.element_ids.is_empty() && group.pitches.contains(&60)));
    assert!(playback
        .notes
        .iter()
        .all(|note| playback.groups.iter().any(|group| {
            group.part_id.as_ref() == Some(&note.part_id)
                && group.start_seconds.is_some_and(|start| {
                    if let Some(anchor) = &note.ornament_anchor {
                        group.element_ids.contains(anchor) && start <= note.start_seconds + 0.001
                    } else {
                        group.pitches.contains(&note.pitch)
                            && (start - note.start_seconds).abs() < 0.001
                    }
                })
        })));
}

#[test]
#[ignore = "requires native LilyPond and OSSIA_TEST_LILYPOND_ROOT"]
fn jianpu_keys_and_unsupported_features_use_source_positions() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::new(Duration::from_secs(60));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let assets = work.path().join("artifacts");
    let compile = |music: &str| {
        let source = format!("\u{feff}{MARKER}\\version \"2.26.0\"\n\\score {{ \\new Staff {{ {music} }} \\layout {{ }} }}\n");
        let snapshot = SourceSnapshot::new(DocumentId::new(), source.into_bytes()).unwrap();
        engine
            .compile(
                &snapshot,
                &CompileOptions {
                    formats: vec![RenderFormat::Svg],
                    point_and_click: true,
                },
                &assets,
                &context,
            )
            .unwrap()
    };
    for (key, music, label) in [
        (
            "g \\major",
            "g'8 fis' f' e' d'4 d''4 | <g' b' d''>1",
            "1 = G",
        ),
        (
            "a \\minor",
            "a'8 gis' g' f' e'4 e''4 | <a' c'' e''>1",
            "6 = A",
        ),
    ] {
        let score = compile(&format!("\\key {key} \\time 4/4 {music}"));
        assert!(score.format_errors.is_empty(), "{:?}", score.format_errors);
        assert!(score
            .diagnostics
            .iter()
            .all(|diagnostic| !diagnostic.message.contains("stray UTF-8 BOM")));
        let svg = fs::read_to_string(assets.join(&score.pages[0].artifact.path)).unwrap();
        assert!(svg.contains(&format!("<tspan>{label}</tspan>")));
        assert_eq!(svg.matches("<tspan>–</tspan>").count(), 3);
    }
    let dotted = compile("c'4. r4. d'4 | e'2. r4 |");
    assert!(
        dotted.format_errors.is_empty(),
        "{:?}",
        dotted.format_errors
    );
    let svg = fs::read_to_string(assets.join(&dotted.pages[0].artifact.path)).unwrap();
    assert_eq!(svg.matches("<tspan>–</tspan>").count(), 2);
    assert_eq!(svg.matches("<tspan>0</tspan>").count(), 2);

    let rhythm = compile(
        r"\time 4/4
        \tuplet 3/2 { c'2 d'4 } \times 4/5 { f'8 g' a' b' c'' } |
        \grace { d'16 f' } g'4 \appoggiatura a'16 b'4
        \acciaccatura g'16 f'4 \afterGrace d'4 { c'16 } |",
    );
    assert!(
        rhythm.format_errors.is_empty(),
        "{:?}",
        rhythm.format_errors
    );
    let svg = fs::read_to_string(assets.join(&rhythm.pages[0].artifact.path)).unwrap();
    assert!(svg.contains("<tspan>3</tspan>"));
    assert!(svg.contains("<tspan>5:4</tspan>"));
    assert_eq!(svg.matches("<tspan>–</tspan>").count(), 1);

    for (music, feature) in [
        ("c'1 | \\key f \\major f'1", "a key change"),
        ("cih'1", "a microtonal"),
        ("\\change Staff = \"other\" c'1", "unresolved staff change"),
        ("c'8*2 d'2.", "scaled"),
        (
            "\\tuplet 3/2 { c'8 \\tuplet 3/2 { d'16 e' f' } g'8 } a'2.",
            "nested tuplets",
        ),
    ] {
        let score = compile(music);
        assert!(score.pages.is_empty(), "{feature}");
        let error = &score.format_errors[0].error;
        assert_eq!(
            error.code,
            ErrorCode::UnsupportedSource,
            "{feature}: {error:?}"
        );
        assert!(error.message.contains(feature), "{error:?}");
        let detail = error.detail.as_ref().unwrap();
        assert!(
            detail["position"]["line"] == 3
                || detail["diagnostics"].as_array().is_some_and(|items| {
                    items
                        .iter()
                        .any(|diagnostic| diagnostic["position"]["line"] == 3)
                }),
            "{error:?}"
        );
    }
}

#[test]
#[ignore = "requires native LilyPond and OSSIA_TEST_LILYPOND_ROOT"]
fn jianpu_renders_single_and_compressed_multi_measure_rests() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::new(Duration::from_secs(60));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let assets = work.path().join("artifacts");

    let compile_music = |music: &str, formats: Vec<RenderFormat>| {
        let source = format!(
            "{MARKER}\\version \"2.26.0\"\n\\score {{ {music} \\layout {{ }} \\midi {{ }} }}\n"
        );
        let snapshot = SourceSnapshot::new(DocumentId::new(), source.into_bytes()).unwrap();
        let score = engine
            .compile(
                &snapshot,
                &CompileOptions {
                    formats,
                    point_and_click: true,
                },
                &assets,
                &context,
            )
            .unwrap();
        assert!(
            score.format_errors.is_empty(),
            "{music}: {:?}",
            score.format_errors
        );
        assert!(
            score
                .diagnostics
                .iter()
                .all(|d| !d.message.contains("cyclic dependency")),
            "{music}: {:?}",
            score.diagnostics
        );
        (snapshot, score)
    };

    // Single-measure full-bar rests expand beat-by-beat with 0s matching the meter.
    for (name, music, expected_zeros, expected_underlines) in [
        (
            "4/4 single bar",
            r"\new Staff { \time 4/4 R1 | c'1 | }",
            4,
            0,
        ),
        (
            "3/4 single bar",
            r"\new Staff { \time 3/4 R2. | c'2. | }",
            3,
            0,
        ),
        (
            "2/4 single bar",
            r"\new Staff { \time 2/4 R2 | c'2 | }",
            2,
            0,
        ),
        (
            "3/8 single bar",
            r"\new Staff { \time 3/8 R4. | c'4. | }",
            3,
            3,
        ),
        (
            "6/8 single bar",
            r"\new Staff { \time 6/8 R8*6 | c'2. | }",
            6,
            6,
        ),
        (
            "2/2 single bar",
            r"\new Staff { \time 2/2 R1 | c'1 | }",
            4,
            0,
        ),
        (
            "uncompressed R1*2",
            r"\new Staff { \time 4/4 R1*2 | c'1 | }",
            8,
            0,
        ),
    ] {
        let (_, score) = compile_music(music, vec![RenderFormat::Svg]);
        let svg = fs::read_to_string(assets.join(&score.pages[0].artifact.path)).unwrap();
        assert_eq!(
            svg.matches("<tspan>0</tspan>").count(),
            expected_zeros,
            "{name}"
        );
        let tree = roxmltree::Document::parse(&svg).unwrap();
        let underlines = tree
            .descendants()
            .filter(|node| {
                node.has_tag_name("line")
                    && node.attribute("y1") == node.attribute("y2")
                    && node.attribute("stroke-width") == Some("0.1100")
            })
            .count();
        assert_eq!(underlines, expected_underlines, "{name}");
    }

    // Compressed multi-measure rests draw an H-bar with measure count above, preserve MIDI,
    // map compressed measure ranges, and cover every logical measure in playback spans.
    let compressed_music = r"\new Staff { \time 4/4 \compressEmptyMeasures R1*4 | \time 3/8 R4. | \time 4/4 R1*2-\fermata | c'1 | }";
    let (snapshot, compressed) = compile_music(
        compressed_music,
        vec![RenderFormat::Svg, RenderFormat::Pdf, RenderFormat::Midi],
    );
    assert!(compressed.pdf.is_some());
    let staff_source = snapshot.source().strip_prefix(MARKER).unwrap();
    let staff_snapshot =
        SourceSnapshot::new(DocumentId::new(), staff_source.as_bytes().to_vec()).unwrap();
    let staff_midi_render = engine
        .compile(
            &staff_snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Midi],
                point_and_click: true,
            },
            &assets,
            &context,
        )
        .unwrap();
    let jianpu_midi = fs::read(assets.join(compressed.midi.unwrap().path)).unwrap();
    assert_eq!(
        jianpu_midi,
        fs::read(assets.join(staff_midi_render.midi.unwrap().path)).unwrap()
    );

    let svg = fs::read_to_string(assets.join(&compressed.pages[0].artifact.path)).unwrap();
    // Only the 3/8 single-measure rest renders 3 beat zeros; compressed R1*4 and R1*2 use H-bars.
    assert_eq!(svg.matches("<tspan>0</tspan>").count(), 3);
    let index = build_index(snapshot.source());
    let layout = build_layout(&index, &[SvgPage { page: 1, svg: &svg }]).unwrap();
    assert_eq!(layout.capability, LocationCapability::Measure);
    let ranges: Vec<_> = layout
        .columns
        .iter()
        .map(|c| (c.measure_start, c.measure_end))
        .collect();
    assert_eq!(
        ranges,
        vec![
            (Some(1), Some(4)),
            (Some(5), Some(5)),
            (Some(6), Some(7)),
            (Some(8), Some(8)),
        ]
    );
    let page = &layout.pages[0];
    let mmrs: Vec<_> = page
        .objects
        .iter()
        .filter(|o| !o.hit_only && o.kind == "MultiMeasureRest")
        .collect();
    assert_eq!(mmrs.len(), 3);
    assert!(page
        .objects
        .iter()
        .any(|o| !o.hit_only && o.kind == "MultiMeasureRestScript"));

    let midi = parse_midi(&jianpu_midi).unwrap();
    let playback = build_playback(&index, &layout, &midi, snapshot.source_hash().clone()).unwrap();
    let spanned_measures: Vec<_> = playback
        .systems
        .iter()
        .map(|s| (s.measure_start, s.measure_end))
        .collect();
    assert_eq!(
        spanned_measures,
        (1..=8).map(|m| (m, m)).collect::<Vec<_>>()
    );

    // Omitting MultiMeasureRestNumber removes the number height above the H-bar.
    let (with_snap, with_num) = compile_music(
        r"\new Staff { \time 4/4 \compressMMRests R1*4 | c'1 | }",
        vec![RenderFormat::Svg],
    );
    let (without_snap, without_num) = compile_music(
        r"\new Staff { \time 4/4 \omit MultiMeasureRestNumber \compressMMRests R1*4 | c'1 | }",
        vec![RenderFormat::Svg],
    );
    let mmr_height = |snap: &SourceSnapshot, score: &ossia_engine::RenderManifest| {
        let svg = fs::read_to_string(assets.join(&score.pages[0].artifact.path)).unwrap();
        let layout = build_layout(
            &build_index(snap.source()),
            &[SvgPage { page: 1, svg: &svg }],
        )
        .unwrap();
        let mmr = layout.pages[0]
            .objects
            .iter()
            .find(|o| !o.hit_only && o.kind == "MultiMeasureRest")
            .unwrap();
        mmr.bbox.y1 - mmr.bbox.y0
    };
    let h_with = mmr_height(&with_snap, &with_num);
    let h_without = mmr_height(&without_snap, &without_num);
    assert!(
        h_with > h_without + 0.5,
        "expected measure number above H-bar: with={h_with}, without={h_without}"
    );

    // Polyphony keeps a voice's multi-measure rest in its own vertical lane below voice 1.
    let (poly_snap, poly) = compile_music(
        r"\new Staff { \time 4/4 << { c'4 d' e' f' } \\ { R1 } >> | c'1 | }",
        vec![RenderFormat::Svg],
    );
    let poly_svg = fs::read_to_string(assets.join(&poly.pages[0].artifact.path)).unwrap();
    let poly_layout = build_layout(
        &build_index(poly_snap.source()),
        &[SvgPage {
            page: 1,
            svg: &poly_svg,
        }],
    )
    .unwrap();
    let poly_page = &poly_layout.pages[0];
    let head = poly_page
        .objects
        .iter()
        .find(|o| !o.hit_only && o.kind == "NoteHead")
        .unwrap();
    let mmr = poly_page
        .objects
        .iter()
        .find(|o| !o.hit_only && o.kind == "MultiMeasureRest")
        .unwrap();
    assert!(
        mmr.bbox.y0 > head.bbox.y1,
        "voice 2 multi-measure rest should sit below voice 1: mmr={:?}, head={:?}",
        mmr.bbox,
        head.bbox
    );
    // Voice 2 single-measure rest zeros should align horizontally with voice 1's four quarter notes.
    let poly_tree = roxmltree::Document::parse(&poly_svg).unwrap();
    let translate_x = |node: roxmltree::Node<'_, '_>| -> Option<f64> {
        let mut current = Some(node);
        while let Some(el) = current {
            if let Some(tf) = el.attribute("transform") {
                if let Some(args) = tf
                    .strip_prefix("translate(")
                    .and_then(|s| s.strip_suffix(')'))
                {
                    if let Some((x, _)) = args.split_once(',') {
                        return x.trim().parse().ok();
                    }
                }
            }
            current = el.parent();
        }
        None
    };
    let mut note_xs = Vec::new();
    let mut rest_xs = Vec::new();
    for tspan in poly_tree.descendants().filter(|n| n.has_tag_name("tspan")) {
        match tspan.text() {
            Some("1" | "2" | "3" | "4") if note_xs.len() < 4 => {
                note_xs.push(translate_x(tspan).unwrap())
            }
            Some("0") => rest_xs.push(translate_x(tspan).unwrap()),
            _ => {}
        }
    }
    assert_eq!(note_xs.len(), 4);
    assert_eq!(rest_xs.len(), 4);
    for (i, (nx, rx)) in note_xs.iter().zip(rest_xs.iter()).enumerate() {
        assert!(
            (nx - rx).abs() < 0.1,
            "beat {i} rest zero should align horizontally with simultaneous note: note={nx}, rest={rx}"
        );
    }
}

#[test]
#[ignore = "requires native LilyPond and OSSIA_TEST_LILYPOND_ROOT"]
fn jianpu_centers_continuation_dashes_and_rest_zeros_vertically() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::new(Duration::from_secs(60));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let assets = work.path().join("artifacts");
    let source = format!(
        "{MARKER}\\version \"2.26.0\"\n\\score {{ \\new Staff {{ \\time 4/4 c'1 | r1 | }} \\layout {{ }} }}\n"
    );
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.into_bytes()).unwrap();
    let score = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg],
                point_and_click: true,
            },
            &assets,
            &context,
        )
        .unwrap();
    assert!(score.format_errors.is_empty(), "{:?}", score.format_errors);
    let svg = fs::read_to_string(assets.join(&score.pages[0].artifact.path)).unwrap();
    let tree = roxmltree::Document::parse(&svg).unwrap();

    let translate_y = |node: roxmltree::Node<'_, '_>| -> Option<f64> {
        let mut current = Some(node);
        while let Some(el) = current {
            if let Some(tf) = el.attribute("transform") {
                if let Some(args) = tf
                    .strip_prefix("translate(")
                    .and_then(|s| s.strip_suffix(')'))
                {
                    if let Some((_, y)) = args.split_once(',') {
                        return y.trim().parse().ok();
                    }
                }
            }
            current = el.parent();
        }
        None
    };

    let bar_y = tree
        .descendants()
        .find(|n| n.attribute("data-ossia-kind") == Some("BarLine"))
        .and_then(|bar| bar.descendants().find(|n| n.has_tag_name("rect")))
        .and_then(translate_y)
        .unwrap();

    let mut dash_ys = Vec::new();
    let mut zero_ys = Vec::new();
    for tspan in tree.descendants().filter(|n| n.has_tag_name("tspan")) {
        match tspan.text() {
            Some("–") => dash_ys.push(translate_y(tspan).unwrap()),
            Some("0") => zero_ys.push(translate_y(tspan).unwrap()),
            _ => {}
        }
    }
    assert_eq!(dash_ys.len(), 3);
    assert_eq!(zero_ys.len(), 4);
    // Centered en-dash baseline sits below the staff center (bar_y) so its stroke is centered at bar_y.
    for y in &dash_ys {
        assert!(
            *y > bar_y + 0.15,
            "prolongation dash should be vertically centered (baseline below bar_y={bar_y}): y={y}"
        );
    }
    // All four zeros of r1 must share the exact same vertical baseline.
    let first_zero = zero_ys[0];
    for y in &zero_ys[1..] {
        assert!(
            (*y - first_zero).abs() < 0.05,
            "continuation rest zero misaligned with opening rest: first={first_zero}, got={y}"
        );
    }
}

#[test]
#[ignore = "requires native LilyPond and OSSIA_TEST_LILYPOND_ROOT"]
fn jianpu_supports_diatonic_modes_and_chinese_ensemble_idioms() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::new(Duration::from_secs(60));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let assets = work.path().join("artifacts");

    for (key, notes, label, expected_digits) in [
        (
            "d \\dorian",
            "d'4 e'4 g'4 a'4",
            "2 = D",
            ["2", "3", "5", "6"],
        ),
        (
            "e \\phrygian",
            "e'4 g'4 a'4 c''4",
            "3 = E",
            ["3", "5", "6", "1"],
        ),
        (
            "g \\mixolydian",
            "g'4 a'4 c''4 d''4",
            "5 = G",
            ["5", "6", "1", "2"],
        ),
        (
            "e \\mixolydian",
            "e'4 fis'4 a'4 b'4",
            "5 = E",
            ["5", "6", "1", "2"],
        ),
    ] {
        let source = format!(
            "{MARKER}\\version \"2.26.0\"\n\\score {{ \\new Staff {{ \\key {key} \\time 4/4 {notes} }} \\layout {{ }} }}\n"
        );
        let snapshot = SourceSnapshot::new(DocumentId::new(), source.into_bytes()).unwrap();
        let score = engine
            .compile(
                &snapshot,
                &CompileOptions {
                    formats: vec![RenderFormat::Svg],
                    point_and_click: true,
                },
                &assets,
                &context,
            )
            .unwrap();
        assert!(
            score.format_errors.is_empty(),
            "{key}: {:?}",
            score.format_errors
        );
        let svg = fs::read_to_string(assets.join(&score.pages[0].artifact.path)).unwrap();
        assert!(
            svg.contains(&format!("<tspan>{label}</tspan>")),
            "{key}: missing label {label}"
        );
        for digit in expected_digits {
            assert!(
                svg.contains(&format!("<tspan>{digit}</tspan>")),
                "{key}: missing digit {digit}"
            );
        }
    }

    let ensemble = format!(
        r#"{MARKER}\version "2.26.0"
\score {{
  \new StaffGroup <<
    \new Staff \with {{ instrumentName = "竹笛" midiInstrument = "flute" }} {{
      \key g \mixolydian \time 4/4
      \grace {{ a'16 }} g'4\breathe a'8 b' c''4 d''4 |
    }}
    \new Staff \with {{ instrumentName = "古筝" midiInstrument = "orchestral harp" }} {{
      \key g \mixolydian \time 4/4
      <g' b' d''>4\arpeggio a'4:32 g'2 |
    }}
    \new Staff \with {{ instrumentName = "二胡" midiInstrument = "violin" }} {{
      \key g \mixolydian \time 4/4
      d'4\downbow\glissando e'4\upbow g'2 |
    }}
  >>
  \layout {{ }}
  \midi {{ }}
}}
"#
    );
    let snapshot = SourceSnapshot::new(DocumentId::new(), ensemble.into_bytes()).unwrap();
    let score = engine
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
        score.format_errors.is_empty(),
        "ensemble errors: {:?}",
        score.format_errors
    );
    assert_eq!(score.pages.len(), 1);
    assert!(score.midi.is_some());
    let svg = fs::read_to_string(assets.join(&score.pages[0].artifact.path)).unwrap();
    for name in ["竹笛", "古筝", "二胡"] {
        assert!(svg.contains(name), "missing instrument label {name}");
    }
    assert!(svg.contains("<tspan>5 = G</tspan>"));
}
