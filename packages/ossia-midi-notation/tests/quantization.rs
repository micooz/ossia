use crate::{quantize_notes, simplify_melody_gaps, NotationGrid, PerformanceNote, QuantizedNote};

#[test]
fn melody_short_gaps_are_inferred_without_changing_attacks_or_long_rests() {
    let note = |pitch, start_tick, end_tick| QuantizedNote {
        piano_staff: None,
        staccato: false,
        pitch,
        velocity: 90,
        start_tick,
        end_tick,
    };
    let mut notes = vec![
        note(60, 0, 240),
        note(62, 480, 600),
        note(64, 1440, 1680),
        note(64, 1920, 2160),
    ];
    assert_eq!(simplify_melody_gaps(&mut notes), 2);
    assert_eq!(
        notes
            .iter()
            .map(|n| (n.start_tick, n.end_tick))
            .collect::<Vec<_>>(),
        vec![(0, 480), (480, 600), (1440, 1920), (1920, 2160)]
    );
}

#[test]
fn melody_gap_simplification_refuses_polyphony_and_keeps_short_articulations() {
    let note = |pitch, start_tick, end_tick| QuantizedNote {
        piano_staff: None,
        staccato: false,
        pitch,
        velocity: 90,
        start_tick,
        end_tick,
    };
    let mut polyphonic = vec![note(60, 0, 480), note(64, 240, 360), note(65, 480, 720)];
    let original = polyphonic.clone();
    assert_eq!(simplify_melody_gaps(&mut polyphonic), 0);
    assert_eq!(polyphonic, original);
    let mut sustained = vec![note(48, 0, 1920), note(60, 240, 480), note(62, 720, 960)];
    let original = sustained.clone();
    assert_eq!(simplify_melody_gaps(&mut sustained), 0);
    assert_eq!(sustained, original);
    let mut staccato = vec![note(60, 0, 120), note(62, 480, 600)];
    assert_eq!(simplify_melody_gaps(&mut staccato), 0);
}

#[test]
fn maps_variable_tempo_and_resolves_same_pitch_collisions() {
    let grid = NotationGrid::new(vec![1.0, 1.5, 2.5], vec![0.0, 1.0, 2.0]).unwrap();
    assert_eq!(grid.position(0.5).unwrap(), -1.0);
    assert_eq!(grid.position(2.0).unwrap(), 1.5);
    assert_eq!(grid.position(3.5).unwrap(), 3.0);
    let note = |start_seconds, end_seconds| PerformanceNote {
        pitch: 60,
        velocity: 90,
        start_seconds,
        end_seconds,
    };
    let output = quantize_notes(&grid, &[note(0.9, 1.4), note(1.0, 1.6), note(1.5, 2.0)]).unwrap();
    assert_eq!(output.collisions, 1);
    assert_eq!(output.clamped_onsets, 1);
    assert_eq!(output.notes.len(), 2);
    assert_eq!(
        (output.notes[0].start_tick, output.notes[0].end_tick),
        (0, 480)
    );
    assert_eq!(
        (output.notes[1].start_tick, output.notes[1].end_tick),
        (480, 720)
    );
}

#[test]
fn reports_shortened_same_pitch_overlap() {
    let grid = NotationGrid::new(vec![0.0, 1.0], vec![0.0, 2.0]).unwrap();
    let note = |start_seconds, end_seconds| PerformanceNote {
        pitch: 60,
        velocity: 90,
        start_seconds,
        end_seconds,
    };
    let output = quantize_notes(&grid, &[note(0.0, 1.0), note(0.5, 1.5)]).unwrap();
    assert_eq!(output.truncated, 1);
    assert_eq!(output.collisions, 0);
    assert_eq!(output.notes[0].end_tick, output.notes[1].start_tick);
}

#[test]
fn nearby_repeated_attacks_use_finer_grid_instead_of_disappearing() {
    let grid = NotationGrid::new(vec![0.0, 1.0], vec![0.0, 2.0]).unwrap();
    let note = |start_seconds, end_seconds| PerformanceNote {
        pitch: 60,
        velocity: 90,
        start_seconds,
        end_seconds,
    };
    let output = quantize_notes(&grid, &[note(0.0, 0.03), note(0.06, 0.12)]).unwrap();
    assert_eq!(output.collisions, 0);
    assert_eq!(output.notes.len(), 2);
    assert!(output.notes[0].start_tick < output.notes[1].start_tick);
}

#[test]
fn identical_attacks_remain_reported_when_finer_grid_cannot_separate_them() {
    let grid = NotationGrid::new(vec![0.0, 1.0], vec![0.0, 2.0]).unwrap();
    let note = PerformanceNote {
        pitch: 60,
        velocity: 90,
        start_seconds: 0.0,
        end_seconds: 0.5,
    };
    let output = quantize_notes(&grid, &[note, note]).unwrap();
    assert_eq!(output.collisions, 1);
    assert_eq!(output.notes.len(), 1);
}

#[test]
fn very_fast_attacks_can_use_a_sixty_fourth_note_grid() {
    let grid = NotationGrid::new(vec![0.0, 1.0], vec![0.0, 2.0]).unwrap();
    let note = |start_seconds, end_seconds| PerformanceNote {
        pitch: 60,
        velocity: 90,
        start_seconds,
        end_seconds,
    };
    let output = quantize_notes(&grid, &[note(0.0, 0.01), note(0.03, 0.06)]).unwrap();
    assert_eq!(output.collisions, 0);
    assert_eq!(output.notes.len(), 2);
}

#[test]
fn rejects_invalid_grids_and_notes() {
    assert!(NotationGrid::new(vec![0.0, 0.0], vec![0.0, 1.0]).is_err());
    assert!(NotationGrid::new(vec![0.0, 1.0], vec![0.0, f64::NAN]).is_err());
    let grid = NotationGrid::new(vec![0.0, 1.0], vec![0.0, 1.0]).unwrap();
    assert!(quantize_notes(
        &grid,
        &[PerformanceNote {
            pitch: 60,
            velocity: 100,
            start_seconds: 1.0,
            end_seconds: 1.0,
        }]
    )
    .is_err());
}

fn piano_note(pitch: u8, start_tick: u64, end_tick: u64) -> QuantizedNote {
    QuantizedNote {
        piano_staff: None,
        staccato: false,
        pitch,
        velocity: 80,
        start_tick,
        end_tick,
    }
}

