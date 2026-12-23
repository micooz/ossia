use ossia_score::*;
use serde_json::Value;
use std::{fs, path::PathBuf};
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}
fn text(file: &str) -> String {
    fs::read_to_string(root().join(file)).unwrap()
}
fn rendered(id: &str) -> (String, Vec<String>) {
    let manifest: Value = serde_json::from_str(&text("rendered/manifest.json")).unwrap();
    let f = manifest
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["id"] == id)
        .unwrap();
    (
        text(f["source"].as_str().unwrap()),
        f["pages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| text(p.as_str().unwrap()))
            .collect(),
    )
}
fn layout(source: &str, pages: &[String]) -> (ScoreIndex, ScoreLayout) {
    let index = build_index(source);
    let input: Vec<_> = pages
        .iter()
        .enumerate()
        .map(|(i, s)| SvgPage {
            page: i as u32 + 1,
            svg: s,
        })
        .collect();
    let layout = build_layout(&index, &input).unwrap();
    (index, layout)
}
fn point(index: &ScoreIndex, layout: &ScoreLayout, page: u32, x: f64, y: f64) -> LocationResult {
    locate(index, layout, &LocateQuery::Point { page, x, y }).unwrap()
}

#[test]
fn svg_rotations_preserve_page_geometry_and_transform_bounds() {
    let svg = r#"<svg viewBox="0 0 100 100">
        <g transform="rotate(-0.0000, 21.9804, 51.9275)">
            <rect x="1" y="2" width="3" height="4"/>
        </g>
        <g transform="translate(10 20)">
            <rect transform="rotate(90, 2, 3)" x="2" y="3" width="4" height="1"/>
            <line transform="rotate(-90)" x1="1" y1="2" x2="3" y2="4"/>
        </g>
    </svg>"#;
    let (_, layout) = layout("{ c'1 }", &[svg.into()]);
    let page = &layout.pages[0];
    assert!(page.view_box.is_some(), "{:?}", page.reason);
    assert_eq!(page.elements.len(), 3);
    let expected = [[1., 2., 4., 6.], [11., 23., 12., 27.], [12., 17., 14., 19.]];
    for (element, bounds) in page.elements.iter().zip(expected) {
        let b = element.bbox;
        for (actual, expected) in [b.x0, b.y0, b.x1, b.y1].into_iter().zip(bounds) {
            assert!((actual - expected).abs() < 1e-9, "{b:?}");
        }
    }
}

#[test]
fn invalid_rectangle_does_not_hide_other_page_geometry() {
    let source = "Music = { c'1 | } \\score { \\new Staff \\Music }";
    let index = build_index(source);
    let svg = "<svg viewBox='0 0 100 100'><g transform='translate(2 3)'><rect x='0' y='5' width='1' height='-0.24'/><rect x='10' y='20' width='4' height='3'/></g></svg>";
    let page = build_layout(&index, &[SvgPage { page: 1, svg }])
        .unwrap()
        .pages
        .remove(0);
    assert_eq!(page.view_box.unwrap().x1, 100.);
    assert_eq!(page.elements.len(), 1);
    assert_eq!(page.elements[0].bbox.x0, 12.);
}

#[test]
fn parallel_staves_and_all_pages_have_one_global_measure_grid() {
    let (source, pages) = rendered("polyphonic-pages");
    let (index, layout) = layout(&source, &pages);
    assert_eq!(
        layout
            .pages
            .iter()
            .map(|p| p.systems.len())
            .collect::<Vec<_>>(),
        vec![1, 1],
        "{layout:?}"
    );
    assert!(layout.pages.iter().all(|p| p.systems[0].staves.len() == 2));
    assert_eq!(
        layout
            .columns
            .iter()
            .map(|c| (c.page, c.measure_start, c.measure_end))
            .collect::<Vec<_>>(),
        vec![
            (1, Some(1), Some(1)),
            (1, Some(2), Some(2)),
            (2, Some(3), Some(3)),
            (2, Some(4), Some(4))
        ]
    );
    for c in &layout.columns {
        let page = &layout.pages[(c.page - 1) as usize];
        for (staff, s) in page.systems[c.system_index].staves.iter().enumerate() {
            let hit = point(
                &index,
                &layout,
                c.page,
                (c.x0 + c.x1) / 2.,
                (s.top + s.bot) / 2.,
            );
            let region = hit.region.expect("measure hit");
            assert_eq!(region.locator.staff_index, staff);
            assert_eq!(Some(region.locator.measure_start), c.measure_start);
            assert_eq!(region.spans.len(), if staff == 0 { 2 } else { 1 });
        }
    }
}

