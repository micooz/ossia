use super::*;
use crate::{
    build_index, build_layout, selection_geometry, MidiDivision, MidiNote, MidiTrack, SvgPage,
};

fn fixture(pitches: &[u8]) -> (ScoreIndex, ScoreLayout, Vec<GeometryPage>, MidiFile) {
    let source = "music = { c'4 d'4 }\n\\score { \\new Staff \\music }";
    let index = build_index(source);
    let svg = format!(
        r#"<svg viewBox="0 0 100 60">
      <g data-ossia-kind="NoteHead" data-ossia-id="c" data-ossia-staff="0"
         data-ossia-source="{}:{}" data-ossia-note="72,0,1,0,1" data-ossia-bounds="10 10 12 12"/>
      <g data-ossia-kind="NoteHead" data-ossia-id="d" data-ossia-staff="0"
         data-ossia-source="{}:{}" data-ossia-note="74,1,4,0,1" data-ossia-bounds="20 10 22 12"/>
    </svg>"#,
        source.find("c'4").unwrap(),
        source.find("c'4").unwrap() + 3,
        source.find("d'4").unwrap(),
        source.find("d'4").unwrap() + 3
    );
    let layout = build_layout(&index, &[SvgPage { page: 1, svg: &svg }]).unwrap();
    let pages = selection_geometry(&index, &layout).unwrap();
    let notes = pitches
        .iter()
        .enumerate()
        .map(|(i, pitch)| MidiNote {
            velocity: 80,
            note: *pitch,
            time: (i % 2) as u64 * 480,
            channel: 0,
            duration: Some(480),
            duration_reason: None,
        })
        .collect();
    let midi = MidiFile {
        sustain: vec![],
        end_tick: 0,
        format: 1,
        division: MidiDivision::Ppqn {
            ticks_per_quarter: 480,
        },
        tracks: vec![MidiTrack {
            track: 0,
            name: None,
            programs: Vec::new(),
            notes,
        }],
        tempos: Vec::new(),
        time_signatures: Vec::new(),
    };
    (index, layout, pages.pages, midi)
}

#[test]
fn exact_events_bind_each_head_to_one_sounding_pitch_without_coordinates() {
    let (index, layout, pages, midi) = fixture(&[60, 62]);
    let mut groups = Vec::new();
    note_groups(
        &index,
        &layout,
        &pages,
        &midi,
        480,
        &HashMap::new(),
        &mut groups,
    );
    groups.sort_by(|a, b| a.start_seconds.partial_cmp(&b.start_seconds).unwrap());
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].pitches, [60]);
    assert_eq!(groups[1].pitches, [62]);
    assert_eq!(groups[1].start_seconds, Some(0.5));
    assert!(groups.iter().all(|group| group.element_ids.len() == 1));
}

#[test]
fn ambiguous_octave_doubling_does_not_choose_a_performer_by_pitch_proximity() {
    let (index, layout, pages, midi) = fixture(&[60, 62, 72, 74]);
    let mut groups = Vec::new();
    note_groups(
        &index,
        &layout,
        &pages,
        &midi,
        480,
        &HashMap::new(),
        &mut groups,
    );
    assert!(groups.is_empty());
}

#[test]
fn source_pitch_evidence_disambiguates_octave_doubling() {
    let (index, layout, pages, midi) = fixture(&[60, 62, 72, 74]);
    let hints = pages[0]
        .elements
        .iter()
        .filter_map(|element| {
            let SelectionTarget::Element { element_id } = &element.region.target else {
                return None;
            };
            Some((
                element_id.clone(),
                if element.graphic_ids.contains(&"c".into()) {
                    60
                } else {
                    62
                },
            ))
        })
        .collect();
    let mut groups = Vec::new();
    note_groups(&index, &layout, &pages, &midi, 480, &hints, &mut groups);
    assert_eq!(groups.len(), 2);
    assert!(groups.iter().all(|group| group.pitches[0] < 72));
}

