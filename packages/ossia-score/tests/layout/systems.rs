use super::*;

fn object(kind: &str, staff_index: usize, y: f64) -> SvgObject {
    SvgObject {
        note: None,
        timing: None,
        ornament: None,
        kind: kind.into(),
        bbox: BBox {
            x0: 20.,
            y0: y,
            x1: 21.5,
            y1: y + 1.,
        },
        span: None,
        staff_index: Some(staff_index),
        hit_only: false,
        graphic_id: None,
        owners: Vec::new(),
        related: Vec::new(),
    }
}

#[test]
fn normalize_staff_indices_skips_chord_names_and_preserves_source_order() {
    let mut first = [
        object("ChordName", 0, 5.),
        object("MultiMeasureRest", 3, 12.),
        object("Clef", 3, 12.),
    ];
    let mut second = [
        object("NoteHead", 1, 12.),
        object("ChordName", 2, 17.),
        object("TabNoteHead", 4, 22.),
    ];
    normalize_staff_indices([first.as_mut_slice(), second.as_mut_slice()].into_iter(), 3);
    assert_eq!(first.map(|o| o.staff_index), [None, Some(1), Some(1)]);
    assert_eq!(second.map(|o| o.staff_index), [Some(0), None, Some(2)]);
}

#[test]
fn normalize_staff_indices_leaves_incomplete_or_excess_ids_unchanged() {
    for count in [1, 3] {
        let mut objects = [object("BarLine", 1, 12.), object("Rest", 3, 22.)];
        normalize_staff_indices(std::iter::once(objects.as_mut_slice()), count);
        assert_eq!(objects.map(|o| o.staff_index), [Some(1), Some(3)]);
    }
}

#[test]
fn ledger_line_notes_keep_their_system() {
    let lines = (16..=20)
        .rev()
        .map(|y| SvgElement {
            kind: "line".into(),
            bbox: BBox {
                x0: 10.,
                y0: y as f64,
                x1: 50.,
                y1: y as f64,
            },
            anchor: None,
        })
        .collect::<Vec<_>>();
    let note = object("NoteHead", 0, 21.5);
    let (staff_space, systems) = systems(&lines, &[note], &[StaffKind::Notation], false).unwrap();
    assert_eq!(staff_space, 1.);
    assert_eq!(systems.len(), 1);
    assert_eq!(systems[0].staves.len(), 1);
    assert_eq!((systems[0].top, systems[0].bot), (16., 20.));
}

#[test]
fn staff_ids_outside_the_system_group_fall_back_to_geometry() {
    let lines = (10..=14)
        .chain(20..=24)
        .chain(40..=44)
        .chain(50..=54)
        .map(|y| SvgElement {
            kind: "line".into(),
            bbox: BBox {
                x0: 10.,
                y0: y as f64,
                x1: 90.,
                y1: y as f64,
            },
            anchor: None,
        })
        .collect::<Vec<_>>();
    let notes = [object("NoteHead", 2, 21.5), object("NoteHead", 3, 51.5)];
    let (_, systems) = systems(
        &lines,
        &notes,
        &[StaffKind::Notation, StaffKind::Notation],
        false,
    )
    .unwrap();
    assert_eq!(systems.len(), 2);
}

#[test]
fn short_tuplet_brackets_near_staff_lines_do_not_hide_staves() {
    let mut lines = (10..=14)
        .chain(25..=29)
        .map(|y| SvgElement {
            kind: "line".into(),
            bbox: BBox {
                x0: 8.,
                y0: y as f64,
                x1: 108.,
                y1: y as f64,
            },
            anchor: None,
        })
        .collect::<Vec<_>>();
    lines.push(SvgElement {
        kind: "line".into(),
        bbox: BBox {
            x0: 40.,
            y0: 23.6,
            x1: 45.4,
            y1: 23.6,
        },
        anchor: None,
    });
    let (_, systems) = systems(
        &lines,
        &[],
        &[StaffKind::Notation, StaffKind::Notation],
        false,
    )
    .unwrap();
    assert_eq!(systems.len(), 1);
    assert_eq!(
        (systems[0].staves[1].top, systems[0].staves[1].bot),
        (25., 29.)
    );
}

#[test]
fn single_line_drum_staves_extend_the_system_and_keep_bar_height() {
    let mut lines: Vec<_> = (10..=14)
        .chain([21, 30])
        .map(|y| SvgElement {
            kind: "line".into(),
            bbox: BBox {
                x0: 10.,
                y0: y as f64,
                x1: 90.,
                y1: y as f64,
            },
            anchor: None,
        })
        .collect();
    lines.push(SvgElement {
        kind: "rect".into(),
        bbox: BBox {
            x0: 10.,
            y0: 10.,
            x1: 10.1,
            y1: 30.,
        },
        anchor: None,
    });
    let bars = [12., 21., 30.]
        .into_iter()
        .enumerate()
        .map(|(i, y)| {
            let mut bar = object("BarLine", i, y - 1.);
            bar.bbox.y1 = y + 1.;
            bar.bbox.x0 = 89.8;
            bar.bbox.x1 = 90.;
            bar
        })
        .collect::<Vec<_>>();
    let (_, rows) = systems(
        &lines,
        &bars,
        &[
            StaffKind::Notation,
            StaffKind::Percussion,
            StaffKind::Percussion,
        ],
        false,
    )
    .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].staves.len(), 3);
    assert_eq!(rows[0].bot, 31.);
}