#[test]
fn visible_rows_keep_source_staff_indices_even_when_the_total_fits_one_system() {
    let source = text("playback/hidden-staves.ly");
    let mut svg = String::from("<svg viewBox='0 0 100 100'>");
    // Two connected rows followed by a single row, with equally spaced staves.
    svg += "<rect x='10' y='10' width='0.15' height='14'/>";
    for (top, staff) in [(10, 0), (20, 2), (30, 1)] {
        for y in top..=top + 4 {
            svg += &format!("<line x1='10' x2='50' y1='{y}' y2='{y}'/>");
        }
        for x in [10, 50] {
            svg += &format!(
                "<g data-ossia-kind='BarLine' data-ossia-staff='{staff}' data-ossia-bounds='{x} {top} {} {}'/>",
                x + 1, top + 4
            );
        }
    }
    svg += "</svg>";
    let (index, layout) = layout(&source, &[svg]);
    assert_eq!(layout.pages[0].systems.len(), 2);
    for (y, staff, measure) in [(12., 0, 1), (22., 2, 1), (32., 1, 2)] {
        let hit = point(&index, &layout, 1, 20., y).region.unwrap();
        assert_eq!(hit.locator.staff_index, staff);
        assert_eq!(hit.locator.measure_start, measure);
    }
}

