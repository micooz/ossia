use ossia_score::*;

#[test]
fn music_identity_ignores_annotations_but_rejects_music_changes() {
    let base = "\\score { \\new Staff { c'4 d'4 | e'2 | } \\layout {} }";
    let annotated = "\\score { \\new Staff { c'4^\\markup { \"I\" } d'4 | e'2 | } \\layout {} }";
    let changed = "\\score { \\new Staff { c'4 f'4 | e'2 | } \\layout {} }";
    let base = music_identity(base);
    assert!(base.reliable);
    assert_eq!(base, music_identity(annotated));
    assert_ne!(base, music_identity(changed));

    let piano = "upper = { c'1 | } lower = { c1 | } \\score { \\new PianoStaff << \\new Staff = \"upper\" \\upper \\new Staff = \"lower\" \\lower >> \\layout { } }";
    let chords = "upper = { c'1 | } lower = { c1 | } \\score { \\new PianoStaff << \\new Staff = \"upper\" << \\new ChordNames \\with { \\remove \"Staff_performer\" } \\chordmode { c1 } \\upper >> \\new Staff = \"lower\" \\lower >> \\layout { \\context { \\Staff \\override StaffSymbol.line-count = #5 } } }";
    let piano = music_identity(piano);
    assert!(piano.reliable);
    assert_eq!(piano, music_identity(chords));
}
use ossia_types::{AnalysisStatus, QuarterTime};

fn smf(events: &[u8], format: u16, division: u16) -> Vec<u8> {
    let mut out = b"MThd\0\0\0\x06".to_vec();
    out.extend(format.to_be_bytes());
    out.extend(1u16.to_be_bytes());
    out.extend(division.to_be_bytes());
    out.extend(b"MTrk");
    out.extend(((events.len() + 4) as u32).to_be_bytes());
    out.extend(events);
    out.extend([0, 0xff, 0x2f, 0]);
    out
}
#[test]
fn releases_zero_velocity_and_running_status_have_exact_times() {
    let midi = parse_midi(&smf(
        &[0, 0x90, 60, 80, 96, 60, 0, 0, 0x90, 62, 80, 96, 0x80, 62, 0],
        0,
        96,
    ))
    .unwrap();
    let report = analyze_performance(&midi);
    assert_eq!(report.status, AnalysisStatus::Complete);
    assert_eq!(report.notes.len(), 2);
    assert_eq!(report.notes[1].start, Some(QuarterTime::new(1, 1).unwrap()));
    assert!(report
        .notes
        .iter()
        .all(|n| n.duration == Some(QuarterTime::new(1, 1).unwrap())));
}
#[test]
fn overlapping_and_unreleased_notes_do_not_claim_duration() {
    for events in [
        vec![0, 0x90, 60, 80],
        vec![0, 0x90, 60, 80, 1, 60, 80, 1, 60, 0, 1, 60, 0],
    ] {
        let report = analyze_performance(&parse_midi(&smf(&events, 0, 96)).unwrap());
        assert_eq!(report.status, AnalysisStatus::Partial);
        assert!(report.notes.iter().all(|n| n.duration.is_none()));
    }
}
#[test]
fn unsupported_timebases_keep_pitches_without_quarter_times() {
    for (format, division) in [(2, 96), (0, 0xe728)] {
        let report = analyze_performance(
            &parse_midi(&smf(&[0, 0x90, 60, 80, 96, 60, 0], format, division)).unwrap(),
        );
        assert_eq!(report.notes[0].pitch, 60);
        assert_eq!(report.notes[0].start, None);
        assert_eq!(report.status, AnalysisStatus::Partial);
    }
}

#[test]
fn midi_time_signatures_assign_performance_measures_without_guessing() {
    let events = [
        0, 0xff, 0x58, 0x04, 0x04, 0x02, 0x18, 0x08, 0, 0x90, 60, 80, 96, 0x80, 60, 0, 0x82, 0x20,
        0x90, 62, 80, 96, 0x80, 62, 0,
    ];
    let report = analyze_performance(&parse_midi(&smf(&events, 0, 96)).unwrap());
    assert_eq!(report.measure_status, AnalysisStatus::Complete);
    assert_eq!(report.measure_reason, None);
    assert_eq!(report.notes[0].measure, Some(1));
    assert_eq!(report.notes[1].measure, Some(2));
    assert_eq!(report.notes[0].pitch_name, "C4");

    let no_meter =
        analyze_performance(&parse_midi(&smf(&[0, 0x90, 60, 80, 96, 0x80, 60, 0], 0, 96)).unwrap());
    assert_eq!(no_meter.measure_status, AnalysisStatus::Unavailable);
    assert_eq!(no_meter.notes[0].measure, None);
    assert!(no_meter.measure_reason.is_some());
}

#[test]
fn midi_meter_changes_keep_cumulative_performance_measure_numbers() {
    let events = [
        0, 0xff, 0x58, 0x04, 0x04, 0x02, 0x18, 0x08, 0, 0x90, 60, 80, 96, 0x80, 60, 0, 0x82, 0x20,
        0xff, 0x58, 0x04, 0x03, 0x02, 0x18, 0x08, 0, 0x90, 62, 80, 96, 0x80, 62, 0, 0x81, 0x40,
        0x90, 64, 80, 96, 0x80, 64, 0,
    ];
    let report = analyze_performance(&parse_midi(&smf(&events, 0, 96)).unwrap());
    assert_eq!(report.measure_status, AnalysisStatus::Complete);
    assert_eq!(
        report
            .notes
            .iter()
            .map(|note| note.measure)
            .collect::<Vec<_>>(),
        vec![Some(1), Some(2), Some(3)]
    );
}