#[test]
fn muted_heads_remain_silent() {
    let (index, layout, pages, midi) = fixture(&[60, 62]);
    let id = match &pages[0].elements[0].region.target {
        SelectionTarget::Element { element_id } => element_id.clone(),
        _ => unreachable!(),
    };
    let mut groups = vec![PlaybackNoteGroup {
        element_ids: vec![id.clone()],
        pitches: Vec::new(),
        staff_index: Some(0),
        voice: Some("music".into()),
        start_seconds: Some(0.),
        duration_seconds: Some(0.5),
        playhead_seconds: None,
        part_id: None,
    }];
    note_groups(
        &index,
        &layout,
        &pages,
        &midi,
        480,
        &HashMap::new(),
        &mut groups,
    );
    assert!(groups
        .iter()
        .find(|group| group.element_ids.contains(&id))
        .unwrap()
        .pitches
        .is_empty());
}

#[test]
fn attacks_truncate_fractional_ticks_but_durations_require_exact_ticks() {
    let note = EngravedNote {
        unpitched: None,
        pitch: 60.,
        numerator: 1,
        denominator: 4,
        grace_numerator: 0,
        grace_denominator: 1,
    };
    assert_eq!(tick(&note, 480, 0), Some(480));
    assert_eq!(
        tick(
            &EngravedNote {
                numerator: -1,
                ..note.clone()
            },
            480,
            0
        ),
        None
    );
    assert_eq!(
        tick(
            &EngravedNote {
                denominator: 7,
                ..note.clone()
            },
            480,
            0
        ),
        Some(274)
    );
    assert_eq!(moment_ticks(1, 7, 480), None);
    assert_eq!(
        tick(
            &EngravedNote {
                denominator: 0,
                ..note.clone()
            },
            480,
            0
        ),
        None
    );
}

#[test]
fn accurate_groups_keep_their_joined_notation_targets() {
    let (index, layout, pages, midi) = fixture(&[60, 62]);
    let id = match &pages[0].elements[0].region.target {
        SelectionTarget::Element { element_id } => element_id.clone(),
        _ => unreachable!(),
    };
    let mut groups = vec![PlaybackNoteGroup {
        element_ids: vec![id.clone(), "paired-tab".into()],
        pitches: vec![60],
        staff_index: Some(0),
        voice: Some("music".into()),
        start_seconds: Some(0.),
        duration_seconds: Some(0.5),
        playhead_seconds: None,
        part_id: Some("0:0".into()),
    }];
    note_groups(
        &index,
        &layout,
        &pages,
        &midi,
        480,
        &HashMap::new(),
        &mut groups,
    );
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].element_ids, [id, "paired-tab".into()]);
    assert_eq!(groups[0].part_id.as_deref(), Some("0:0"));
}

#[test]
fn unison_attacks_keep_one_pitch_when_performer_release_is_ambiguous() {
    let (index, layout, pages, mut midi) = fixture(&[60, 62, 60, 62]);
    for note in midi.tracks[0].notes.iter_mut().skip(2) {
        note.duration = Some(240);
    }
    let mut groups = Vec::new();
    note_groups(
        &index,
        &layout,
        &pages,
        &midi,
        480,
        &HashMap::new(),
        &mut groups,
    );
    assert_eq!(groups.len(), 2);
    assert!(groups.iter().all(|group| group.pitches.len() == 1
        && group.duration_seconds.is_none()
        && group.part_id.is_none()));
    assert_eq!(
        groups
            .iter()
            .map(|group| group.pitches[0])
            .collect::<HashSet<_>>(),
        HashSet::from([60, 62])
    );
}