#[test]
fn piano_runs_join_short_gaps_and_overlaps_without_reordering_attacks() {
    let mut notes = [
        piano_note(48, 0, 1440),
        piano_note(60, 480, 600),
        piano_note(62, 240, 600),
        piano_note(64, 0, 120),
        piano_note(65, 720, 840),
    ];
    let mut expected = notes;
    expected[1].end_tick = 720;
    expected[2].end_tick = 480;
    expected[3].end_tick = 240;
    assert_eq!(super::simplify_piano_runs(&mut notes, false, &[]), 3);
    assert_eq!(notes, expected);
    assert_eq!(super::simplify_piano_runs(&mut notes, false, &[]), 0);
}

#[test]
fn piano_runs_preserve_fine_grid_articulations() {
    let mut notes = [
        piano_note(72, 0, 60),
        piano_note(72, 120, 180),
        piano_note(74, 240, 330),
        piano_note(76, 360, 480),
    ];
    let original = notes;
    assert_eq!(super::simplify_piano_runs(&mut notes, false, &[]), 0);
    assert_eq!(notes, original);
}

#[test]
fn named_hand_can_continue_across_middle_c() {
    let mut notes = [
        piano_note(59, 0, 120),
        piano_note(60, 240, 420),
        piano_note(61, 480, 600),
    ];
    let original = notes;
    assert_eq!(super::simplify_piano_runs(&mut notes, false, &[]), 0);
    assert_eq!(notes, original);
    assert_eq!(super::simplify_piano_runs(&mut notes, true, &[]), 2);
    assert_eq!(notes.map(|n| n.end_tick), [240, 480, 600]);
}

#[test]
fn piano_runs_require_unambiguous_single_attacks_on_the_same_staff() {
    let run = [
        piano_note(64, 240, 360),
        piano_note(65, 480, 840),
        piano_note(67, 720, 960),
    ];
    for extra in [
        piano_note(60, 0, 1200), // sustained voice
        piano_note(70, 240, 360),
        piano_note(62, 480, 600),
        piano_note(69, 720, 840),
        piano_note(69, 780, 900), // another attack before the overlap ends
    ] {
        let mut notes = [run[0], run[1], run[2], extra];
        let original = notes;
        assert_eq!(super::simplify_piano_runs(&mut notes, false, &[]), 0);
        assert_eq!(notes, original);
    }
}

#[test]
fn piano_runs_reject_irregular_spacing_long_rests_and_sustained_notes() {
    for (start, middle, last, release) in [
        (0, 240, 600, 120),
        (120, 360, 600, 240),
        (0, 480, 960, 240),
        (0, 240, 480, 480),
        (0, 240, 480, 60),
        (0, 360, 720, 240),
    ] {
        let mut notes = [
            piano_note(60, start, release),
            piano_note(62, middle, last - 120),
            piano_note(64, last, last + 120),
        ];
        let original = notes;
        assert_eq!(super::simplify_piano_runs(&mut notes, false, &[]), 0);
        assert_eq!(notes, original);
    }
}

#[test]
fn repeated_piano_attacks_write_one_voice_without_internal_rests_or_ties() {
    let mut notes = [
        piano_note(62, 0, 120),
        piano_note(62, 240, 600),
        piano_note(64, 480, 720),
    ];
    assert_eq!(super::simplify_piano_runs(&mut notes, false, &[]), 2);
    let xml = crate::write_musicxml(
        &notes,
        &[crate::TimeSignature {
            tick: 0,
            numerator: 3,
            denominator: 8,
        }],
    )
    .unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let upper: Vec<_> = doc
        .descendants()
        .filter(|n| {
            n.has_tag_name("note")
                && n.children()
                    .any(|c| c.has_tag_name("staff") && c.text() == Some("1"))
        })
        .collect();
    assert_eq!(upper.len(), 3);
    for note in upper {
        assert!(note.children().any(|c| c.has_tag_name("pitch")));
        assert!(note
            .children()
            .any(|c| c.has_tag_name("type") && c.text() == Some("eighth")));
        assert!(note
            .children()
            .any(|c| c.has_tag_name("voice") && c.text() == Some("1")));
        assert!(!note.children().any(|c| c.has_tag_name("tie")));
    }
}

#[test]
fn parallel_chords_share_a_rhythm_without_reordering_the_pitches() {
    let mut notes = [
        piano_note(60, 0, 120),
        piano_note(62, 240, 600),
        piano_note(63, 480, 720),
        piano_note(67, 0, 120),
        piano_note(69, 240, 600),
        piano_note(70, 480, 720),
    ];
    let mut expected = notes;
    for i in [0, 3] {
        expected[i].end_tick = 240;
        expected[i + 1].end_tick = 480;
    }
    assert_eq!(super::simplify_piano_runs(&mut notes, false, &[]), 4);
    assert_eq!(notes, expected);
    assert_eq!(super::simplify_piano_runs(&mut notes, false, &[]), 0);
}

#[test]
fn alternating_notes_across_the_staff_split_keep_their_short_values() {
    let mut notes = [
        piano_note(55, 0, 120),
        piano_note(62, 120, 240),
        piano_note(58, 240, 360),
        piano_note(64, 360, 480),
        piano_note(57, 480, 600),
        piano_note(62, 600, 720),
    ];
    let original = notes;
    assert_eq!(super::simplify_piano_runs(&mut notes, false, &[]), 0);
    assert_eq!(notes, original);
}

#[test]
fn chord_runs_preserve_independent_releases_changes_of_shape_and_leaps() {
    let run = [
        piano_note(64, 0, 120),
        piano_note(68, 0, 120),
        piano_note(65, 240, 360),
        piano_note(69, 240, 360),
        piano_note(67, 480, 600),
        piano_note(71, 480, 600),
    ];
    for (index, changed) in [
        (0, piano_note(64, 0, 240)),
        (3, piano_note(69, 240, 480)),
        (4, piano_note(67, 480, 720)),
        (1, piano_note(67, 0, 120)),
        (2, piano_note(66, 240, 360)),
    ] {
        let mut notes = run;
        notes[index] = changed;
        let original = notes;
        assert_eq!(super::simplify_piano_runs(&mut notes, false, &[]), 0);
        assert_eq!(notes, original);
    }
    let mut leap = run;
    leap[4].pitch += 5;
    leap[5].pitch += 5;
    assert_eq!(super::simplify_piano_runs(&mut leap, false, &[]), 0);
}

#[test]
fn an_independent_running_voice_does_not_block_chord_repetitions() {
    let mut notes = [
        piano_note(48, 0, 120),
        piano_note(55, 0, 120),
        piano_note(48, 240, 360),
        piano_note(55, 240, 360),
        piano_note(48, 480, 600),
        piano_note(55, 480, 600),
        piano_note(72, 120, 240),
        piano_note(71, 240, 360),
        piano_note(72, 360, 480),
    ];
    let mut expected = notes;
    for note in &mut expected[..4] {
        note.end_tick += 120;
    }
    assert_eq!(super::simplify_piano_runs(&mut notes, false, &[]), 4);
    assert_eq!(notes, expected);
}

