use ossia_engine::*;
use ossia_score::{build_index, build_layout, selection_geometry, SvgPage};
use std::{fs, path::PathBuf};

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn instrument_names_have_selectable_source_bounds() {
    let root = PathBuf::from(
        std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").expect("set OSSIA_TEST_LILYPOND_ROOT"),
    );
    let work = tempfile::tempdir().unwrap();
    let engine =
        Engine::verify(&root, &work.path().join("scratch"), &RunContext::default()).unwrap();
    let source = r#"\version "2.26.0"
\score { << \new PianoStaff <<
  \set PianoStaff.instrumentName = "Piano"
  \set PianoStaff.shortInstrumentName = "Pno"
  \new Staff { c'1 \break d'1 \bar "|." }
  \new Staff { c1 }
>> >> \layout {} }
"#;
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg],
                point_and_click: true,
            },
            &work.path().join("artifacts"),
            &RunContext::default(),
        )
        .unwrap();
    assert!(
        render.format_errors.is_empty(),
        "{:?}",
        render.format_errors
    );
    let svgs: Vec<_> = render
        .pages
        .iter()
        .map(|page| {
            (
                page.page,
                fs::read_to_string(work.path().join("artifacts").join(&page.artifact.path))
                    .unwrap(),
            )
        })
        .collect();
    let index = build_index(source);
    let layout = build_layout(
        &index,
        &svgs
            .iter()
            .map(|(page, svg)| SvgPage { page: *page, svg })
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let pages = selection_geometry(&index, &layout).unwrap();
    let elements = pages
        .iter()
        .flat_map(|page| &page.elements)
        .collect::<Vec<_>>();
    for (kind, raw) in [
        (
            "InstrumentName",
            "\\set PianoStaff.instrumentName = \"Piano\"",
        ),
        (
            "ShortInstrumentName",
            "\\set PianoStaff.shortInstrumentName = \"Pno\"",
        ),
    ] {
        let name = elements
            .iter()
            .find(|element| element.region.element_kind.as_deref() == Some(kind))
            .unwrap_or_else(|| panic!("missing {kind}: {elements:#?}"));
        assert_eq!(
            &source[name.region.spans[0].byte_start..name.region.spans[0].byte_end],
            raw,
            "{kind}"
        );
        let hit = ossia_score::hit_selection(
            &index,
            &pages,
            pages[0].page,
            (name.bounds.x0 + name.bounds.x1) / 2.,
            (name.bounds.y0 + name.bounds.y1) / 2.,
        )
        .unwrap()
        .expect("instrument name is not selectable");
        assert_eq!(hit.target, name.region.target, "{kind}");
    }
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn chord_mode_symbols_are_selectable_source_elements() {
    let root = PathBuf::from(
        std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").expect("set OSSIA_TEST_LILYPOND_ROOT"),
    );
    let work = tempfile::tempdir().unwrap();
    let engine =
        Engine::verify(&root, &work.path().join("scratch"), &RunContext::default()).unwrap();
    let source = r#"\version "2.26.0"
harmonies = \chordmode {
  b1:m7 |
  a1/e |
}
\score {
  <<
    \new ChordNames \harmonies
    \new Staff { b'1 | a'1 }
  >>
  \layout {}
}
"#;
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg],
                point_and_click: true,
            },
            &work.path().join("artifacts"),
            &RunContext::default(),
        )
        .unwrap();
    assert!(
        render.format_errors.is_empty(),
        "{:#?}",
        render.format_errors
    );
    let svgs: Vec<_> = render
        .pages
        .iter()
        .map(|page| {
            (
                page.page,
                fs::read_to_string(work.path().join("artifacts").join(&page.artifact.path))
                    .unwrap(),
            )
        })
        .collect();
    let index = build_index(source);
    let layout = build_layout(
        &index,
        &svgs
            .iter()
            .map(|(page, svg)| SvgPage { page: *page, svg })
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let pages = selection_geometry(&index, &layout).unwrap();
    let symbols = pages
        .iter()
        .flat_map(|page| &page.elements)
        .filter(|element| element.region.element_kind.as_deref() == Some("ChordName"))
        .collect::<Vec<_>>();
    assert_eq!(symbols.len(), 2, "{symbols:#?}");
    for (symbol, expected) in symbols.iter().zip(["b1:m7", "a1/e"]) {
        assert!(
            !symbol.graphic_ids.is_empty(),
            "chord symbol has no annotation graphics: {symbol:#?}"
        );
        assert_eq!(
            &source[symbol.region.spans[0].byte_start..symbol.region.spans[0].byte_end],
            expected
        );
        let hit = ossia_score::hit_selection(
            &index,
            &pages,
            pages[0].page,
            (symbol.bounds.x0 + symbol.bounds.x1) / 2.,
            (symbol.bounds.y0 + symbol.bounds.y1) / 2.,
        )
        .unwrap()
        .expect("chord symbol is not selectable");
        assert_eq!(hit.target, symbol.region.target);
    }
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn interactive_elements_have_exact_source_bounds_without_changing_the_score() {
    let root = PathBuf::from(
        std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").expect("set OSSIA_TEST_LILYPOND_ROOT"),
    );
    let work = tempfile::tempdir().unwrap();
    let engine =
        Engine::verify(&root, &work.path().join("scratch"), &RunContext::default()).unwrap();
    let source = r#"\version "2.26.0"
\header {
  "title" = "点选测试"
  subtitle = \markup { \italic "第二行" }
  composer = "作者"
  copyright = "版权"
  "id: software" = "music21 v.10.5.2"
  "id: encoding-date" = "2026-11-07"
}
\layout { \context { \Staff printKeyCancellation = ##f } \context { \Score autoBeaming = ##f } }
Music = { \clef treble \key g \major \time 4/4 \tempo "Andante" 4 = 80
  <c' e' g'>4\p-. d'4^\markup { "表情" } e'4\< ( f'4 | g'1 )\! \mark \markup { "A" } \break
  r1 | c'1 \bar "|." }
\score { \new Staff \Music \layout {} \midi {} }
"#;
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let mut renders = Vec::new();
    for point_and_click in [false, true] {
        let render = engine
            .compile(
                &snapshot,
                &CompileOptions {
                    formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                    point_and_click,
                },
                &work.path().join("artifacts"),
                &RunContext::default(),
            )
            .unwrap();
        assert!(
            render.format_errors.is_empty(),
            "{:#?}",
            render.format_errors
        );
        renders.push(render);
    }
    assert_eq!(
        renders[0].midi.as_ref().unwrap().sha256,
        renders[1].midi.as_ref().unwrap().sha256
    );
    let pngs = renders
        .iter()
        .map(|render| {
            let svg = fs::read(
                work.path()
                    .join("artifacts")
                    .join(&render.pages[0].artifact.path),
            )
            .unwrap();
            engine
                .rasterize_svg(
                    &svg,
                    1200,
                    &work.path().join("pixels"),
                    &RunContext::default(),
                )
                .unwrap()
                .sha256
        })
        .collect::<Vec<_>>();
    assert_eq!(
        pngs[0], pngs[1],
        "interactive metadata must not change visible pixels"
    );
    let svgs: Vec<_> = renders[1]
        .pages
        .iter()
        .map(|p| {
            (
                p.page,
                fs::read_to_string(work.path().join("artifacts").join(&p.artifact.path)).unwrap(),
            )
        })
        .collect();
    let index = build_index(source);
    let layout = build_layout(
        &index,
        &svgs
            .iter()
            .map(|(page, svg)| SvgPage { page: *page, svg })
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let pages = selection_geometry(&index, &layout).unwrap();
    let elements = pages.iter().flat_map(|p| &p.elements).collect::<Vec<_>>();
    for kind in ["Slur", "Hairpin"] {
        let curve = elements
            .iter()
            .find(|e| e.region.element_kind.as_deref() == Some(kind))
            .unwrap();
        assert!(
            !curve.hit_bounds.is_empty(),
            "missing ink bounds for {kind}"
        );
    }
    for (kind, raw) in [
        ("Clef", "\\clef treble"),
        ("TimeSignature", "\\time 4/4"),
        ("KeySignature", "\\key g \\major"),
        ("DynamicText", "\\p"),
        ("TextScript", "^\\markup { \"表情\" }"),
        ("RehearsalMark", "\\mark \\markup { \"A\" }"),
    ] {
        let object = elements
            .iter()
            .find(|e| e.region.element_kind.as_deref() == Some(kind))
            .unwrap();
        assert_eq!(
            &source[object.region.spans[0].byte_start..object.region.spans[0].byte_end],
            raw,
            "{kind}"
        );
    }
    for kind in [
        "header-title",
        "header-subtitle",
        "header-composer",
        "header-copyright",
        "NoteHead",
        "Rest",
        "Clef",
        "KeySignature",
        "TimeSignature",
        "DynamicText",
        "Script",
        "TextScript",
        "MetronomeMark",
        "RehearsalMark",
        "Hairpin",
        "Slur",
    ] {
        assert!(
            elements
                .iter()
                .any(|e| e.region.element_kind.as_deref() == Some(kind)),
            "missing {kind}: {elements:#?}"
        );
    }
    let chord: Vec<_> = elements
        .iter()
        .filter(|e| {
            e.region.element_kind.as_deref() == Some("NoteHead")
                && e.region
                    .spans
                    .iter()
                    .any(|s| ["c'", "e'", "g'"].contains(&&source[s.byte_start..s.byte_end]))
        })
        .collect();
    assert!(chord.len() >= 3, "{chord:#?}");
    assert!(
        pages.iter().any(|p| !p.regions.is_empty()),
        "index={index:?}; columns={:?}",
        layout.columns
    );
    for e in elements {
        assert!(
            e.bounds.x1 > e.bounds.x0 && e.bounds.y1 > e.bounds.y0,
            "{e:?}"
        );
        for span in &e.region.spans {
            assert!(!ossia_score::SourceMap::new(source)
                .slice(*span)
                .unwrap()
                .is_empty())
        }
    }
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn default_symbols_reused_voices_and_dynamic_headers_keep_their_source_identity() {
    let root = PathBuf::from(
        std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").expect("set OSSIA_TEST_LILYPOND_ROOT"),
    );
    let work = tempfile::tempdir().unwrap();
    let engine =
        Engine::verify(&root, &work.path().join("scratch"), &RunContext::default()).unwrap();
    let source = r#"\version "2.26.0"
TitleText = "标题变量"
NoAuthor = ##f
\header { title = \TitleText subtitle = #(string-append "动态" "标题") arranger = \NoAuthor copyright = #(if #f "hidden" #f) }
Shared = { c'1( | \break d'1) \bar "|." }
\score { \new PianoStaff << \new Staff = "upper" \Shared \new Staff = "lower" \Shared >> \layout {} }
"#;
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg],
                point_and_click: true,
            },
            &work.path().join("artifacts"),
            &RunContext::default(),
        )
        .unwrap();
    assert!(
        render.format_errors.is_empty(),
        "{:?}",
        render.format_errors
    );
    let svg = fs::read_to_string(
        work.path()
            .join("artifacts")
            .join(&render.pages[0].artifact.path),
    )
    .unwrap();
    assert!(!svg.contains("ossia:") && !svg.contains("/private/"));
    let index = build_index(source);
    let layout = build_layout(&index, &[SvgPage { page: 1, svg: &svg }]).unwrap();
    let pages = selection_geometry(&index, &layout).unwrap();
    assert_eq!(pages[0].regions.len(), 4, "{:#?}", layout.columns);
    for kind in ["Clef", "TimeSignature"] {
        let generated = pages[0]
            .elements
            .iter()
            .filter(|e| e.region.element_kind.as_deref() == Some(kind))
            .collect::<Vec<_>>();
        assert!(generated.len() >= 2, "{kind}: {generated:#?}");
        for element in &generated {
            assert!(element.region.spans.is_empty());
            assert_eq!(
                source.as_bytes()[element.region.insertion_anchor.unwrap().byte_start - 1],
                b'{'
            );
            assert_eq!(
                element.region.occurrences.len(),
                if kind == "Clef" { 2 } else { 1 }
            );
        }
        assert_eq!(
            generated
                .iter()
                .map(|element| format!("{:?}", element.region.target))
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            2
        );
    }
    let notes = pages[0]
        .elements
        .iter()
        .filter(|e| e.region.element_kind.as_deref() == Some("NoteHead"))
        .collect::<Vec<_>>();
    assert_eq!(notes.len(), 4);
    assert_eq!(
        notes
            .iter()
            .map(|note| format!("{:?}", note.region.target))
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        4
    );
    assert!(notes.iter().all(|note| note.region.occurrences.len() == 1));
    let slurs = pages[0]
        .elements
        .iter()
        .filter(|e| e.region.element_kind.as_deref() == Some("Slur"))
        .collect::<Vec<_>>();
    assert_eq!(
        slurs
            .iter()
            .map(|slur| format!("{:?}", slur.region.target))
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        2
    );
    assert!(slurs.iter().all(|slur| slur.region.occurrences.len() == 2));
    for kind in ["header-title", "header-subtitle"] {
        let header = pages[0]
            .elements
            .iter()
            .find(|e| e.region.element_kind.as_deref() == Some(kind))
            .unwrap_or_else(|| panic!("missing {kind}"));
        let hit = ossia_score::hit_selection(
            &index,
            &pages,
            pages[0].page,
            (header.bounds.x0 + header.bounds.x1) / 2.,
            (header.bounds.y0 + header.bounds.y1) / 2.,
        )
        .unwrap()
        .unwrap_or_else(|| panic!("{kind} is not selectable"));
        assert_eq!(hit.target, header.region.target);
    }
    assert!(!pages[0].elements.iter().any(|e| matches!(
        e.region.element_kind.as_deref(),
        Some("header-copyright" | "header-arranger")
    )));
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_source_selection_matches_static_render() {
    let root = PathBuf::from(
        std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").expect("set OSSIA_TEST_LILYPOND_ROOT"),
    );
    let source = fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/inputs/polyphonic-pages.ly"),
    )
    .unwrap();
    let work = tempfile::tempdir().unwrap();
    let engine =
        Engine::verify(&root, &work.path().join("scratch"), &RunContext::default()).unwrap();
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let mut renders = Vec::new();
    for point_and_click in [false, true] {
        let render = engine
            .compile(
                &snapshot,
                &CompileOptions {
                    formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                    point_and_click,
                },
                &work.path().join("artifacts"),
                &RunContext::default(),
            )
            .unwrap();
        assert!(
            render.format_errors.is_empty(),
            "{:?}",
            render.format_errors
        );
        renders.push(render);
    }
    assert_eq!(
        renders[0].midi.as_ref().unwrap().sha256,
        renders[1].midi.as_ref().unwrap().sha256
    );
    assert_eq!(renders[0].pages.len(), renders[1].pages.len());
    let mut svgs = Vec::new();
    for (plain, interactive) in renders[0].pages.iter().zip(&renders[1].pages) {
        let images = [plain, interactive].map(|page| {
            let svg = fs::read(work.path().join("artifacts").join(&page.artifact.path)).unwrap();
            let png = engine
                .rasterize_svg(
                    &svg,
                    1200,
                    &work.path().join("pixels"),
                    &RunContext::default(),
                )
                .unwrap();
            (svg, png.sha256)
        });
        assert_eq!(images[0].1, images[1].1, "page {} changed", plain.page);
        svgs.push((
            interactive.page,
            String::from_utf8(images[1].0.clone()).unwrap(),
        ));
    }
    let index = build_index(&source);
    let layout = build_layout(
        &index,
        &svgs
            .iter()
            .map(|(page, svg)| SvgPage { page: *page, svg })
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let pages = selection_geometry(&index, &layout).unwrap();
    let mut notes = 0;
    for page in pages.iter() {
        let note = page
            .elements
            .iter()
            .find(|e| {
                e.region.element_kind.as_deref() == Some("NoteHead")
                    && e.region.staff_index == Some(0)
            })
            .expect("page has no selectable upper-staff notes");
        notes += page
            .elements
            .iter()
            .filter(|e| e.region.element_kind.as_deref() == Some("NoteHead"))
            .count();
        let selected = ossia_score::hit_selection(
            &index,
            &pages,
            page.page,
            (note.bounds.x0 + note.bounds.x1) / 2.,
            (note.bounds.y0 + note.bounds.y1) / 2.,
        )
        .unwrap()
        .unwrap();
        assert_eq!(selected.target, note.region.target);
        let region = page
            .regions
            .iter()
            .find(|r| r.locator.staff_index == 0)
            .unwrap();
        let prefix = page
            .elements
            .iter()
            .filter(|e| {
                e.region.staff_index == Some(0)
                    && matches!(
                        e.region.element_kind.as_deref(),
                        Some("Clef" | "TimeSignature" | "KeySignature")
                    )
                    && e.bounds.x0 < note.bounds.x0
                    && e.bounds.y0 < region.bounds.y1
                    && e.bounds.y1 > region.bounds.y0
            })
            .map(|e| e.bounds.x1)
            .max_by(f64::total_cmp)
            .unwrap();
        assert!(
            region.bounds.x0 > prefix,
            "page {} includes the prefix",
            page.page
        );
    }
    println!(
        "verified {} pages, {notes} selectable note heads; static pixels and MIDI match",
        pages.len()
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn tab_staff_notes_are_independent_and_playable() {
    let root = PathBuf::from(
        std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").expect("set OSSIA_TEST_LILYPOND_ROOT"),
    );
    let work = tempfile::tempdir().unwrap();
    let artifacts = work.path().join("artifacts");
    let engine =
        Engine::verify(&root, &work.path().join("scratch"), &RunContext::default()).unwrap();
    let source = r#"\version "2.26.0"
music = {
  a,8\5 c\5 e\4 a\3 e\4 c\5 e\4 c\5 |
  <a,\5 e\4 a\3 c'\2 e'\1>1 \bar "|."
}
\score {
  \new StaffGroup <<
    \new Staff \with { \clef "treble_8" } { \omit StringNumber \music }
    \new TabStaff { \music }
  >>
  \layout { }
  \midi { \context { \TabStaff \remove "Staff_performer" } }
}
"#;
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                point_and_click: true,
            },
            &artifacts,
            &RunContext::default(),
        )
        .unwrap();
    assert!(
        render.format_errors.is_empty(),
        "{:#?}",
        render.format_errors
    );
    let svgs: Vec<_> = render
        .pages
        .iter()
        .map(|page| {
            (
                page.page,
                fs::read_to_string(artifacts.join(&page.artifact.path)).unwrap(),
            )
        })
        .collect();
    let index = build_index(source);
    let layout = build_layout(
        &index,
        &svgs
            .iter()
            .map(|(page, svg)| SvgPage { page: *page, svg })
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let pages = selection_geometry(&index, &layout).unwrap();
    let notes = pages
        .iter()
        .flat_map(|page| &page.elements)
        .filter(|element| {
            matches!(
                element.region.element_kind.as_deref(),
                Some("NoteHead" | "TabNoteHead")
            )
        })
        .collect::<Vec<_>>();
    let staff_notes = notes
        .iter()
        .copied()
        .filter(|element| element.region.staff_index == Some(0))
        .collect::<Vec<_>>();
    let tab_notes = notes
        .iter()
        .copied()
        .filter(|element| element.region.staff_index == Some(1))
        .collect::<Vec<_>>();
    assert_eq!(tab_notes.len(), 13, "{notes:#?}");
    assert_eq!(index.staves.len(), 2);
    assert_eq!(layout.pages[0].systems.len(), 1);
    assert_eq!(layout.pages[0].systems[0].staves.len(), 2);

    let midi = ossia_score::parse_midi(
        &fs::read(artifacts.join(&render.midi.as_ref().unwrap().path)).unwrap(),
    )
    .unwrap();
    let playback =
        ossia_score::build_playback(&index, &layout, &midi, ossia_score::ContentHash::of(b"tab"))
            .unwrap();
    let system = &layout.pages[0].systems[0];
    let tab_staff = &system.staves[1];
    let staff_space = layout.pages[0].staff_space;
    for tab in &tab_notes {
        assert!(
            tab.hit_bounds.iter().all(|bounds| {
                bounds.y0 >= tab_staff.top - staff_space * 2.
                    && bounds.y1 <= tab_staff.bot + staff_space * 2.
            }),
            "tab hit bounds include another staff: {tab:#?}"
        );
    }
    assert!(playback
        .systems
        .iter()
        .any(|span| { span.y0 <= system.top && span.y1 >= system.bot }));
    for tab in &tab_notes {
        let staff_note = staff_notes
            .iter()
            .find(|note| note.region.spans == tab.region.spans)
            .expect("tab note has no matching staff note");
        assert_ne!(
            staff_note.region.target, tab.region.target,
            "different staves must use different element ids"
        );
        assert_eq!(
            tab.region.occurrences.len(),
            1,
            "tab annotation must stay on the tab staff"
        );
        let selected = ossia_score::hit_selection(
            &index,
            &pages,
            pages[0].page,
            (tab.bounds.x0 + tab.bounds.x1) / 2.,
            (tab.bounds.y0 + tab.bounds.y1) / 2.,
        )
        .unwrap()
        .expect("tab note is not selectable");
        assert_eq!(selected.target, tab.region.target);
        let ossia_types::SelectionTarget::Element { element_id } = &selected.target else {
            panic!("tab note selected as a measure");
        };
        let group = playback
            .groups
            .iter()
            .find(|group| group.element_ids.contains(element_id))
            .expect("tab note is missing from playback groups");
        let ossia_types::SelectionTarget::Element {
            element_id: staff_element_id,
        } = &staff_note.region.target
        else {
            panic!("staff note is not an element");
        };
        assert!(
            group.element_ids.contains(staff_element_id),
            "the tab note and its staff note must share a playback group: tab={tab:#?} group={group:#?} groups={:#?}", playback.groups
        );
    }
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn standalone_tab_staff_is_selectable_and_playable() {
    let root = PathBuf::from(
        std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").expect("set OSSIA_TEST_LILYPOND_ROOT"),
    );
    let work = tempfile::tempdir().unwrap();
    let artifacts = work.path().join("artifacts");
    let engine =
        Engine::verify(&root, &work.path().join("scratch"), &RunContext::default()).unwrap();
    let source = r#"\version "2.26.0"
music = {
  \time 4/4
  \key a \minor
  a,8\5 c\5 e\4 a\3 e\4 c\5 e\4 c\5 |
  <a,\5 e\4 a\3 c'\2 e'\1>1 \bar "|."
}
\score {
  \new TabStaff {
    \set Staff.midiInstrument = "acoustic guitar (nylon)"
    \music
  }
  \layout { }
  \midi { }
}
"#;
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                point_and_click: true,
            },
            &artifacts,
            &RunContext::default(),
        )
        .unwrap();
    assert!(
        render.format_errors.is_empty(),
        "{:#?}",
        render.format_errors
    );
    let svgs: Vec<_> = render
        .pages
        .iter()
        .map(|page| {
            (
                page.page,
                fs::read_to_string(artifacts.join(&page.artifact.path)).unwrap(),
            )
        })
        .collect();
    let index = build_index(source);
    assert_eq!(index.staves.len(), 1);
    assert_eq!(index.staves[0].kind, ossia_score::StaffKind::Tablature);
    let layout = build_layout(
        &index,
        &svgs
            .iter()
            .map(|(page, svg)| SvgPage { page: *page, svg })
            .collect::<Vec<_>>(),
    )
    .unwrap();
    assert_eq!(layout.pages[0].systems.len(), 1);
    assert_eq!(layout.pages[0].systems[0].staves.len(), 1);
    let pages = selection_geometry(&index, &layout).unwrap();
    let notes = pages
        .iter()
        .flat_map(|page| &page.elements)
        .filter(|element| {
            matches!(
                element.region.element_kind.as_deref(),
                Some("NoteHead" | "TabNoteHead")
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(notes.len(), 13, "{notes:#?}");
    assert!(notes
        .iter()
        .all(|note| note.region.element_kind.as_deref() == Some("TabNoteHead")));
    let midi = ossia_score::parse_midi(
        &fs::read(artifacts.join(&render.midi.as_ref().unwrap().path)).unwrap(),
    )
    .unwrap();
    let playback =
        ossia_score::build_playback(&index, &layout, &midi, ossia_score::ContentHash::of(b"tab"))
            .unwrap();
    let system = &layout.pages[0].systems[0];
    assert!(playback
        .systems
        .iter()
        .any(|span| { span.y0 <= system.top && span.y1 >= system.bot }));
    for note in notes {
        assert_eq!(note.region.staff_index, Some(0));
        let selected = ossia_score::hit_selection(
            &index,
            &pages,
            pages[0].page,
            (note.bounds.x0 + note.bounds.x1) / 2.,
            (note.bounds.y0 + note.bounds.y1) / 2.,
        )
        .unwrap()
        .expect("tab note is not selectable");
        assert_eq!(selected.target, note.region.target);
        let ossia_types::SelectionTarget::Element { element_id } = &selected.target else {
            panic!("tab note selected as a measure");
        };
        assert!(
            playback
                .groups
                .iter()
                .any(|group| group.element_ids.contains(element_id)),
            "tab note is missing from playback groups: {element_id}"
        );
    }
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn simultaneous_notes_on_multiple_staves_reach_playback() {
    let root = PathBuf::from(
        std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").expect("set OSSIA_TEST_LILYPOND_ROOT"),
    );
    let work = tempfile::tempdir().unwrap();
    let artifacts = work.path().join("artifacts");
    let engine =
        Engine::verify(&root, &work.path().join("scratch"), &RunContext::default()).unwrap();
    let source = r#"\version "2.26.0"
music = { c'1 }
\score {
  <<
    \new Staff { \set Staff.midiInstrument = "acoustic grand" \music }
    \new Staff { \set Staff.midiInstrument = "violin" \music }
  >>
  \layout { }
  \midi { }
}
"#;
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                point_and_click: true,
            },
            &artifacts,
            &RunContext::default(),
        )
        .unwrap();
    assert!(
        render.format_errors.is_empty(),
        "{:#?}",
        render.format_errors
    );
    let svgs: Vec<_> = render
        .pages
        .iter()
        .map(|page| {
            (
                page.page,
                fs::read_to_string(artifacts.join(&page.artifact.path)).unwrap(),
            )
        })
        .collect();
    let index = build_index(source);
    let layout = build_layout(
        &index,
        &svgs
            .iter()
            .map(|(page, svg)| SvgPage { page: *page, svg })
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let pages = selection_geometry(&index, &layout).unwrap();
    let notes = pages
        .iter()
        .flat_map(|page| &page.elements)
        .filter(|element| element.region.element_kind.as_deref() == Some("NoteHead"))
        .collect::<Vec<_>>();
    assert_eq!(notes.len(), 2);
    assert_ne!(notes[0].region.target, notes[1].region.target);
    assert!(notes.iter().all(|note| note.region.occurrences.len() == 1));
    let midi = ossia_score::parse_midi(
        &fs::read(artifacts.join(&render.midi.as_ref().unwrap().path)).unwrap(),
    )
    .unwrap();
    assert_eq!(
        midi.tracks
            .iter()
            .flat_map(|track| &track.notes)
            .filter(|note| note.time == 0 && note.note == 60)
            .count(),
        2
    );
    let playback = ossia_score::build_playback(
        &index,
        &layout,
        &midi,
        ossia_score::ContentHash::of(b"staves"),
    )
    .unwrap();
    assert_eq!(
        playback
            .notes
            .iter()
            .filter(|note| note.start_seconds == 0.0 && note.pitch == 60)
            .count(),
        2
    );
    assert_eq!(playback.groups.len(), 2);
    assert!(
        playback
            .parts
            .iter()
            .all(|part| part.id.starts_with("part:")),
        "{:?}",
        playback.parts
    );
    for group in &playback.groups {
        assert_eq!(group.element_ids.len(), 1);
        assert_eq!(group.pitches, vec![60]);
        let note = playback
            .notes
            .iter()
            .find(|note| Some(&note.part_id) == group.part_id.as_ref())
            .unwrap();
        assert_eq!(
            note.instrument,
            if group.staff_index == Some(0) {
                SampleInstrument::Piano
            } else {
                SampleInstrument::Violin
            }
        );
    }
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn graphical_tempo_keeps_interactive_svg_well_formed() {
    let root = PathBuf::from(
        std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").expect("set OSSIA_TEST_LILYPOND_ROOT"),
    );
    let work = tempfile::tempdir().unwrap();
    let engine =
        Engine::verify(&root, &work.path().join("scratch"), &RunContext::default()).unwrap();
    let source = r#"\version "2.26.0"
\score { \new Staff {
  \tempo \markup { \rhythm { 4 } = 81 }
  c'1 | d'1 \bar "|."
} \layout {} }
"#;
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let artifacts = work.path().join("artifacts");
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg],
                point_and_click: true,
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
    let svgs: Vec<_> = render
        .pages
        .iter()
        .map(|page| {
            (
                page.page,
                fs::read_to_string(artifacts.join(&page.artifact.path)).unwrap(),
            )
        })
        .collect();
    let index = build_index(source);
    let layout = build_layout(
        &index,
        &svgs
            .iter()
            .map(|(page, svg)| SvgPage { page: *page, svg })
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let pages = selection_geometry(&index, &layout).unwrap();
    let elements = pages
        .iter()
        .flat_map(|page| &page.elements)
        .collect::<Vec<_>>();
    assert!(
        elements
            .iter()
            .any(|element| element.region.element_kind.as_deref() == Some("MetronomeMark")),
        "{elements:#?}"
    );
    let tempo = elements
        .iter()
        .find(|element| element.region.element_kind.as_deref() == Some("MetronomeMark"))
        .unwrap();
    assert!(tempo.bounds.x1 - tempo.bounds.x0 > 4., "{tempo:#?}");
    let hit = ossia_score::hit_selection(
        &index,
        &pages,
        pages[0].page,
        tempo.bounds.x1 - 0.1,
        (tempo.bounds.y0 + tempo.bounds.y1) / 2.,
    )
    .unwrap()
    .expect("tempo tail is not selectable");
    assert_eq!(hit.target, tempo.region.target);
    assert!(
        elements
            .iter()
            .any(|element| element.region.element_kind.as_deref() == Some("NoteHead")),
        "{elements:#?}"
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn printed_comparison_tracks_headers_markup_and_marks() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let engine =
        Engine::verify(&root, &work.path().join("scratch"), &RunContext::default()).unwrap();
    let render = |source: &str| {
        let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
        let artifacts = work.path().join("artifacts");
        let output = engine
            .compile(
                &snapshot,
                &CompileOptions {
                    formats: vec![RenderFormat::Svg],
                    point_and_click: true,
                },
                &artifacts,
                &RunContext::default(),
            )
            .unwrap();
        assert!(
            output.format_errors.is_empty(),
            "{:?}",
            output.format_errors
        );
        let svg = fs::read_to_string(artifacts.join(&output.pages[0].artifact.path)).unwrap();
        let index = build_index(source);
        let layout = build_layout(&index, &[SvgPage { page: 1, svg: &svg }]).unwrap();
        (index, layout)
    };
    let source = r#"\version "2.26.0"
\header { title = "晨曲" composer = "A & B" }
\markup { "Before playing" }
music = { \mark \markup "A" \tempo "Adagio" 4 = 60 c'1^"dolce" | d'1 | }
\score { \new Staff \music \layout {} }
"#;
    let (a, x) = render(source);
    let (b, y) = render(
        &source
            .replace("晨曲", "晚曲")
            .replace("A & B", "B & C")
            .replace("Before playing", "After playing")
            .replace("\"A\"", "\"B\"")
            .replace("60", "80")
            .replace("dolce", "forte"),
    );
    let (_, bars) = ossia_score::compare_measures(&a, &b);
    let changes = ossia_score::compare_pages((&a, &x), (&b, &y), &bars).unwrap();
    for kind in [
        "header-title",
        "header-composer",
        "PageText",
        "RehearsalMark",
        "MetronomeMark",
        "TextScript",
    ] {
        let change = changes
            .iter()
            .find(|c| c.element_kind == kind)
            .unwrap_or_else(|| panic!("missing {kind}: {changes:?}"));
        assert_eq!(change.kind, ossia_types::DifferenceKind::Modified);
        assert!(change.left.as_ref().unwrap().bounds.x1 > change.left.as_ref().unwrap().bounds.x0);
        if kind == "TextScript" {
            assert_eq!(change.measure_index, Some(0));
        }
    }
    assert_eq!(changes.len(), 6, "{changes:?}");
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn staccato_follows_the_stem_only_when_sibling_voices_are_spacers() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let source = r#"\version "2.26.0"
\score { \new Staff {
  << \context Voice = "ossia-voice-a" { \voiceOne \revert Rest.staff-position
       <c' e'>4 \staccato d'4 ^\staccato \once \override Stem.direction = #DOWN d''2 \staccato }
     \context Voice = "ossia-voice-b" { \voiceTwo s1 } >> \bar "|"
  << \context Voice = "ossia-voice-a" { \voiceOne s1 }
     \context Voice = "ossia-voice-b" { \voiceTwo \revert Rest.staff-position g''2-. a''2 _\staccato } >> \bar "|"
  << \context Voice = "ossia-voice-a" { \voiceOne \revert Rest.staff-position c''2 \staccato r2 }
     \context Voice = "ossia-voice-b" { \voiceTwo \revert Rest.staff-position g'2 \staccato r2 } >> \bar "|."
} \layout {} }"#;
    assert_eq!(
        dot_sides(&engine, &run, work.path(), source),
        [false, true, true, true, false, true, false]
    );
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let xml = engine.export_musicxml(&snapshot, &run).unwrap();
    let doc = roxmltree::Document::parse(std::str::from_utf8(&xml).unwrap()).unwrap();
    let placement = doc
        .descendants()
        .filter(|n| n.has_tag_name("staccato"))
        .map(|n| n.attribute("placement"))
        .collect::<Vec<_>>();
    assert_eq!(
        placement,
        [
            None,
            Some("above"),
            None,
            None,
            Some("below"),
            Some("above"),
            Some("below")
        ]
    );
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn staccato_tweaks_survive_musicxml_and_real_polyphony_stays_outward() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let source = r#"\version "2.26.0"
\score { \new Staff {
 << \context Voice = "ossia-voice-a" { \voiceOne c''2 -\tweak direction #DOWN \staccato d''2 \staccato }
    \context Voice = "ossia-voice-b" { \voiceTwo s1 } >> \bar "|"
 << \context Voice = "ossia-voice-a" { \voiceOne c''2 d''2 \staccato }
    \context Voice = "ossia-voice-b" { \voiceTwo s2 g'2_\staccato } >> \bar "|"
 << \context Voice = "ossia-voice-a" { \voiceOne \once \override Script.direction = #DOWN c''2 \staccato d''2 \staccato }
    \context Voice = "ossia-voice-b" { \voiceTwo s1 } >> \bar "|"
 << \context Voice = "ossia-voice-a" { \voiceOne <c'' e''>2 -\tweak Script.direction #DOWN \staccato d''2 -\tweak color #red \staccato }
    \context Voice = "ossia-voice-b" { \voiceTwo s1 } >> \bar "|."
} \layout {} }"#;
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let xml = engine.export_musicxml(&snapshot, &run).unwrap();
    let xml = std::str::from_utf8(&xml).unwrap();
    let doc = roxmltree::Document::parse(xml).unwrap();
    let placements = doc
        .descendants()
        .filter(|n| n.has_tag_name("staccato"))
        .map(|n| n.attribute("placement"))
        .collect::<Vec<_>>();
    assert_eq!(
        placements,
        [
            Some("below"),
            None,
            Some("above"),
            Some("below"),
            Some("below"),
            None,
            Some("below"),
            None
        ]
    );
    let returned = ossia_musicxml2ly::convert(xml, Default::default()).unwrap();
    assert_eq!(returned.matches(r"_\staccato").count(), 4, "{returned}");
    assert_eq!(returned.matches(r"^\staccato").count(), 1, "{returned}");
    let expected = [false, false, true, false, false, false, false, false];
    assert_eq!(dot_sides(&engine, &run, work.path(), source), expected);
    assert_eq!(dot_sides(&engine, &run, work.path(), &returned), expected);
}

fn dot_sides(engine: &Engine, run: &RunContext, work: &std::path::Path, source: &str) -> Vec<bool> {
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let assets = work.join("assets");
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg],
                point_and_click: true,
            },
            &assets,
            run,
        )
        .unwrap();
    assert!(
        render.format_errors.is_empty(),
        "{:?}",
        render.format_errors
    );
    let svg = fs::read_to_string(assets.join(&render.pages[0].artifact.path)).unwrap();
    let layout = build_layout(&build_index(source), &[SvgPage { page: 1, svg: &svg }]).unwrap();
    let objects = &layout.pages[0].objects;
    let mut dots = Vec::new();
    for dot in objects.iter().filter(|o| o.kind == "Script" && !o.hit_only) {
        let span = dot.span.unwrap();
        let mark = &source[span.byte_start..span.byte_end];
        assert!(
            mark.ends_with(r"\staccato") || matches!(mark, "-." | "_."),
            "{mark:?}"
        );
        let heads: Vec<_> = objects
            .iter()
            .filter(|o| {
                o.kind == "NoteHead"
                    && !o.hit_only
                    && o.graphic_id
                        .as_ref()
                        .is_some_and(|id| dot.owners.contains(id))
            })
            .collect();
        assert!(!heads.is_empty());
        let above = heads.iter().all(|head| dot.bbox.y1 < head.bbox.y0);
        assert!(above || heads.iter().all(|head| dot.bbox.y0 > head.bbox.y1));
        dots.push((span.byte_start, above));
    }
    dots.sort();
    dots.iter().map(|d| d.1).collect()
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn new_musicxml_staccato_needs_no_legacy_adjustment() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let xml = r#"<score-partwise version="4.0">
      <part-list><score-part id="P1"><part-name>Part</part-name></score-part></part-list>
      <part id="P1"><measure number="1">
        <attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><voice>1</voice><type>half</type><stem>up</stem>
            <notations><articulations><staccato/></articulations></notations></note>
        <note><pitch><step>D</step><octave>4</octave></pitch><duration>2</duration><voice>1</voice><type>half</type><stem>up</stem>
            <notations><articulations><staccato placement="above"/></articulations></notations></note>
        <backup><duration>4</duration></backup>
        <note print-object="no"><rest/><duration>4</duration><voice>2</voice><type>whole</type></note>
      </measure></part></score-partwise>"#;
    let source = ossia_musicxml2ly::convert(xml, Default::default()).unwrap();
    assert!(ossia_score::automatic_staccatos(&source).is_empty());
    assert_eq!(
        dot_sides(&engine, &run, work.path(), &source),
        [false, true]
    );
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.into_bytes()).unwrap();
    let bytes = engine.export_musicxml(&snapshot, &run).unwrap();
    let doc = roxmltree::Document::parse(std::str::from_utf8(&bytes).unwrap()).unwrap();
    let placements = doc
        .descendants()
        .filter(|n| n.has_tag_name("staccato"))
        .map(|n| n.attribute("placement"))
        .collect::<Vec<_>>();
    assert_eq!(placements, [None, Some("above")]);
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn staccato_direction_does_not_leak_across_microtones_or_chained_tweaks() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let run = RunContext::default();
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let source = r#"\version "2.26.0"
\score { \new Staff {
 << \context Voice = "ossia-voice-a" { \voiceOne \once \override Script.direction = #UP gih'2 \staccato d''2 \staccato }
    \context Voice = "ossia-voice-b" { \voiceTwo s1 } >> \bar "|"
 << \context Voice = "ossia-voice-a" { \voiceOne c''2 -\tweak direction #UP -\tweak extra-offset #'(0 . 0) \staccato d''2 \staccato }
    \context Voice = "ossia-voice-b" { \voiceTwo s1 } >> \bar "|"
 << \context Voice = "ossia-voice-a" { \voiceOne c''2 -\tweak circled-tip ##t \< d''2 \staccato \! }
    \context Voice = "ossia-voice-b" { \voiceTwo s1 } >> \bar "|."
} \layout {} }"#;
    assert_eq!(
        dot_sides(&engine, &run, work.path(), source),
        [true, false, true, false, false]
    );
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let bytes = engine.export_musicxml(&snapshot, &run).unwrap();
    let doc = roxmltree::Document::parse(std::str::from_utf8(&bytes).unwrap()).unwrap();
    let placements = doc
        .descendants()
        .filter(|n| n.has_tag_name("staccato"))
        .map(|n| n.attribute("placement"))
        .collect::<Vec<_>>();
    assert_eq!(placements, [Some("above"), None, Some("above"), None, None]);
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn long_score_preserves_dot_and_accidental_owners_across_pages() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let engine =
        Engine::verify(&root, &work.path().join("scratch"), &RunContext::default()).unwrap();
    let mut source = String::from("\\version \"2.26.0\"\n{\n");
    for _ in 0..384 {
        source.push_str("cis'8. d'16 <ees' g'>8. fis'16 a'8 b' c'' d'' |\n");
    }
    source.push('}');
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.into_bytes()).unwrap();
    let assets = work.path().join("assets");
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg],
                point_and_click: true,
            },
            &assets,
            &RunContext::default(),
        )
        .unwrap();
    assert!(
        render.format_errors.is_empty(),
        "{:?}",
        render.format_errors
    );
    assert!(render.pages.len() > 1);
    for page in render.pages {
        let svg = fs::read_to_string(assets.join(page.artifact.path)).unwrap();
        let doc = roxmltree::Document::parse(&svg).unwrap();
        let heads: std::collections::HashSet<_> = doc
            .descendants()
            .filter(|node| node.attribute("data-ossia-kind") == Some("NoteHead"))
            .map(|node| node.attribute("data-ossia-id").unwrap())
            .collect();
        for kind in ["Dots", "Accidental"] {
            let mut count = 0;
            for mark in doc
                .descendants()
                .filter(|node| node.attribute("data-ossia-kind") == Some(kind))
            {
                let owners = mark.attribute("data-ossia-owners").unwrap();
                assert!(
                    owners.split(',').all(|id| heads.contains(id)),
                    "{kind}: {owners}"
                );
                count += 1;
            }
            assert!(count > 0, "missing {kind} on page {}", page.page);
        }
    }
}