#[test]
fn rests_use_engraved_moments_and_durations_across_tempo_changes() {
    let source = "music = { r4 r2. R1*2 }\n\\score { \\new Staff \\music }";
    let index = build_index(source);
    let svg = format!(
        r#"<svg viewBox="0 0 100 60">
        <g data-ossia-kind="Rest" data-ossia-id="quarter" data-ossia-staff="0"
           data-ossia-source="{}:{}" data-ossia-timing="0,1,1,4" data-ossia-bounds="10 10 12 12"/>
        <g data-ossia-kind="Rest" data-ossia-id="dotted" data-ossia-staff="0"
           data-ossia-source="{}:{}" data-ossia-timing="1,4,3,4" data-ossia-bounds="20 10 22 12"/>
        <g data-ossia-kind="MultiMeasureRest" data-ossia-id="multi" data-ossia-staff="0"
           data-ossia-source="{}:{}" data-ossia-timing="1,1,2,1" data-ossia-bounds="30 10 32 12"/>
        <g data-ossia-kind="MultiMeasureRest" data-ossia-id="multi-copy" data-ossia-staff="0"
           data-ossia-source="{}:{}" data-ossia-timing="2,1,2,1" data-ossia-bounds="40 10 42 12"/>
        </svg>"#,
        source.find("r4").unwrap(),
        source.find("r4").unwrap() + 2,
        source.find("r2.").unwrap(),
        source.find("r2.").unwrap() + 3,
        source.find("R1*2").unwrap(),
        source.find("R1*2").unwrap() + 4,
        source.find("R1*2").unwrap(),
        source.find("R1*2").unwrap() + 4,
    );
    let layout = build_layout(&index, &[SvgPage { page: 1, svg: &svg }]).unwrap();
    let pages = selection_geometry(&index, &layout).unwrap();
    let (_, _, _, mut midi) = fixture(&[]);
    midi.tempos = vec![crate::MidiTempo {
        tick: 480,
        microseconds_per_quarter: 1_000_000,
    }];
    let mut groups = Vec::new();
    note_groups(
        &index,
        &layout,
        &pages,
        &midi,
        480,
        &HashMap::new(),
        &mut groups,
    );
    groups.sort_by(|a, b| a.start_seconds.partial_cmp(&b.start_seconds).unwrap());
    assert_eq!(groups.len(), 3);
    assert_eq!(groups[0].start_seconds, Some(0.));
    assert_eq!(groups[0].duration_seconds, Some(0.5));
    assert_eq!(groups[1].start_seconds, Some(0.5));
    assert_eq!(groups[1].duration_seconds, Some(3.));
    assert_eq!(groups[2].start_seconds, Some(3.5));
    assert_eq!(groups[2].duration_seconds, Some(8.));
    assert!(groups
        .iter()
        .all(|group| group.pitches.is_empty() && group.part_id.is_none()));
    let playback = crate::build_playback(
        &index,
        &layout,
        &midi,
        ossia_types::ContentHash::of(b"rests"),
    )
    .unwrap();
    assert_eq!(playback.duration_seconds, 11.5);
}

#[test]
fn silent_lead_in_offsets_heads_without_adding_written_beats() {
    let (_, layout, _, _) = fixture(&[60, 62]);
    let index = build_index(
        r"\score { << \new Devnull {
      \grace { s4*1250/225 }
      s1
    } \new Staff { c'4 d'4 } >> }",
    );
    assert_eq!(midi_origin(&index, &layout, 384), 480);
}

#[test]
fn same_part_unisons_use_only_confirmed_engraved_releases() {
    let (index, mut layout, pages, mut midi) = fixture(&[60, 62, 60, 62]);
    for note in midi.tracks[0].notes.iter_mut().skip(2) {
        note.duration = Some(240);
    }
    for (i, object) in layout.pages[0].objects.iter_mut().enumerate() {
        object.timing = Some(crate::EngravedTiming {
            numerator: i as i64,
            denominator: 4,
            duration_numerator: 1,
            duration_denominator: if i == 0 { 8 } else { 16 },
            dots: 0,
        });
    }
    let mut groups = Vec::new();
    note_groups(
        &index,
        &layout,
        &pages,
        &midi,
        480,
        &HashMap::new(),
        &mut groups,
    );
    groups.sort_by_key(|g| g.pitches[0]);
    assert_eq!(groups[0].duration_seconds, Some(0.25));
    assert_eq!(groups[1].duration_seconds, None);
}