fn quantize_piano(
    grid: &NotationGrid,
    input: &[PerformanceNote],
    pedal: &[crate::PerformancePedal],
    single_hand: bool,
) -> Result<(crate::QuantizedNotes, usize), ossia_types::AppError> {
    super::quantize_piano_performance(
        grid,
        input,
        pedal,
        single_hand.then_some(0),
        &[crate::TimeSignature {
            tick: 0,
            numerator: 4,
            denominator: 4,
        }],
        0,
    )
}

fn accented_line() -> Vec<PerformanceNote> {
    [0, 1, 2]
        .into_iter()
        .flat_map(|i| {
            let start = f64::from(i) * 0.25;
            [(48 + i, 50, 0.11), (72 + i, 80, 0.08)].map(|(pitch, velocity, length)| {
                PerformanceNote {
                    pitch,
                    velocity,
                    start_seconds: start,
                    end_seconds: start + length,
                }
            })
        })
        .collect()
}

#[test]
fn detached_foreground_restores_short_playback_without_shortening_written_notes() {
    let grid = NotationGrid::new(vec![0.0, 1.0], vec![0.0, 2.0]).unwrap();
    let mut input = accented_line();
    input.reverse();
    let (out, changed) = quantize_piano(&grid, &input, &[], false).unwrap();
    assert_eq!(changed, 4);
    let marks: Vec<_> = out
        .notes
        .iter()
        .filter(|n| n.staccato)
        .map(|n| n.pitch)
        .collect();
    assert_eq!(marks, [72, 73]);
    assert_eq!(
        out.notes
            .iter()
            .filter(|n| n.end_tick - n.start_tick == 240)
            .count(),
        4
    );
    let xml = crate::write_musicxml(
        &out.notes,
        &[crate::TimeSignature {
            tick: 0,
            numerator: 3,
            denominator: 8,
        }],
    )
    .unwrap();
    assert_eq!(xml.matches("<staccato/>").count(), 2);
}

#[test]
fn ordinary_short_gates_and_ambiguous_foreground_are_not_marked() {
    let grid = NotationGrid::new(vec![0.0, 1.0], vec![0.0, 2.0]).unwrap();
    let unmarked = |notes: &[PerformanceNote], single_hand| {
        let (out, _) = quantize_piano(&grid, notes, &[], single_hand).unwrap();
        assert!(out.notes.iter().all(|note| !note.staccato));
    };
    let line = accented_line();
    unmarked(&line, true);
    unmarked(&line[..4], false);
    unmarked(&[line[1], line[3], line[5]], false);
    let mut quiet = line.clone();
    quiet[1].velocity = 51;
    unmarked(&quiet, false);
    let mut leap = line.clone();
    leap[3].pitch = 79;
    unmarked(&leap, false);
    let mut longer = line.clone();
    // This release still rounds to a sixteenth but physically exceeds half
    // the interval to the next attack.
    longer[1].end_seconds = 0.17;
    unmarked(&longer, false);
    let mut subdivided = line.clone();
    subdivided.push(PerformanceNote {
        pitch: 55,
        start_seconds: 0.125,
        end_seconds: 0.22,
        velocity: 45,
    });
    unmarked(&subdivided, false);
    let mut collision = line.clone();
    collision.push(line[0]);
    unmarked(&collision, false);
    assert!(quantize_notes(&grid, &line)
        .unwrap()
        .notes
        .iter()
        .all(|n| !n.staccato));
}

#[test]
fn pedal_during_either_press_rules_out_the_detached_pair() {
    let grid = NotationGrid::new(vec![0.0, 1.0], vec![0.0, 2.0]).unwrap();
    let pedal = |seconds, value| crate::PerformancePedal {
        seconds,
        value,
        channel: 0,
    };
    for events in [
        [pedal(0.0, 127), pedal(0.02, 0)],
        [pedal(0.27, 64), pedal(0.30, 0)],
    ] {
        let (out, _) = quantize_piano(&grid, &accented_line(), &events, false).unwrap();
        assert!(out.notes.iter().all(|note| !note.staccato));
    }
}

#[test]
fn detached_run_can_be_in_the_lower_staff_on_a_finer_grid() {
    let grid = NotationGrid::new(vec![0.0, 1.0], vec![0.0, 2.0]).unwrap();
    let mut input = accented_line();
    for n in &mut input {
        n.velocity = if n.pitch < 60 { 82 } else { 52 };
        n.start_seconds /= 2.0;
        n.end_seconds /= 2.0;
    }
    // A later fast repeated key requires a finer grid.
    for start_seconds in [1.0, 1.06] {
        input.push(PerformanceNote {
            pitch: 68,
            start_seconds,
            end_seconds: start_seconds + 0.03,
            velocity: 50,
        });
    }
    let (out, _) = quantize_piano(&grid, &input, &[], false).unwrap();
    let marked: Vec<_> = out
        .notes
        .iter()
        .filter(|n| n.staccato)
        .map(|n| (n.pitch, n.end_tick - n.start_tick))
        .collect();
    assert_eq!(marked, [(48, 120), (49, 120)]);
    assert_eq!(out.notes.len(), input.len());
}

fn performed(pitch: u8, start: u64, end: u64) -> PerformanceNote {
    PerformanceNote {
        pitch,
        velocity: 72,
        start_seconds: start as f64 / 480.0,
        end_seconds: end as f64 / 480.0,
    }
}

fn piano_grid(notes: &[PerformanceNote]) -> crate::QuantizedNotes {
    let grid = NotationGrid::new(vec![0.0, 1.0], vec![0.0, 1.0]).unwrap();
    quantize_piano(&grid, notes, &[], false).unwrap().0
}

#[test]
fn remote_repetitions_do_not_change_ordinary_chords_or_rests() {
    let mut input = vec![
        performed(60, 42, 196),
        performed(67, 13, 222),
        performed(62, 1004, 1162),
        performed(64, 1481, 1676),
    ];
    let expected = piano_grid(&input);
    input.extend([performed(71, 480, 520), performed(71, 530, 601)]);
    input.reverse();
    let result = piano_grid(&input);
    assert_eq!(result.collisions, 0);
    assert_eq!(&result.notes[..4], &expected.notes);
    assert_eq!(result.notes[4].end_tick, 540);
    assert_eq!(result.notes[5].start_tick, 540);
}