#[test]
fn partial_measures_can_be_invalidated_without_losing_performance_notes() {
    assert!(source_has_partial_measure(
        "\\score { \\new Staff { \\partial 4 c'4 | } }"
    ));
    assert!(!source_has_partial_measure(
        "\\score { \\new Staff { c'4 | } }"
    ));
    let events = [
        0, 0xff, 0x58, 0x04, 0x04, 0x02, 0x18, 0x08, 0, 0x90, 60, 80, 96, 0x80, 60, 0,
    ];
    let mut report = analyze_performance(&parse_midi(&smf(&events, 0, 96)).unwrap());
    invalidate_performance_measures(&mut report, "partial measure");
    assert_eq!(report.notes.len(), 1);
    assert_eq!(report.notes[0].measure, None);
    assert_eq!(report.measure_status, AnalysisStatus::Unavailable);
    assert_eq!(report.measure_reason.as_deref(), Some("partial measure"));
}
#[test]
fn source_counts_and_written_pitches_are_separate_from_performance() {
    let source = "\\header { title = \"中文\" } Unused = { r1 | } Music = { c4 d e f | g4 a b c' | } \\score { \\new Staff \\Music }";
    let report = analyze_source(source);
    assert_eq!(report.status, AnalysisStatus::Complete);
    assert_eq!(
        (report.note_tokens, report.voices, report.measures),
        (Some(8), Some(1), Some(2))
    );
    assert_eq!(
        report
            .events
            .iter()
            .flat_map(|e| e.pitches.clone())
            .collect::<Vec<_>>(),
        [48, 50, 52, 53, 55, 57, 59, 60]
    );
    let unsupported = analyze_source("\\score { \\new Staff \\unknownMusic }");
    assert_eq!(unsupported.voices, None);
    assert_eq!(unsupported.note_tokens, None);
    assert_eq!(unsupported.status, AnalysisStatus::Unavailable);
}

#[test]
fn drum_analysis_keeps_claps_and_vibraslaps_in_written_order() {
    for (source, keys, names) in [
        (
            r"\drums { bd4 hc sn hc | }",
            [36, 39, 38, 39],
            ["bd", "hc", "sn", "hc"],
        ),
        (
            r"\new DrumStaff \drummode { handclap4 vibs hc vibraslap | }",
            [39, 58, 39, 58],
            ["hc", "vibs", "hc", "vibs"],
        ),
    ] {
        let report = analyze_source(source);
        assert_eq!(report.status, AnalysisStatus::Complete, "{report:?}");
        assert_eq!(report.note_tokens, Some(4));
        assert_eq!(report.events.len(), 4);
        for ((event, key), name) in report.events.iter().zip(keys).zip(names) {
            assert_eq!(event.pitches, [key]);
            assert_eq!(event.unpitched.as_ref().unwrap()[0].id, name);
        }
    }
}

#[test]
fn drum_analysis_reports_percussion_outside_the_default_kit() {
    for (source, name, count, known) in [
        (r"\drums { bd4 tamb sn tamb | }", "tamb", 4, vec![36, 38]),
        (r"\drums { <bd triangle>1 | }", "triangle", 2, vec![36]),
        (r"\drums { <mar cl>2 bd }", "cl", 3, vec![36]),
        (
            r"hits = \drummode { boh1 | } \new DrumStaff \hits",
            "boh",
            1,
            vec![],
        ),
    ] {
        let report = analyze_source(source);
        assert_eq!(report.status, AnalysisStatus::Partial, "{report:?}");
        assert!(
            report.reasons.iter().any(|r| r.contains(name)),
            "{report:?}"
        );
        assert_eq!(report.note_tokens, Some(count));
        assert_eq!(
            report
                .events
                .iter()
                .flat_map(|e| &e.pitches)
                .copied()
                .collect::<Vec<_>>(),
            known
        );
    }
}

#[test]
fn rational_times_reduce_and_compare_without_float_rounding() {
    assert_eq!(
        QuarterTime::new(384, 384).unwrap(),
        QuarterTime::new(1, 1).unwrap()
    );
    assert!(QuarterTime::new(1, 2).unwrap().equivalent(QuarterTime {
        numerator: 2,
        denominator: 4
    }));
    assert!(QuarterTime::new(1, 0).is_err());
}

#[test]
fn fixed_pitch_assignments_keep_their_staff_identity() {
    let source = r"upper = \fixed c' { c4\pp }
lower = \fixed c { c4 }
\score { \new PianoStaff << \new Staff \upper \new Staff \lower >> }";
    let index = build_index(source);
    assert_eq!(index.staves[0].voices, ["upper"]);
    assert_eq!(index.staves[1].voices, ["lower"]);
    let analysis = analyze_source(source);
    assert!(analysis.events.is_empty());
    assert!(analysis
        .reasons
        .iter()
        .any(|reason| reason.contains(r"\fixed")));
}