#[test]
fn a_tied_unison_never_uses_just_the_first_segments_release() {
    let (index, mut layout, mut pages, mut midi) = fixture(&[60, 62, 60]);
    midi.tracks[0].notes.remove(1);
    midi.tracks[0].notes[1].duration = Some(960);
    midi.tempos.push(crate::MidiTempo {
        tick: 480,
        microseconds_per_quarter: 1_000_000,
    });
    let objects = &mut layout.pages[0].objects;
    objects[1].note.as_mut().unwrap().pitch = 72.;
    for (i, object) in objects.iter_mut().enumerate() {
        object.timing = Some(crate::EngravedTiming {
            numerator: i as i64,
            denominator: 4,
            duration_numerator: 1,
            duration_denominator: 4,
            dots: 0,
        });
    }
    let elements = &mut pages[0].elements;
    let mut tie = elements[0].clone();
    tie.region.target = SelectionTarget::Element {
        element_id: "tie".into(),
    };
    tie.region.element_kind = Some("Tie".into());
    let targets = vec![
        elements[0].region.target.clone(),
        elements[1].region.target.clone(),
        tie.region.target.clone(),
    ];
    for head in elements.iter_mut() {
        head.linked_targets.clone_from(&targets);
    }
    elements.push(tie);
    for (missing, expected) in [("none", Some(1.5)), ("timing", None), ("head", None)] {
        if missing == "timing" {
            layout.pages[0].objects[1].timing = None;
        }
        if missing == "head" {
            layout.pages[0].objects[1].note = None;
        }
        let mut groups = Vec::new();
        note_groups(
            &index,
            &layout,
            &pages,
            &midi,
            480,
            &HashMap::new(),
            &mut groups,
        );
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].duration_seconds, expected, "{missing}");
    }
}

#[test]
fn quintuplets_truncate_each_absolute_attack_without_accumulating_rounding() {
    let ticks = (0..=5)
        .map(|n| {
            tick(
                &EngravedNote {
                    unpitched: None,
                    pitch: 60.,
                    numerator: 40 + n,
                    denominator: 40,
                    grace_numerator: 0,
                    grace_denominator: 1,
                },
                384,
                7,
            )
            .unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(ticks, [1543, 1581, 1619, 1658, 1696, 1735]);
}

#[test]
fn consistent_sounding_interval_overrides_untransposed_source_hints() {
    let (index, layout, pages, midi) = fixture(&[84, 86]);
    let hints = pages[0]
        .elements
        .iter()
        .filter_map(|element| {
            let SelectionTarget::Element { element_id } = &element.region.target else {
                return None;
            };
            Some((
                element_id.clone(),
                if element.graphic_ids.iter().any(|id| id == "c") {
                    72
                } else {
                    74
                },
            ))
        })
        .collect();
    let mut groups = Vec::new();
    note_groups(&index, &layout, &pages, &midi, 480, &hints, &mut groups);
    groups.sort_by_key(|group| group.pitches[0]);
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].pitches, [84]);
    assert_eq!(groups[1].pitches, [86]);
    assert_eq!(groups[1].start_seconds, Some(0.5));
}

#[test]
fn one_unrelated_attack_cannot_override_a_known_source_pitch() {
    let (index, layout, mut pages, midi) = fixture(&[84]);
    pages[0]
        .elements
        .retain(|element| element.graphic_ids.iter().any(|id| id == "c"));
    let SelectionTarget::Element { element_id } = &pages[0].elements[0].region.target else {
        unreachable!()
    };
    let hints = HashMap::from([(element_id.clone(), 72)]);
    let mut groups = Vec::new();
    note_groups(&index, &layout, &pages, &midi, 480, &hints, &mut groups);
    assert!(groups.is_empty());
}

#[test]
fn shared_selection_graphics_preserve_each_chord_pitch() {
    let (index, mut layout, mut pages, mut midi) = fixture(&[60, 62]);
    midi.tracks[0].notes[1].time = 0;
    layout.pages[0].objects[1].note.as_mut().unwrap().numerator = 0;
    let elements = &mut pages[0].elements;
    elements[1].region.target = elements[0].region.target.clone();
    elements[0].graphic_ids.push("d".into());
    elements[1].graphic_ids.push("c".into());
    let mut groups = Vec::new();
    note_groups(
        &index,
        &layout,
        &pages,
        &midi,
        480,
        &HashMap::new(),
        &mut groups,
    );
    let mut pitches = groups
        .iter()
        .flat_map(|g| g.pitches.iter().copied())
        .collect::<Vec<_>>();
    pitches.sort_unstable();
    assert_eq!(pitches, [60, 62]);
}