#[test]
fn different_passages_share_precision_with_chord_members_only_locally() {
    let input = [
        performed(61, 0, 50),
        performed(61, 45, 135),
        performed(65, 45, 135),
        performed(68, 948, 975),
        performed(68, 972, 992),
        performed(72, 972, 992),
    ];
    let result = piano_grid(&input);
    assert_eq!(result.collisions, 0);
    assert_eq!(result.notes.len(), input.len());
    let starts: Vec<_> = result.notes.iter().map(|n| n.start_tick).collect();
    assert_eq!(starts, [0, 60, 60, 945, 975, 975]);
    assert!(result.notes.iter().all(|n| n.start_tick < n.end_tick));
}

#[test]
fn fast_steps_and_a_grace_note_keep_distinct_attacks_across_quarters() {
    let input = [
        performed(72, 360, 408),
        performed(74, 420, 478),
        performed(76, 480, 529),
        performed(77, 540, 590),
        performed(79, 600, 720),
        performed(70, 930, 955),
        performed(72, 960, 1438),
    ];
    let result = piano_grid(&input);
    let mut starts: Vec<_> = result.notes.iter().map(|n| n.start_tick).collect();
    starts.sort_unstable();
    assert_eq!(starts, [360, 420, 480, 540, 600, 930, 960]);
}

#[test]
fn piano_reports_unavoidable_collisions_and_preserves_truncated_repeats() {
    let grid = NotationGrid::new(vec![0.0, 1.0], vec![-1.0, 0.0]).unwrap();
    let input = [
        performed(60, 120, 590),
        performed(60, 480, 605),
        performed(60, 531, 600),
        performed(64, 531, 650),
    ];
    let (out, _) = quantize_piano(&grid, &input, &[], false).unwrap();
    assert_eq!(out.clamped_onsets, 1);
    assert_eq!(out.collisions, 1);
    assert_eq!(out.truncated, 1);
    assert_eq!(out.notes.len(), 3);
    assert_eq!(out.notes[0].end_tick, 60);
    assert_eq!(out.notes[1].start_tick, out.notes[2].start_tick);
}

#[test]
fn piano_checks_for_new_collisions_at_each_subdivision() {
    // The middle pair is distinct at 120 ticks but coincident at 60 and 30.
    let input = [
        performed(60, 0, 26),
        performed(60, 43, 80),
        performed(64, 52, 65),
        performed(64, 68, 90),
    ];
    let out = piano_grid(&input);
    assert_eq!(out.collisions, 0);
    assert_eq!(out.notes.len(), 4);
    assert_eq!(out.notes[2].start_tick, 45);
    assert_eq!(out.notes[3].start_tick, 75);
}

#[test]
fn dry_sixteenths_keep_short_releases_without_guessing_staccato() {
    let mut notes = [
        performed(72, 0, 44),
        performed(74, 120, 170),
        performed(76, 240, 352),
    ];
    let out = piano_grid(&notes);
    assert_eq!(
        out.notes.iter().map(|n| n.end_tick).collect::<Vec<_>>(),
        [60, 180, 360]
    );
    assert!(out.notes.iter().all(|n| !n.staccato));

    let grid = NotationGrid::new(vec![0.0, 1.0], vec![0.0, 1.0]).unwrap();
    let pedal = crate::PerformancePedal {
        channel: 0,
        seconds: 0.02,
        value: 127,
    };
    let (held, _) = quantize_piano(&grid, &notes, &[pedal], false).unwrap();
    assert_eq!(held.notes[0].end_tick, 120);
    assert_eq!(held.notes[1].end_tick, 240);
    notes[1].end_seconds = 0.45;
    let isolated = piano_grid(&notes);
    assert_eq!(isolated.notes[0].end_tick, 120);

    let basic = quantize_notes(&grid, &notes[..1]).unwrap();
    assert_eq!(basic.notes[0].end_tick, 120);
}

#[test]
fn short_release_requires_the_entire_chord_and_never_shortens_twice() {
    let mut input: Vec<_> = [0, 120, 240]
        .into_iter()
        .flat_map(|t| [performed(65, t, t + 50), performed(69, t, t + 40)])
        .collect();
    let grid = NotationGrid::new(vec![0.0, 1.0], vec![0.0, 1.0]).unwrap();
    let (short, changes) = quantize_piano(&grid, &input, &[], false).unwrap();
    assert_eq!(changes, 6);
    assert!(short.notes.iter().all(|n| n.end_tick - n.start_tick == 60));
    input[3] = performed(69, 120, 215);
    let (mixed, changes) = quantize_piano(&grid, &input, &[], false).unwrap();
    assert_eq!(changes, 0);
    assert!(mixed.notes.iter().all(|n| n.end_tick - n.start_tick == 120));
}

#[test]
fn piano_resolution_preserves_repetitions_on_both_sides_of_a_tempo_change() {
    let grid = NotationGrid::new(vec![0.0, 1.0, 1.5], vec![0.0, 1.0, 2.0]).unwrap();
    let mut input = [performed(60, 440, 472), performed(60, 500, 550)];
    input[1].start_seconds = 1.0 + 10.0 / 480.0;
    let (out, _) = quantize_piano(&grid, &input, &[], false).unwrap();
    assert_eq!(out.collisions, 0);
    assert_eq!(out.notes[0].start_tick, 420);
    assert_eq!(out.notes[0].end_tick, 480);
    assert_eq!(out.notes[1].start_tick, 480);
    assert_eq!(out.notes[1].end_tick, 600);
}

#[test]
fn adjacent_quarter_conflicts_never_lose_more_attacks_than_a_uniform_grid() {
    let grid = NotationGrid::new(vec![0.0, 1.0], vec![0.0, 1.0]).unwrap();
    for boundary in [480, 960] {
        for offset in [1, 7, 8, 15, 16, 30, 31, 59, 60, 61] {
            for gap in [1, 8, 15, 30, 60, 120] {
                let start = boundary - offset;
                let input = [
                    performed(60, start, start + 20),
                    performed(60, start + gap, start + gap + 30),
                    performed(65, boundary + 40, boundary + 92),
                    performed(65, boundary + 80, boundary + 118),
                    performed(70, start, start + 20),
                ];
                let out = piano_grid(&input);
                let uniform = quantize_notes(&grid, &input).unwrap();
                assert!(out.collisions <= uniform.collisions);
                assert_eq!(out.notes.len() + out.collisions, input.len());
                assert!(out.notes.iter().all(|n| n.end_tick > n.start_tick));
                assert!(out
                    .notes
                    .windows(2)
                    .all(|w| { w[0].pitch != w[1].pitch || w[0].end_tick <= w[1].start_tick }));
                if out.collisions == 0 {
                    assert_eq!(out.notes[0].start_tick, out.notes[4].start_tick);
                }
            }
        }
    }
}

