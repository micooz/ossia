use super::*;

#[test]
fn output_groups_require_contiguous_numeric_pages_and_unique_exports() {
    let dir = tempfile::tempdir().unwrap();
    for n in [10, 3, 1, 7, 4, 8, 2, 5, 9, 6] {
        fs::write(dir.path().join(format!("score-{n}.svg")), "<svg/>").unwrap();
    }
    assert_eq!(
        collect(dir.path(), RenderFormat::Svg)
            .unwrap()
            .iter()
            .map(|x| x.0)
            .collect::<Vec<_>>(),
        (1..=10).collect::<Vec<_>>()
    );
    fs::remove_file(dir.path().join("score-5.svg")).unwrap();
    assert!(collect(dir.path(), RenderFormat::Svg).is_err());
    fs::write(dir.path().join("score.pdf"), "%PDF-1.4").unwrap();
    fs::write(dir.path().join("score-other.pdf"), "%PDF-1.4").unwrap();
    assert!(collect(dir.path(), RenderFormat::Pdf).is_err());
    fs::write(dir.path().join("another.svg"), "<svg/>").unwrap();
    assert!(collect(dir.path(), RenderFormat::Svg).is_err());
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn svg_preserves_notehead_shapes_and_sizes_with_and_without_anchors() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let source = br#"\version "2.26.0"
{
  \once \override NoteHead.output-attributes = #'((id . "regular"))
  c'4
  \tiny
  \once \override NoteHead.output-attributes = #'((id . "small"))
  c'4
  \normalsize
  \once \override NoteHead.output-attributes = #'((id . "restored"))
  c'4 r4 |
  \once \override NoteHead.output-attributes = #'((id . "whole"))
  c'1
}
"#;
    let assets = work.path().join("assets");
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.to_vec()).unwrap();
    for point_and_click in [false, true] {
        let render = engine
            .compile(
                &snapshot,
                &CompileOptions {
                    point_and_click,
                    ..Default::default()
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
        assert_eq!(render.pages.len(), 1);
        let svg = fs::read_to_string(assets.join(&render.pages[0].artifact.path)).unwrap();
        let doc = roxmltree::Document::parse(&svg).unwrap();
        let glyph = |id: &str| {
            let head = doc
                .descendants()
                .find(|n| n.attribute("id") == Some(id))
                .unwrap();
            let path = head.descendants().find(|n| n.has_tag_name("path")).unwrap();
            (
                path.attribute("d").unwrap(),
                path.attribute("transform").unwrap(),
            )
        };
        let regular = glyph("regular");
        assert_eq!(regular, glyph("restored"));
        assert_ne!(regular.1, glyph("small").1);
        assert_ne!(regular.0, glyph("whole").0);
    }
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn midi_finishes_while_svg_is_locked_and_cancellation_releases_the_job() {
    use std::time::{Duration, Instant};
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let snapshot = SourceSnapshot::new(
        DocumentId::new(),
        br#"\version "2.26.0"
\score { { c'1 } \layout {} }"#
            .to_vec(),
    )
    .unwrap();
    let assets = work.path().join("assets");
    let cache = Cache::new(&assets).unwrap();
    let key = |format| {
        Cache::key(
            snapshot.source_hash(),
            engine.build_id(),
            &render_options_hash(true),
            format,
        )
    };
    let _lock = cache.lock(&key(RenderFormat::Svg), &context).unwrap();
    let midi = assets
        .join("renders")
        .join(format!("{}.json", key(RenderFormat::Midi)));
    let options = CompileOptions {
        formats: vec![RenderFormat::Midi, RenderFormat::Svg, RenderFormat::Midi],
        point_and_click: true,
    };
    std::thread::scope(|scope| {
        let job = scope.spawn(|| engine.compile(&snapshot, &options, &assets, &context));
        let deadline = Instant::now() + Duration::from_secs(6);
        while !midi.exists() && !job.is_finished() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        context.cancellation.cancel();
        assert_eq!(job.join().unwrap().unwrap_err().code, ErrorCode::Cancelled);
        assert!(midi.exists(), "MIDI was blocked by the SVG cache lock");
    });
    // A cached MIDI pass must not turn an expired SVG wait into partial success.
    let deadline = RunContext::new(Duration::from_millis(100));
    let error = engine
        .compile(&snapshot, &options, &assets, &deadline)
        .unwrap_err();
    assert_eq!(error.detail.unwrap()["reason"], "timeout");
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn svg_survives_unsupported_midi_on_cold_and_cached_passes() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    // An implicit score is printable but cannot be unambiguously derived for MIDI.
    let snapshot = SourceSnapshot::new(
        DocumentId::new(),
        br#"\version "2.26.0"
{ c'1 }"#
            .to_vec(),
    )
    .unwrap();
    let options = CompileOptions {
        formats: vec![RenderFormat::Midi, RenderFormat::Svg, RenderFormat::Midi],
        point_and_click: true,
    };
    let assets = work.path().join("assets");
    let render = || {
        engine
            .compile(&snapshot, &options, &assets, &context)
            .unwrap()
    };
    let cold = render();
    assert_eq!(cold.pages.len(), 1);
    assert!(cold.midi.is_none());
    assert_eq!(cold.format_errors.len(), 1);
    assert_eq!(cold.format_errors[0].format, RenderFormat::Midi);
    assert_eq!(
        cold.format_errors[0].error.code,
        ErrorCode::UnsupportedSource
    );
    assert_eq!(render(), cold);
}

#[path = "compile/lead_in.rs"]
mod lead_in_cases;

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn sustained_voice_does_not_force_dense_parallel_music_off_the_paper() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let source = format!(
        r#"\version "2.27.6"
\score {{
  <<
    \new Staff {{ {} }}
    \new Staff {{ r1*12 }}
  >>
  \layout {{}}
}}
"#,
        "c'8 d' e' f' g' a' b' c'' | ".repeat(12)
    );
    let assets = work.path().join("assets");
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.into_bytes()).unwrap();
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg, RenderFormat::Pdf],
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
    assert!(render.pdf.is_some());
    assert!(!render.pages.is_empty());
    for page in render.pages {
        let svg = fs::read_to_string(assets.join(page.artifact.path)).unwrap();
        assert!(svg.contains("width=\"210.00mm\""), "{}", &svg[..180]);
    }
}

#[test]
fn reflow_accepts_only_complete_exact_moments_and_deduplicates_staves() {
    let malformed = "ossia-overfull 1/0 3\nossia-overfull 0 1)\nossia-overfull #f 2";
    assert!(reflow_layout(malformed).is_none());
    let log = "ossia-overfull 0 3/4\r\nossia-overfull 0 3/4\nossia-overfull 5/8 8";
    let layout = reflow_layout(log).unwrap();
    assert!(layout.starts_with("#(define ossia-overfull '((0 . 3/4)(5/8 . 8)))"));
}
