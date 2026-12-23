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
#[ignore = "requires native LilyPond 2.26.0"]
fn svg_glyph_cache_distinguishes_fonts_sizes_and_names() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let source = br#"\version "2.26.0"
#(let* ((lookup (module-ref (resolve-module '(lily output-svg)) 'cache-font))
        (font (ly:find-file "emmentaler-20.svg"))
        (head (lookup font 1 "noteheads.s2")))
   (unless (and (eq? head (lookup font 1 "noteheads.s2"))
                (not (equal? head (lookup font 2 "noteheads.s2")))
                (not (equal? head (lookup font 1 "noteheads.s0")))
                (not (equal? head (lookup (ly:find-file "emmentaler-11.svg") 1 "noteheads.s2"))))
     (ly:error "incorrect SVG glyph reuse")))
{ c'4 c' \tiny c' c' }
"#;
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.to_vec()).unwrap();
    for point_and_click in [false, true] {
        let render = engine
            .compile(
                &snapshot,
                &CompileOptions {
                    point_and_click,
                    ..Default::default()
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
        assert_eq!(render.pages.len(), 1);
    }
}