#[test]
fn measured_triplets_keep_three_distinct_attacks_and_the_next_downbeat() {
    for step in [160, 80, 40] {
        let input = [
            performed(67, 0, step - 5),
            performed(64, step + 3, 2 * step + 5),
            performed(69, 2 * step - 2, 3 * step - 7),
            performed(71, 3 * step, 3 * step + 240),
        ];
        let mut out = piano_grid(&input);
        out.notes.sort_by_key(|n| n.start_tick);
        assert_eq!(out.collisions, 0);
        for (i, n) in out.notes[..3].iter().enumerate() {
            assert_eq!(
                (n.start_tick, n.end_tick),
                (step * i as u64, step * (i as u64 + 1))
            );
            assert!(!n.staccato);
        }
        assert_eq!(out.notes[3].start_tick, step * 3);
    }
}

#[test]
fn short_legato_overlaps_under_a_held_voice_do_not_extend_the_moving_line() {
    let mut notes = [
        piano_note(61, 0, 1440),
        piano_note(78, 0, 360),
        piano_note(76, 240, 600),
        piano_note(78, 480, 720),
        piano_note(74, 720, 1080),
        piano_note(71, 960, 1200),
    ];
    let mut expected = notes;
    expected[1].end_tick = 240;
    expected[2].end_tick = 480;
    expected[4].end_tick = 960;
    assert_eq!(super::simplify_piano_runs(&mut notes, false, &[]), 3);
    assert_eq!(notes, expected);
}

#[test]
fn held_voice_does_not_justify_filling_rests_or_choosing_between_two_lines() {
    for extra in [
        piano_note(78, 0, 120),
        piano_note(78, 0, 480),
        piano_note(78, 0, 900),
    ] {
        let mut notes = [
            piano_note(61, 0, 1440),
            extra,
            piano_note(76, 240, 600),
            piano_note(78, 480, 720),
        ];
        let original = notes;
        assert_eq!(super::simplify_piano_runs(&mut notes, false, &[]), 0);
        assert_eq!(notes, original);
    }
    let mut two_lines = [
        piano_note(61, 0, 1440),
        piano_note(72, 0, 360),
        piano_note(78, 0, 360),
        piano_note(76, 240, 600),
        piano_note(78, 480, 720),
    ];
    let original = two_lines;
    assert_eq!(super::simplify_piano_runs(&mut two_lines, false, &[]), 0);
    assert_eq!(two_lines, original);
}

#[test]
fn triplets_do_not_split_a_synchronous_key_or_hide_a_fast_repeat() {
    let input = [
        performed(70, 0, 145),
        performed(72, 160, 312),
        performed(74, 320, 460),
        performed(48, 160, 960),
    ];
    let out = piano_grid(&input);
    assert_eq!(out.notes[0].start_tick, out.notes[2].start_tick);
    let repeated = [
        performed(70, 0, 120),
        performed(72, 130, 180),
        performed(72, 185, 302),
        performed(74, 320, 470),
        performed(70, 480, 610),
        performed(72, 640, 751),
        performed(74, 800, 934),
    ];
    let out = piano_grid(&repeated);
    assert_eq!(out.notes.len(), repeated.len());
    assert!(out
        .notes
        .windows(2)
        .all(|w| w[0].pitch != w[1].pitch || w[0].end_tick <= w[1].start_tick));
}

#[test]
fn synchronized_triplets_can_move_together_in_both_hands() {
    let input: Vec<_> = [0, 160, 320]
        .into_iter()
        .flat_map(|t| [performed(40, t, t + 150), performed(70, t, t + 150)])
        .collect();
    let out = piano_grid(&input);
    assert_eq!(out.notes.len(), 6);
    for pair in out.notes.as_chunks::<3>().0 {
        assert_eq!(
            pair.iter().map(|n| n.start_tick).collect::<Vec<_>>(),
            [0, 160, 320]
        );
    }
}

#[test]
fn straight_rhythms_incomplete_groups_and_held_voices_keep_binary_boundaries() {
    for notes in [
        vec![
            performed(60, 0, 124),
            performed(62, 121, 333),
            performed(64, 357, 470),
        ],
        vec![
            performed(60, 0, 100),
            performed(62, 121, 199),
            performed(64, 240, 356),
        ],
        vec![performed(60, 0, 168), performed(62, 160, 310)],
        vec![
            performed(60, 0, 468),
            performed(62, 160, 310),
            performed(64, 320, 477),
        ],
        vec![
            performed(60, 0, 160),
            performed(62, 160, 310),
            performed(64, 320, 477),
            performed(65, 410, 512),
        ],
    ] {
        let out = piano_grid(&notes);
        assert_eq!(out.notes.len(), notes.len());
        assert!(out
            .notes
            .iter()
            .all(|n| n.start_tick % 15 == 0 && n.end_tick % 15 == 0));
    }
}

#[test]
fn triplet_phase_follows_the_pickup_and_resets_after_meter_changes() {
    let grid = NotationGrid::new(vec![0.0, 1.0], vec![0.0, 1.0]).unwrap();
    let meter = [
        crate::TimeSignature {
            tick: 0,
            numerator: 2,
            denominator: 4,
        },
        crate::TimeSignature {
            tick: 1200,
            numerator: 3,
            denominator: 8,
        },
    ];
    for (start, allowed) in [
        (0, false),
        (240, true),
        (720, true),
        (1200, true),
        (1680, false),
        (1920, true),
    ] {
        let input = [0, 1, 2].map(|i| performed(72, start + i * 160, start + i * 160 + 150));
        let (out, _) =
            super::quantize_piano_performance(&grid, &input, &[], None, &meter, 240).unwrap();
        assert_eq!(
            out.notes.iter().all(|n| n.end_tick - n.start_tick == 160),
            allowed,
            "start {start}"
        );
    }
}

#[test]
fn a_single_detached_pattern_needs_corroboration_from_the_next_triplet() {
    let notes = [0, 1, 2, 3, 4, 5].map(|i| performed(65, i * 160, i * 160 + 60));
    let one = piano_grid(&notes[..3]);
    assert!(one.notes.iter().all(|n| n.end_tick % 15 == 0));
    let repeated = piano_grid(&notes);
    assert!(repeated
        .notes
        .iter()
        .all(|n| n.end_tick - n.start_tick == 160));
}

fn written_voices(notes: &[QuantizedNote]) -> Vec<(usize, usize, u64)> {
    let xml = crate::write_musicxml(
        notes,
        &[crate::TimeSignature {
            tick: 0,
            numerator: 4,
            denominator: 4,
        }],
    )
    .unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    doc.descendants()
        .filter(|n| n.has_tag_name("note") && n.children().any(|x| x.has_tag_name("pitch")))
        .map(|n| {
            let field = |name: &str| {
                n.children()
                    .find(|x| x.has_tag_name(name))
                    .unwrap()
                    .text()
                    .unwrap()
            };
            (
                field("staff").parse().unwrap(),
                field("voice").parse().unwrap(),
                field("duration").parse().unwrap(),
            )
        })
        .collect()
}