#[test]
fn isolated_drum_line_needs_a_matching_percussion_bar() {
    let rule = SvgElement {
        kind: "line".into(),
        bbox: BBox {
            x0: 10.,
            y0: 12.,
            x1: 21.5,
            y1: 12.,
        },
        anchor: None,
    };
    let mut bar = object("BarLine", 0, 11.);
    bar.bbox.y1 = 13.;
    let lines = [rule];
    let bars = [bar];
    let (space, rows) = systems(&lines, &bars, &[StaffKind::Percussion], false).unwrap();
    assert_eq!(space, 1.);
    assert_eq!((rows[0].top, rows[0].bot), (11., 13.));
    assert!(systems(&lines, &bars, &[StaffKind::Notation], false).is_err());
    assert!(systems(&lines, &[], &[StaffKind::Percussion], false).is_err());
}

#[test]
fn opening_barline_after_anchored_prefix_does_not_create_leading_column() {
    let mut elements = (10..=14)
        .map(|y| SvgElement {
            kind: "line".into(),
            bbox: BBox {
                x0: 8.,
                y0: y as f64,
                x1: 90.,
                y1: y as f64,
            },
            anchor: None,
        })
        .collect::<Vec<_>>();
    // Explicit clef/key/time commands produce anchored SVG elements before an opening repeat bar.
    elements.push(SvgElement {
        kind: "path".into(),
        bbox: BBox {
            x0: 15.,
            y0: 10.,
            x1: 17.,
            y1: 14.,
        },
        anchor: Some(crate::SourceAnchor {
            href: "textedit://score.ly:1:1:1".into(),
            line: 1,
            column: 1,
            char_offset: 1,
            byte: Some(0),
        }),
    });
    let mut time_sig = object("TimeSignature", 0, 10.);
    time_sig.bbox = BBox {
        x0: 15.,
        y0: 10.,
        x1: 17.,
        y1: 14.,
    };
    let mut opening_bar = object("BarLine", 0, 10.);
    opening_bar.bbox = BBox {
        x0: 18.,
        y0: 10.,
        x1: 20.,
        y1: 14.,
    };
    let mut end_bar = object("BarLine", 0, 10.);
    end_bar.bbox = BBox {
        x0: 50.,
        y0: 10.,
        x1: 50.2,
        y1: 14.,
    };
    let mut note = object("NoteHead", 0, 12.);
    note.bbox = BBox {
        x0: 22.,
        y0: 12.,
        x1: 23.3,
        y1: 13.,
    };
    let (_, rows) = systems(
        &elements,
        &[time_sig, opening_bar, end_bar, note],
        &[StaffKind::Notation],
        false,
    )
    .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].bar_xs, vec![18., 50.]);
}

#[test]
fn jianpu_staff_fitting_includes_multi_measure_rests_and_scripts() {
    let mut staff_marker = object("JianpuStaff", 0, 10.);
    staff_marker.bbox = BBox {
        x0: 8.,
        y0: 5.,
        x1: 60.,
        y1: 25.,
    };
    let mut bar = object("BarLine", 0, 13.6);
    bar.bbox = BBox {
        x0: 50.,
        y0: 13.6,
        x1: 50.2,
        y1: 16.4,
    };
    let mut mmr = object("MultiMeasureRest", 0, 12.2);
    mmr.bbox = BBox {
        x0: 20.,
        y0: 12.2,
        x1: 42.,
        y1: 16.0,
    };
    let mut fermata = object("MultiMeasureRestScript", 0, 10.5);
    fermata.bbox = BBox {
        x0: 30.,
        y0: 10.5,
        x1: 32.,
        y1: 11.7,
    };
    let (_, rows) = systems(
        &[],
        &[staff_marker, bar, mmr, fermata],
        &[StaffKind::Notation],
        true,
    )
    .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].top, rows[0].bot), (10., 16.5));
}

#[test]
fn connector_and_aligned_bars_locate_a_staff_without_rules() {
    let mut lines = (10..=15)
        .map(|y| SvgElement {
            kind: "line".into(),
            bbox: BBox {
                x0: 10.,
                y0: y as f64,
                x1: 50.,
                y1: y as f64,
            },
            anchor: None,
        })
        .collect::<Vec<_>>();
    let mut bars = vec![object("BarLine", 0, 12.), object("BarLine", 1, 24.)];
    for bar in &mut bars {
        bar.bbox.x0 = 49.9;
        bar.bbox.x1 = 50.;
    }
    bars.push(object("TabNoteHead", 0, 13.));
    bars.push(object("NoteHead", 1, 24.));
    let kinds = [StaffKind::Tablature, StaffKind::Notation];
    let (_, separate) = systems(&lines, &bars, &kinds, false).unwrap();
    assert_eq!(separate[0].staves.len(), 1);
    lines.push(SvgElement {
        kind: "rect".into(),
        bbox: BBox {
            x0: 10.,
            y0: 10.,
            x1: 10.1,
            y1: 26.,
        },
        anchor: None,
    });
    let (_, joined) = systems(&lines, &bars, &kinds, false).unwrap();
    assert_eq!(joined.len(), 1);
    assert_eq!(joined[0].staves.len(), 2);
    assert_eq!(joined[0].staff(1).unwrap().top, 24.);
    assert_eq!(joined[0].bot, 25.);
}