#[test]
fn hidden_staves_with_chord_names_resolve_to_the_written_staff_on_each_page() {
    let source = r#"
        upper = { c''1 | \pageBreak R1 | }
        lower = { R1 | d'1 | }
        \score {
          <<
            \new ChordNames \chordmode { c1 | d1 | }
            \new Staff \with { \RemoveAllEmptyStaves } \upper
            \new Staff \with { \RemoveAllEmptyStaves } \lower
          >>
          \layout { }
        }
    "#;
    let pages = [1, 2].map(|staff| {
        let mut svg = String::from("<svg viewBox='0 0 100 100'>");
        for y in 10..=14 {
            svg += &format!("<line x1='10' x2='50' y1='{y}' y2='{y}'/>");
        }
        svg += &format!(
            "<g data-ossia-kind='ChordName' data-ossia-staff='0' data-ossia-bounds='20 5 22 7'/>
             <g data-ossia-kind='NoteHead' data-ossia-staff='{staff}' data-ossia-bounds='20 11 21 12'/>
             <g data-ossia-kind='BarLine' data-ossia-staff='{staff}' data-ossia-bounds='10 10 11 14'/>
             <g data-ossia-kind='BarLine' data-ossia-staff='{staff}' data-ossia-bounds='49 10 50 14'/></svg>"
        );
        svg
    });
    let (index, layout) = layout(source, &pages);
    assert_eq!(layout.pages.len(), 2);
    for (page, staff, measure, note) in [(1, 0, 1, "c''1"), (2, 1, 2, "d'1")] {
        let hit = point(&index, &layout, page, 30., 12.).region.unwrap();
        assert_eq!(hit.locator.staff_index, staff);
        assert_eq!(hit.locator.measure_start, measure);
        assert_eq!(hit.spans.len(), 1);
        let span = &hit.spans[0];
        assert!(source[span.byte_start..span.byte_end].contains(note));
    }
}

#[test]
fn sequential_variables_share_one_engraved_measure_grid() {
    let (source, pages) = rendered("sequential-variables");
    let (_, layout) = layout(&source, &pages);
    assert_eq!(
        layout
            .columns
            .iter()
            .map(|c| (c.measure_start, c.measure_end))
            .collect::<Vec<_>>(),
        (1..=9u32).map(|n| (Some(n), Some(n))).collect::<Vec<_>>(),
        "{layout:?}"
    );
}

#[test]
fn compressed_rest_geometry_resolves_to_complete_source_measure_range() {
    let (source, pages) = rendered("compressed-rest");
    let (index, layout) = layout(&source, &pages);
    assert_eq!(
        layout
            .columns
            .iter()
            .map(|c| (c.measure_start, c.measure_end))
            .collect::<Vec<_>>(),
        (1..=5).map(|n| (Some(n), Some(n))).collect::<Vec<_>>(),
        "{layout:?}"
    );
    let c = &layout.columns[1];
    let s = &layout.pages[0].systems[0].staves[0];
    let hit = point(&index, &layout, 1, (c.x0 + c.x1) / 2., (s.top + s.bot) / 2.);
    let region = hit.region.unwrap();
    assert_eq!(
        (region.locator.measure_start, region.locator.measure_end),
        (2, 2)
    );
    let voice = &index.voices[0];
    assert_eq!(region.spans, vec![voice.measures[1].span]);
    assert_eq!(
        (
            voice.measures[1].measure_start,
            voice.measures[1].measure_end
        ),
        (2, 5)
    );
}

#[test]
fn crop_queries_return_ordered_multi_page_measure_and_system_regions() {
    let (source, pages) = rendered("polyphonic-pages");
    let (_, layout) = layout(&source, &pages);
    let regions = crop_regions(
        &layout,
        &CropQuery {
            page: None,
            system_index: None,
            measure_range: Some(MeasureRange { start: 1, end: 3 }),
            staff: None,
            padding_staff_spaces: 2.0,
        },
    )
    .unwrap();
    assert_eq!(
        regions.iter().map(|region| region.page).collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert!(regions.iter().all(|region| {
        region.bounds.x1 > region.bounds.x0 && region.bounds.y1 > region.bounds.y0
    }));
    let system = crop_regions(
        &layout,
        &CropQuery {
            page: Some(1),
            system_index: Some(0),
            measure_range: None,
            staff: Some(1),
            padding_staff_spaces: 0.0,
        },
    )
    .unwrap();
    assert_eq!(system.len(), 1);
    assert_eq!(system[0].page, 1);
}

#[test]
fn measure_crop_stays_within_selected_columns_and_neighboring_systems() {
    let (source, pages) = rendered("columns-lf");
    let (_, mut layout) = layout(&source, &pages);
    let page = &mut layout.pages[0];
    page.view_box = Some(BBox {
        x0: 0.0,
        y0: 0.0,
        x1: 100.0,
        y1: 100.0,
    });
    page.staff_space = 1.0;
    page.systems = [10.0, 20.0, 30.0]
        .into_iter()
        .map(|top| SystemGeometry {
            top,
            bot: top + 4.0,
            staves: vec![StaffGeometry {
                source_index: 0,
                top,
                bot: top + 4.0,
                x0: 0.0,
                x1: 100.0,
            }],
            bar_xs: vec![0.0, 20.0, 40.0, 100.0],
        })
        .collect();
    page.elements = vec![
        SvgElement {
            kind: "path".into(),
            bbox: BBox {
                x0: 25.0,
                y0: 21.0,
                x1: 50.0,
                y1: 23.0,
            },
            anchor: None,
        },
        SvgElement {
            kind: "rect".into(),
            bbox: BBox {
                x0: 25.0,
                y0: 13.5,
                x1: 26.0,
                y1: 14.5,
            },
            anchor: None,
        },
    ];
    layout.columns = vec![MeasureColumn {
        page: page.page,
        system_index: 1,
        column_index: 0,
        x0: 20.0,
        x1: 40.0,
        measure_start: Some(1),
        measure_end: Some(1),
    }];
    let region = crop_regions(
        &layout,
        &CropQuery {
            page: Some(1),
            system_index: None,
            measure_range: Some(MeasureRange { start: 1, end: 1 }),
            staff: None,
            padding_staff_spaces: 2.0,
        },
    )
    .unwrap()
    .remove(0);
    assert_eq!((region.bounds.x0, region.bounds.x1), (18.0, 42.0));
    assert_eq!((region.bounds.y0, region.bounds.y1), (17.0, 27.0));
    assert_eq!(region.clip_bounds.len(), 1);
    let clip = region.clip_bounds[0];
    assert_eq!(
        (clip.x0, clip.x1, clip.y0, clip.y1),
        (20.0, 40.0, 17.0, 27.0)
    );
    layout.columns.push(MeasureColumn {
        page: 1,
        system_index: 2,
        column_index: 0,
        x0: 40.0,
        x1: 60.0,
        measure_start: Some(2),
        measure_end: Some(2),
    });
    let regions = crop_regions(
        &layout,
        &CropQuery {
            page: Some(1),
            system_index: None,
            measure_range: Some(MeasureRange { start: 1, end: 2 }),
            staff: None,
            padding_staff_spaces: 2.0,
        },
    )
    .unwrap();
    assert_eq!(regions[0].clip_bounds.len(), 2);
    assert_eq!(
        (regions[0].clip_bounds[1].x0, regions[0].clip_bounds[1].x1),
        (40.0, 60.0)
    );
}

#[test]
fn invalid_pages_whitespace_staff_gaps_and_off_page_clicks_are_no_hit() {
    let (source, pages) = rendered("polyphonic-pages");
    let (index, layout) = layout(&source, &pages);
    let p = &layout.pages[0];
    let c = &layout.columns[0];
    let sys = &p.systems[0];
    let x = (c.x0 + c.x1) / 2.;
    let y = (sys.staves[0].top + sys.staves[0].bot) / 2.;
    for (page, x, y) in [
        (999, x, y),
        (1, -1000., y),
        (1, 1000., y),
        (1, x, 0.),
        (1, x, (sys.staves[0].bot + sys.staves[1].top) / 2.),
    ] {
        assert_eq!(
            point(&index, &layout, page, x, y).capability,
            LocationCapability::None,
            "{page},{x},{y}"
        );
    }
    let changed = build_index(&(source + "\n% changed"));
    assert_eq!(
        locate(&changed, &layout, &LocateQuery::Point { page: 1, x, y })
            .unwrap_err()
            .code,
        ErrorCode::StaleSelection
    );
}

#[test]
fn all_native_pages_have_explicit_capability_and_probe_anchors_map_to_original_bytes() {
    let manifest: Value = serde_json::from_str(&text("rendered/manifest.json")).unwrap();
    for f in manifest.as_array().unwrap() {
        let id = f["id"].as_str().unwrap();
        let (source, pages) = rendered(id);
        let (_, layout) = layout(&source, &pages);
        assert_eq!(layout.pages.len(), pages.len());
        for p in &layout.pages {
            if matches!(id, "chordmode") {
                continue;
            }
            assert_ne!(
                p.capability,
                LocationCapability::None,
                "{id}: {:?}",
                p.reason
            );
            for a in p
                .elements
                .iter()
                .filter_map(|e| e.anchor.as_ref())
                .filter(|a| a.byte.is_some())
            {
                let b = a.byte.unwrap();
                assert!(source.is_char_boundary(b));
                let pos = SourceMap::new(&source).position(b).unwrap();
                assert_eq!(pos.line, a.line);
                assert_eq!(pos.column - 1, a.char_offset);
            }
        }
    }
}

#[test]
fn a_failed_middle_page_requires_anchor_evidence_before_numbering_resumes() {
    let (source, pages) = rendered("polyphonic-pages");
    let index = build_index(&source);
    let broken = "<svg viewBox=\"0 0 100 100\"><g>";
    let layout = build_layout(
        &index,
        &[
            SvgPage {
                page: 1,
                svg: &pages[0],
            },
            SvgPage {
                page: 2,
                svg: broken,
            },
            SvgPage {
                page: 3,
                svg: &pages[1],
            },
        ],
    )
    .unwrap();
    assert_eq!(layout.pages[1].capability, LocationCapability::None);
    assert!(layout.reason.is_some());
    assert_eq!(
        layout
            .columns
            .iter()
            .filter(|c| c.page == 3)
            .map(|c| c.measure_start)
            .collect::<Vec<_>>(),
        vec![Some(3), Some(4)]
    );
    let no_anchors = pages[1].replace("textedit:", "opaque:");
    let layout = build_layout(
        &index,
        &[
            SvgPage {
                page: 1,
                svg: broken,
            },
            SvgPage {
                page: 2,
                svg: &no_anchors,
            },
        ],
    )
    .unwrap();
    assert!(layout.columns.iter().all(|c| c.measure_start.is_none()));
    assert_eq!(layout.pages[1].capability, LocationCapability::AnchorOnly);
}

#[test]
fn xml_transforms_paths_and_anomalies_have_checked_results() {
    assert_eq!(
        path_bbox("M 10 10 l 2 3 C 9 20 20 9 30 30 z").unwrap(),
        BBox {
            x0: 9.,
            y0: 9.,
            x1: 30.,
            y1: 30.
        }
    );
    assert!(path_bbox("M 0 0 A 1 1 0 0 0 4 4").is_err());
    assert!(path_bbox("M 0").is_err());
    assert!(path_bbox("M 1e999 2").is_err());
    let source = "Music = { c'1 | } \\score { \\new Staff \\Music }";
    let index = build_index(source);
    let simple="<svg viewBox='0 0 100 100'><g transform='translate(10 20) scale(2,-2)'><a href='textedit:///score.ly:1:10:11'><path d='M 1 2 L 3 4'/></a></g></svg>";
    // No staff lines means no measure layout, even though the XML itself is valid.
    assert_ne!(
        build_layout(
            &index,
            &[SvgPage {
                page: 1,
                svg: simple
            }]
        )
        .unwrap()
        .pages[0]
            .capability,
        LocationCapability::Measure
    );
    for svg in [
        "",
        "<svg/>",
        "<svg viewBox='0 0 100 100'><g></svg>",
        "<svg viewBox='0 0 100 100'><g transform='rotate(2, 4)'/></svg>",
        "<!DOCTYPE svg><svg viewBox='0 0 1 1'/>",
        "<svg viewBox='0 0 NaN 100'/>",
    ] {
        let layout = build_layout(&index, &[SvgPage { page: 1, svg }]).unwrap();
        assert_eq!(
            layout.pages[0].capability,
            LocationCapability::None,
            "{svg}"
        );
        assert!(layout.pages[0].reason.is_some());
    }
    assert!(build_layout(
        &index,
        &[SvgPage {
            page: 0,
            svg: simple
        }]
    )
    .is_err());
}

#[test]
fn referenced_staff_context_maps_to_page_geometry() {
    let source = r#"
music = { c'1 | }
staff = \context Staff << \context Voice = "part" \music >>
\score { \staff }
"#;
    let mut svg = String::from("<svg viewBox='0 0 100 100'>");
    for y in 10..=14 {
        svg += &format!("<line x1='10' x2='50' y1='{y}' y2='{y}'/>");
    }
    svg += "</svg>";
    let index = build_index(source);
    let result = build_layout(&index, &[SvgPage { page: 1, svg: &svg }]).unwrap();
    assert_eq!(result.pages[0].systems.len(), 1);
    assert_eq!(result.pages[0].systems[0].staves.len(), 1);
    assert!(result.pages[0].error.is_none());
}

#[test]
fn normalized_ts_geometry_agrees_for_supported_two_staff_pages() {
    #[derive(serde::Deserialize)]
    struct Observed {
        pages: Vec<OldPage>,
    }
    #[derive(serde::Deserialize)]
    struct OldPage {
        page: u32,
        #[serde(flatten)]
        layout: Value,
    }
    let old: Observed = serde_json::from_str(&text("analysis/geometry.json")).unwrap();
    let (source, pages) = rendered("polyphonic-pages");
    let (_, actual) = layout(&source, &pages);
    for (page, expected) in actual.pages.iter().zip(&old.pages) {
        assert_eq!(page.page, expected.page);
        assert!((page.staff_space - expected.layout["staffSpace"].as_f64().unwrap()).abs() < 1e-6);
        for (sys, old) in page
            .systems
            .iter()
            .zip(expected.layout["systems"].as_array().unwrap())
        {
            assert_eq!(
                sys.bar_xs,
                old["barXs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|n| n.as_f64().unwrap())
                    .collect::<Vec<_>>()
            );
            for (staff, old) in sys.staves.iter().zip(old["staffs"].as_array().unwrap()) {
                for (n, key) in [
                    (staff.top, "top"),
                    (staff.bot, "bot"),
                    (staff.x0, "x0"),
                    (staff.x1, "x1"),
                ] {
                    assert!((n - old[key].as_f64().unwrap()).abs() < 0.001);
                }
            }
        }
    }
}

#[test]
fn nested_transform_and_anchor_stacks_preserve_geometry_and_restore_context() {
    let source = "Music = { c'1 | } \\score { \\new Staff \\Music }";
    let byte = source.find("c'1").unwrap();
    let mut svg =
        "<svg viewBox='0 0 100 100'><g transform='translate(10 20) scale(2)'>".to_string();
    for y in 0..5 {
        svg += &format!("<line x1='0' x2='10' y1='{y}' y2='{y}'/>");
    }
    svg += "<rect x='0' y='0' width='.1' height='4'/><rect x='10' y='0' width='.1' height='4'/>";
    svg+=&format!("<a href='textedit:///a&amp;b/score.ly:1:{byte}:{}'><g transform='translate(1 1)'><path d='M 0 0 L 1 1' transform='scale(1 -1)'/></g></a><path d='M 3 2 L 4 3'/></g></svg>",byte+1);
    let (_, layout) = layout(source, &[svg]);
    let page = &layout.pages[0];
    assert_eq!(page.capability, LocationCapability::Measure, "{layout:?}");
    assert_eq!(page.systems[0].staves[0].top, 20.);
    assert_eq!(page.systems[0].staves[0].bot, 28.);
    let paths: Vec<_> = page.elements.iter().filter(|e| e.kind == "path").collect();
    assert_eq!(
        paths[0].bbox,
        BBox {
            x0: 12.,
            y0: 20.,
            x1: 14.,
            y1: 22.
        }
    );
    assert_eq!(paths[0].anchor.as_ref().unwrap().byte, Some(byte));
    assert!(paths[0].anchor.as_ref().unwrap().href.contains("a&b"));
    assert!(paths[1].anchor.is_none());
}

#[test]
fn circles_and_ellipses_keep_transformed_page_geometry() {
    let source = "Music = { c'1 | } \\score { \\new Staff \\Music }";
    let byte = source.find("c'1").unwrap();
    let mut svg =
        "<svg viewBox='0 0 100 100'><g transform='translate(10 20) scale(2,-2)'>".to_string();
    for y in 0..5 {
        svg += &format!("<line x1='0' x2='10' y1='{y}' y2='{y}'/>");
    }
    svg += "<rect x='0' y='0' width='.1' height='4'/><rect x='10' y='0' width='.1' height='4'/>";
    svg += &format!(
        "<a href='textedit:///score.ly:1:{byte}:{}'><circle cx='1' cy='2' r='3'/></a>",
        byte + 1
    );
    svg += "<g transform='translate(30 20)'><ellipse cx='1' cy='2' rx='3' ry='1'/></g></g></svg>";

    let (_, layout) = layout(source, &[svg]);
    let page = &layout.pages[0];
    assert_eq!(page.capability, LocationCapability::Measure, "{layout:?}");
    assert_eq!(
        page.elements
            .iter()
            .find(|element| element.kind == "circle")
            .unwrap()
            .bbox,
        BBox {
            x0: 6.,
            y0: 10.,
            x1: 18.,
            y1: 22.
        }
    );
    assert_eq!(
        page.elements
            .iter()
            .find(|element| element.kind == "ellipse")
            .unwrap()
            .bbox,
        BBox {
            x0: 66.,
            y0: -26.,
            x1: 78.,
            y1: -22.
        }
    );
}

#[test]
fn whole_staff_stems_do_not_create_duplicate_source_measures() {
    let source = "Music = { c'4 d'4 e'4 f'4 | g'1 | } \\score { \\new Staff \\Music }";
    let first = source.find("c'4").unwrap();
    let second = source.find("e'4").unwrap();
    let last = source.find("g'1").unwrap();
    let mut svg = "<svg viewBox='0 0 100 100'>".to_string();
    for y in 10..15 {
        svg += &format!("<line x1='10' x2='50' y1='{y}' y2='{y}'/>");
    }
    for x in [10, 20, 30, 50] {
        svg += &format!("<rect x='{x}' y='10' width='.13' height='4'/>");
    }
    for (x, byte) in [(15, first), (25, second), (40, last)] {
        svg += &format!(
            "<a href='textedit:///score.ly:1:{byte}:{}'><path d='M {x} 12 l 1 1'/></a>",
            byte + 1
        );
    }
    svg += "</svg>";
    let (_, layout) = layout(source, &[svg]);
    assert_eq!(
        layout
            .columns
            .iter()
            .map(|c| (c.column_index, c.measure_start, c.x0, c.x1))
            .collect::<Vec<_>>(),
        vec![(0, Some(1), 10., 30.), (1, Some(2), 30., 50.)]
    );
}

#[test]
fn decoration_aliases_and_markup_commands_keep_measure_mapping() {
    let source = r#"
D = \tweak Stem.direction #DOWN \etc
U = \tweak Stem.direction #UP \etc
Music = {
  \mark \markup \square A \U c'4 d'4 \change Staff = "1" |
  \D e'4 f'4 |
}
\score { \new Staff \Music }
"#;
    let first = source.find("c'4").unwrap();
    let second = source.find("e'4").unwrap();
    let mut svg = "<svg viewBox='0 0 100 100'>".to_string();
    for y in 10..15 {
        svg += &format!("<line x1='10' x2='50' y1='{y}' y2='{y}'/>");
    }
    for x in [10, 30, 50] {
        svg += &format!("<rect x='{x}' y='10' width='.13' height='4'/>");
    }
    for (x, byte) in [(15, first), (40, second)] {
        svg += &format!(
            "<a href='textedit:///score.ly:1:{byte}:{}'><path d='M {x} 12 l 1 1'/></a>",
            byte + 1
        );
    }
    svg += "</svg>";
    let (index, layout) = layout(source, &[svg]);
    assert_eq!(
        layout.pages[0].capability,
        LocationCapability::Measure,
        "{layout:?}"
    );
    assert_eq!(
        layout
            .columns
            .iter()
            .map(|column| (column.measure_start, column.measure_end))
            .collect::<Vec<_>>(),
        vec![(Some(1), Some(1)), (Some(2), Some(2))]
    );
    assert_eq!(
        point(&index, &layout, 1, 20., 12.).region.unwrap().locator,
        Locator {
            staff_index: 0,
            measure_start: 1,
            measure_end: 1,
            voice: None,
        }
    );
}

#[test]
fn malformed_and_unsupported_svg_are_distinct_structured_errors() {
    let index = build_index("Music={c'1 |} \\score{\\new Staff \\Music}");
    for (svg, code) in [
        ("<svg viewBox='0 0 100 100'><g>", ErrorCode::InvalidInput),
        (
            "<svg viewBox='0 0 100 100'><g transform='skewX(3)'/></svg>",
            ErrorCode::UnsupportedSource,
        ),
    ] {
        let layout = build_layout(&index, &[SvgPage { page: 1, svg }]).unwrap();
        assert_eq!(layout.pages[0].error.as_ref().unwrap().code, code);
    }
}

#[path = "layout/comparison.rs"]
mod comparison;

#[test]
fn unsupported_subtrees_keep_sibling_anchors_without_inventing_measures() {
    let svg = r#"<svg viewBox="0 0 100 140">
        <g transform="translate(10 20)">
            <g transform="skewX(10)"><g><rect width="50" height="50"/></g></g>
            <path d="M0 0 A 5 5 0 0 0 10 10"/>
            <use href='#shape'/>
            <a href="textedit:///score.ly:1:2:3"><rect width="3" height="4"/></a>
        </g>
    </svg>"#;
    let (_, layout) = layout("{ c'1 }", &[svg.into()]);
    let page = &layout.pages[0];
    assert_eq!(page.view_box.unwrap().y1, 140.);
    assert_eq!(page.capability, LocationCapability::AnchorOnly);
    assert_eq!(page.elements.len(), 1);
    assert_eq!(page.elements[0].bbox.x0, 10.);
    assert_eq!(page.elements[0].anchor.as_ref().unwrap().byte, Some(2));
    assert!(page
        .reason
        .as_ref()
        .unwrap()
        .contains("unsupported SVG transform"));
    assert!(layout.columns.is_empty());
}