#[test]
fn a_regular_melody_can_cross_middle_c_in_either_direction() {
    for pitches in [[57, 59, 60, 62, 64], [64, 62, 60, 59, 57]] {
        let mut input: Vec<_> = pitches
            .into_iter()
            .enumerate()
            .map(|(i, pitch)| {
                let start = i as u64 * 240;
                performed(pitch, start, start + 322)
            })
            .collect();
        input.reverse();
        let out = piano_grid(&input);
        for n in &out.notes {
            if n.start_tick < 960 {
                assert_eq!(n.end_tick - n.start_tick, 240);
            }
        }
        let written = written_voices(&out.notes);
        assert!(written
            .iter()
            .all(|&(staff, voice, _)| (staff, voice) == (written[0].0, written[0].1)));
    }
}

#[test]
fn triplets_continue_across_middle_c_beside_an_independent_bass() {
    let out = piano_grid(&[
        performed(40, 0, 940),
        performed(58, 0, 152),
        performed(60, 160, 311),
        performed(62, 320, 480),
        performed(64, 480, 641),
        performed(60, 640, 799),
        performed(59, 800, 960),
    ]);
    assert_eq!(out.notes[0].end_tick, 960);
    assert_eq!(out.notes.len(), 7);
    let written = written_voices(&out.notes);
    assert_eq!(
        written
            .iter()
            .filter(|&&(staff, _, len)| staff == 1 && len == 160)
            .count(),
        6
    );
    assert!(written.contains(&(2, 101, 960)));
}

#[test]
fn same_staff_triplet_keeps_the_independent_sustained_voice() {
    let out = piano_grid(&[
        performed(62, 0, 950),
        performed(72, 0, 144),
        performed(74, 160, 309),
        performed(76, 320, 465),
    ]);
    assert_eq!(out.notes[0].end_tick, 960);
    let written = written_voices(&out.notes);
    assert!(written.iter().all(|&(staff, _, _)| staff == 1));
    let long = written.iter().find(|n| n.2 == 960).unwrap();
    assert_eq!(
        written
            .iter()
            .filter(|n| n.2 == 160 && n.1 != long.1)
            .count(),
        3
    );
}

#[test]
fn parallel_parts_keep_separate_rhythms_when_only_one_crosses_middle_c() {
    let mut input = Vec::new();
    for (i, pitch) in [57, 59, 60, 62, 64].into_iter().enumerate() {
        let start = i as u64 * 240;
        input.push(performed(pitch, start, start + 321));
        input.push(performed(76 + i as u8, start, start + 212));
    }
    let out = piano_grid(&input);
    let written = written_voices(&out.notes);
    assert_eq!(written.iter().filter(|n| n.0 == 2).count(), 5);
    assert_eq!(written.iter().filter(|n| n.0 == 1).count(), 5);
    assert!(out
        .notes
        .iter()
        .filter(|n| n.start_tick < 960)
        .all(|n| n.end_tick - n.start_tick == 240));
}

#[test]
fn a_moving_voice_can_resolve_after_a_previous_voice_releases() {
    let mut notes = [
        piano_note(61, 0, 600),
        piano_note(72, 480, 840),
        piano_note(74, 720, 1080),
        piano_note(76, 960, 1920),
    ];
    assert_eq!(super::simplify_piano_runs(&mut notes, false, &[]), 2);
    assert_eq!(notes.map(|n| n.end_tick), [600, 720, 960, 1920]);
}

#[test]
fn a_prior_held_voice_must_span_the_whole_triplet() {
    for (release, allowed) in [(720, false), (960, true), (1440, true)] {
        let out = piano_grid(&[
            performed(62, 0, release),
            performed(70, 480, 630),
            performed(72, 640, 790),
            performed(74, 800, 950),
        ]);
        assert_eq!(out.notes[0].end_tick, release);
        let written = written_voices(&out.notes);
        assert_eq!(
            written.iter().filter(|n| n.2 == 160).count(),
            if allowed { 3 } else { 0 }
        );
    }
}

#[test]
fn a_partial_chord_cannot_be_retried_as_a_triplet() {
    let out = piano_grid(&[
        performed(61, 0, 1440),
        performed(65, 480, 840),
        performed(72, 487, 627),
        performed(74, 640, 790),
        performed(76, 800, 950),
    ]);
    assert_eq!(out.notes.len(), 5);
    assert!(written_voices(&out.notes).iter().all(|n| n.2 != 160));
}

#[test]
fn rests_leaps_and_ambiguous_chords_break_the_cross_staff_path() {
    for input in [
        vec![
            performed(55, 0, 228),
            performed(62, 240, 472),
            performed(55, 480, 706),
        ],
        vec![
            performed(58, 0, 222),
            performed(59, 240, 462),
            performed(60, 960, 1190),
        ],
        vec![
            performed(59, 0, 224),
            performed(58, 240, 464),
            performed(60, 240, 464),
            performed(61, 480, 694),
        ],
        vec![performed(59, 0, 228), performed(60, 240, 459)],
    ] {
        let out = piano_grid(&input);
        assert!(out
            .notes
            .iter()
            .all(|n| n.staff_index() == u8::from(n.pitch < 60)));
    }
}

#[test]
fn a_named_lower_hand_keeps_its_triplet_even_when_all_pitches_are_high() {
    let grid = NotationGrid::new(vec![0.0, 1.0], vec![0.0, 1.0]).unwrap();
    let input = [
        performed(64, 0, 150),
        performed(66, 160, 310),
        performed(68, 320, 470),
    ];
    let meter = [crate::TimeSignature {
        tick: 0,
        numerator: 4,
        denominator: 4,
    }];
    let (out, _) =
        super::quantize_piano_performance(&grid, &input, &[], Some(1), &meter, 0).unwrap();
    assert_eq!(written_voices(&out.notes), vec![(2, 101, 160); 3]);
    assert!(super::quantize_piano_performance(&grid, &input, &[], Some(2), &meter, 0).is_err());
}

#[test]
fn a_faster_triplet_keeps_its_first_attack_at_a_change_of_subdivision() {
    let out = piano_grid(&[
        performed(77, 0, 480),
        performed(61, 0, 77),
        performed(60, 80, 157),
        performed(59, 160, 237),
        performed(60, 240, 277),
        performed(61, 280, 317),
        performed(62, 320, 357),
    ]);
    let written = written_voices(&out.notes);
    for (staff, length) in [(2, 80), (1, 40)] {
        assert_eq!(
            written
                .iter()
                .filter(|n| n.0 == staff && n.2 == length)
                .count(),
            3
        );
    }
}

#[test]
fn a_longer_sustain_does_not_hide_an_overlap_with_the_running_part() {
    let out = piano_grid(&[
        performed(60, 0, 1440),
        performed(70, 240, 600),
        performed(72, 480, 630),
        performed(74, 640, 790),
        performed(76, 800, 950),
    ]);
    assert!(written_voices(&out.notes).iter().all(|n| n.2 != 160));
}

#[test]
fn consecutive_triplets_follow_a_shared_phase_and_tempo_drift() {
    for step in [160, 80, 40] {
        for direction in [-1_i64, 1] {
            let input: Vec<_> = (0..9)
                .map(|i| {
                    let shift = direction * (step / 4 - i * step / 40);
                    let t = (480 + i * step + shift) as u64;
                    performed(66 + (i % 3) as u8, t, t + (step * 9 / 10) as u64)
                })
                .collect();
            let mut out = piano_grid(&input);
            out.notes.sort_by_key(|n| n.start_tick);
            for (i, n) in out.notes.iter().enumerate() {
                assert_eq!(
                    (n.start_tick, n.end_tick - n.start_tick),
                    (480 + i as u64 * step as u64, step as u64),
                    "{step} {direction} {i}"
                );
            }
            assert_eq!(written_voices(&out.notes).len(), 9);
        }
    }
}

#[test]
fn repeated_binary_syncopation_and_unrelated_groups_are_not_triplet_evidence() {
    for (starts, expected) in [
        ([0, 120, 360, 480, 600, 840], 0),
        ([40, 160, 400, 520, 640, 880], 0),
        ([0, 120, 240, 480, 600, 720], 0),
        ([0, 160, 320, 480, 600, 840], 3),
        ([40, 200, 360, 1000, 1160, 1320], 0),
    ] {
        let notes = starts.map(|t| performed(70, t, t + 114));
        let out = piano_grid(&notes);
        assert_eq!(out.notes.len(), notes.len());
        assert_eq!(
            out.notes
                .iter()
                .filter(|n| n.end_tick - n.start_tick == 160)
                .count(),
            expected,
            "{starts:?}"
        );
        assert!(
            out.notes
                .iter()
                .filter(|n| n.start_tick >= 480)
                .all(|n| n.end_tick % 15 == 0),
            "{starts:?}"
        );
    }
}

#[test]
fn a_crossing_path_survives_intervening_bass_attacks() {
    let mut notes = Vec::new();
    for (i, pitch) in [57, 59, 60, 62, 64].into_iter().enumerate() {
        let t = i as u64 * 240;
        notes.push(performed(pitch, t, t + 281));
        notes.push(performed(38 + (i % 2) as u8, t + 120, t + 329));
    }
    let out = piano_grid(&notes);
    assert_eq!(out.notes.len(), 10);
    assert!(out
        .notes
        .iter()
        .all(|n| n.staff_index() == u8::from(n.pitch < 50)));
    assert_eq!(
        written_voices(&out.notes)
            .iter()
            .filter(|n| n.0 == 1)
            .count(),
        5
    );
}

#[test]
fn interleaved_lines_on_one_staff_keep_their_own_pulses() {
    let mut notes = Vec::new();
    for (i, pitch) in [76, 77, 79, 81, 79].into_iter().enumerate() {
        let t = i as u64 * 240;
        notes.push(performed(pitch, t, t + 319));
        notes.push(performed(60 + (i % 2) as u8, t + 120, t + 360));
    }
    let out = piano_grid(&notes);
    assert_eq!(out.notes.len(), 10);
    for n in &out.notes {
        if n.start_tick < 960 {
            assert_eq!(n.end_tick - n.start_tick, 240, "{n:?}");
        }
    }
}

#[test]
fn shifted_triplets_keep_chords_and_a_separate_sustained_voice() {
    let mut input = vec![performed(61, 0, 960)];
    for i in 0..6 {
        let t = 32 + 160 * i;
        input.push(performed(72, t, t + 132));
        input.push(performed(76, t + 3, t + 139));
    }
    let out = piano_grid(&input);
    let written = written_voices(&out.notes);
    assert_eq!(written.iter().filter(|n| n.2 == 160).count(), 12);
    assert!(written.contains(&(1, 1, 960)));
}

#[test]
fn the_release_of_a_quantized_triplet_does_not_block_its_successor() {
    let input: Vec<_> = (0..6)
        .map(|i| performed(64 + i as u8, 38 + 160 * i, 247 + 160 * i))
        .collect();
    let out = piano_grid(&input);
    assert_eq!(
        written_voices(&out.notes)
            .iter()
            .filter(|n| n.2 == 160)
            .count(),
        6
    );
}

#[test]
fn a_short_gap_or_an_inner_voice_cannot_bridge_distant_attacks() {
    for other in [40, 58] {
        let mut notes = Vec::new();
        for (i, pitch) in [57, 59, 60, 62, 64].into_iter().enumerate() {
            let t = i as u64 * 240;
            notes.push(performed(pitch, t, t + 99));
            notes.push(performed(other, t + 120, t + 215));
        }
        let out = piano_grid(&notes);
        assert!(out.notes.iter().all(|n| n.end_tick - n.start_tick == 120));
    }
}

#[test]
fn a_running_line_stays_in_its_voice_after_another_voice_stops() {
    let out = piano_grid(&[
        performed(60, 0, 239),
        performed(74, 120, 360),
        performed(76, 360, 600),
        performed(78, 600, 840),
    ]);
    let written = written_voices(&out.notes);
    assert_eq!(written.iter().filter(|n| n.1 == 2 && n.2 == 240).count(), 3);
}

#[test]
fn a_vetoed_chord_keeps_its_release_guard_for_the_following_group() {
    let mut input: Vec<_> = (0..6)
        .map(|i| performed(64 + i as u8, 38 + 160 * i, 247 + 160 * i))
        .collect();
    // The opposite hand shares an inner attack of the first group.
    // Moving it alone would split that chord, and its unadjusted last
    // key still overlaps the second group.
    input.push(performed(40, 198, 450));
    let out = piano_grid(&input);
    assert_eq!(out.notes.len(), input.len());
    assert!(out.notes.iter().all(|n| n.end_tick.is_multiple_of(15)));
}

#[test]
fn a_line_can_span_several_remote_attacks_but_not_a_nearby_competitor() {
    for inner in [41, 59] {
        let mut input = Vec::new();
        for (i, pitch) in [57, 59, 60, 62, 64].into_iter().enumerate() {
            let t = i as u64 * 480;
            input.push(performed(pitch, t, t + 470));
            input.push(performed(40, t + 120, t + 200));
            input.push(performed(inner, t + 240, t + 315));
            input.push(performed(43, t + 360, t + 440));
        }
        let out = piano_grid(&input);
        let first = out.notes.iter().find(|n| n.pitch == 57).unwrap();
        assert_eq!(first.staff_index(), u8::from(inner == 59));
    }
}

#[test]
fn competing_dotted_subdivisions_keep_their_binary_grid() {
    // A repeating 3+2+3 figure is symmetric around a beat, like a
    // triplet, but belongs on an eight-part grid.
    for phase in [0, 15, 30] {
        let input: Vec<_> = [0, 180, 300, 480, 660, 780, 960, 1140, 1260]
            .into_iter()
            .enumerate()
            .map(|(i, x)| performed(72 + (i % 3) as u8, x + phase, x + phase + 130))
            .collect();
        let out = piano_grid(&input);
        assert!(
            out.notes.iter().all(|n| n.end_tick % 15 == 0),
            "{phase} {:?}",
            out.notes
        );
    }
}

#[test]
fn alternating_ornaments_need_consistent_pulse_beyond_a_local_group() {
    for step in [40, 80] {
        let input: Vec<_> = (0..12)
            .map(|i| {
                let t = 480 + i * step;
                let delay = if !(3..=8).contains(&i) {
                    step / 2
                } else {
                    step / 5
                };
                performed(66 + (i % 2) as u8, t + delay, t + delay + step * 3 / 4)
            })
            .collect();
        let out = piano_grid(&input);
        assert!(
            out.notes.iter().all(|n| n.end_tick % 15 == 0),
            "{step} {:?}",
            out.notes
        );
        let regular: Vec<_> = (0..12)
            .map(|i| {
                let t = 480 + i * step + step / 5;
                performed(66 + (i % 2) as u8, t, t + step * 3 / 4)
            })
            .collect();
        let out = piano_grid(&regular);
        assert!(out.notes.iter().all(|n| n.end_tick - n.start_tick == step));
    }
}

#[test]
fn a_phrase_can_change_pulse_while_crossing_the_split() {
    for ascending in [true, false] {
        let mut notes = Vec::new();
        for (i, t) in [0, 240, 480, 720, 1200, 1680, 2160].into_iter().enumerate() {
            let pitch = if ascending {
                55 + i as u8 * 2
            } else {
                65 - i as u8 * 2
            };
            let step = if i < 3 { 240 } else { 480 };
            notes.push(performed(pitch, t, t + step - 14));
        }
        let out = piano_grid(&notes);
        assert!(out
            .notes
            .iter()
            .all(|n| n.staff_index() == out.notes[0].staff_index()));
    }
}

#[test]
fn sustained_half_note_line_can_continue_across_multiple_beats_of_accompaniment() {
    let mut input = Vec::new();
    for (i, pitch) in [57, 59, 60, 62, 64].into_iter().enumerate() {
        let start = i as u64 * 960;
        input.push(performed(pitch, start, start + 938));
        for t in [120, 360, 600, 840] {
            input.push(performed(42, start + t, start + t + 135));
        }
    }
    let out = piano_grid(&input);
    assert!(out
        .notes
        .iter()
        .all(|n| n.staff_index() == u8::from(n.pitch == 42)));
}

#[test]
fn repeated_outer_voice_anchors_follow_a_phrase_across_detached_notes() {
    // Same two independent lines, but the upper one changes rhythm
    // and articulation twice while crossing middle C.
    let mut input = Vec::new();
    for (t, pitch, gate) in [
        (0, 62, 210),
        (240, 60, 57),
        (480, 59, 390),
        (960, 57, 72),
        (1200, 59, 184),
        (1440, 61, 400),
    ] {
        input.push(performed(pitch, t, t + gate));
        input.push(performed(37, t, t + 210));
    }
    let out = piano_grid(&input);
    assert!(out
        .notes
        .iter()
        .all(|n| n.staff_index() == u8::from(n.pitch == 37)));
}

#[test]
fn an_unanchored_half_note_gap_does_not_join_two_hands() {
    let out = piano_grid(&[
        performed(57, 0, 460),
        performed(59, 960, 1400),
        performed(61, 1920, 2360),
        performed(63, 2880, 3320),
        performed(65, 3840, 4320),
    ]);
    assert!(out
        .notes
        .iter()
        .all(|n| n.staff_index() == u8::from(n.pitch < 60)));
}

#[test]
fn changing_outer_voice_does_not_erase_a_completed_phrase() {
    let mut notes = Vec::new();
    for (i, pitch) in [62, 60, 58, 59, 57, 58].into_iter().enumerate() {
        let t = i as u64 * 240;
        notes.push(performed(pitch, t, t + 50));
        notes.push(performed(if i < 5 { 40 } else { 78 }, t, t + 120));
    }
    let out = piano_grid(&notes);
    let mut line: Vec<_> = out
        .notes
        .iter()
        .filter(|n| (57..=62).contains(&n.pitch))
        .collect();
    line.sort_by_key(|n| n.start_tick);
    assert_eq!(line.len(), 6);
    assert_eq!(
        line.iter().map(|n| n.staff_index()).collect::<Vec<_>>(),
        [0, 0, 0, 0, 0, 1]
    );
}

#[test]
fn rhythm_competition_is_stable_across_registers_and_performance_tempos() {
    for seconds in [0.375, 0.625, 1.25] {
        let grid = NotationGrid::new(vec![0.0, seconds], vec![0.0, 1.0]).unwrap();
        for pitch in [39, 82] {
            for offsets in [
                [0, 160, 320],
                [0, 180, 300],
                [0, 120, 360],
                [0, 180, 360],
                [0, 120, 300],
            ] {
                let mut notes = Vec::new();
                for i in 0..9 {
                    let t = i / 3 * 480 + offsets[i as usize % 3] + 20;
                    let mut note = performed(pitch + (i % 3) as u8 * 2, t, t + 118);
                    note.start_seconds *= seconds;
                    note.end_seconds *= seconds;
                    notes.push(note);
                }
                let out = quantize_piano(&grid, &notes, &[], false).unwrap().0;
                assert_eq!(out.notes.len(), notes.len());
                if offsets == [0, 160, 320] {
                    assert!(out.notes.iter().all(|n| n.end_tick - n.start_tick == 160));
                } else {
                    assert!(out
                        .notes
                        .iter()
                        .all(|n| n.start_tick % 15 == 0 && n.end_tick % 15 == 0));
                }
            }
        }
    }
}
