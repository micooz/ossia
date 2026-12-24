use ossia_engine::*;
use ossia_score::{build_index, build_layout, build_playback, parse_midi, SvgPage};
use std::{fs, path::PathBuf, time::Duration};

fn render(music: &str) -> ScorePlayback {
    let source = format!(
        r#"\version "2.26.0"
    \score {{ {music} \layout {{}} \midi {{}} }}"#
    );
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let context = RunContext::new(Duration::from_secs(90));
    let engine = Engine::verify(&root, &work.path().join("scratch"), &context).unwrap();
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    let assets = work.path().join("assets");
    let render = engine
        .compile(
            &snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg, RenderFormat::Midi, RenderFormat::Pdf],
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
    let midi = parse_midi(&fs::read(assets.join(render.midi.unwrap().path)).unwrap()).unwrap();
    let svg = fs::read_to_string(assets.join(&render.pages[0].artifact.path)).unwrap();
    let index = build_index(&source);
    assert!(index.measure_count().is_ok(), "{index:#?}");
    let layout = build_layout(&index, &[SvgPage { page: 1, svg: &svg }]).unwrap();
    let playback =
        build_playback(&index, &layout, &midi, ContentHash::of(source.as_bytes())).unwrap();
    let mut attacks = midi.clone();
    for note in attacks.tracks.iter_mut().flat_map(|track| &mut track.notes) {
        if note.channel == 9 {
            note.duration = None;
        }
    }
    let one_shots = build_playback(
        &index,
        &layout,
        &attacks,
        ContentHash::of(source.as_bytes()),
    )
    .unwrap();
    assert_eq!(one_shots.notes.len(), playback.notes.len());
    for (hit, expected) in one_shots.notes.iter().zip(&playback.notes) {
        assert_eq!(hit.unpitched, expected.unpitched);
        assert_eq!(hit.start_seconds, expected.start_seconds);
        assert!(hit.duration_seconds > 0.);
    }
    let geometry = ossia_score::selection_geometry(&index, &layout).unwrap();
    assert!(!playback.systems.is_empty(), "no playhead");
    for note in &playback.notes {
        let matched: Vec<_> = playback
            .groups
            .iter()
            .filter(|g| {
                g.start_seconds == Some(note.start_seconds)
                    && g.pitches == [note.pitch]
                    && g.part_id.as_ref() == Some(&note.part_id)
                    && !g.element_ids.is_empty()
            })
            .collect();
        assert_eq!(matched.len(), 1, "unmapped {note:?}: {:?}", playback.groups);
        if let Some(drum) = &note.unpitched {
            let head=geometry[0].elements.iter().find(|e| matches!(&e.region.target,
                SelectionTarget::Element {element_id} if matched[0].element_ids.contains(element_id)
            )).unwrap();
            assert!(
                head.region.label.starts_with(&drum.name),
                "{:?}",
                head.region
            );
            let span = head.region.spans[0];
            assert!(
                source[span.byte_start..span.byte_end].starts_with(&drum.id),
                "{:?}",
                head.region
            );
        }
    }
    playback
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn each_stroke_matches_lilypond_and_preserves_written_identity() {
    let mut music = String::from(r"\new DrumStaff \drummode { ");
    for (i, d) in DrumSound::ALL.iter().enumerate() {
        music.push_str(&format!("{}4 ", d.lily()));
        if i % 4 == 3 {
            music.push_str("| ");
        }
        assert_eq!(DrumSound::from_lily(d.lily()), Some(*d));
        assert_eq!(DrumSound::from_name(d.name()), Some(*d));
    }
    for _ in DrumSound::ALL.len()..DrumSound::ALL.len().next_multiple_of(4) {
        music.push_str("r4 ");
    }
    music.push('}');
    let playback = render(&music);
    assert_eq!(playback.notes.len(), DrumSound::ALL.len());
    for (n, d) in playback.notes.iter().zip(DrumSound::ALL) {
        assert_eq!(n.pitch, d.midi(), "{d:?}");
        assert_eq!(n.unpitched, Some((*d).into()));
        assert_eq!(n.instrument, SampleInstrument::Drums);
        assert!(n.velocity.is_some_and(|v| v > 0));
    }
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn piano_and_kick_share_a_key_and_onset_but_not_a_part() {
    let playback = render(
        r#"<<
        \new Staff = "keys" { c,4 d, c, d, | }
        \new DrumStaff = "kit" <<
            \new DrumVoice = "hands" \drummode { \voiceOne hh8 hh <sn hh> hh hh hh <sn hh> hh | }
            \new DrumVoice = "feet" \drummode { \voiceTwo bd4 r4 bd4 r4 | }
        >>
    >>"#,
    );
    assert_eq!(playback.parts.len(), 2);
    assert_eq!(playback.notes.len(), 16);
    assert_eq!(
        playback
            .notes
            .iter()
            .filter(|n| n.unpitched.is_some())
            .count(),
        12
    );
    for note in &playback.notes {
        let group = playback
            .groups
            .iter()
            .find(|g| {
                g.part_id.as_ref() == Some(&note.part_id)
                    && g.pitches == [note.pitch]
                    && g.start_seconds == Some(note.start_seconds)
            })
            .unwrap();
        assert_eq!(
            group.staff_index,
            Some(usize::from(note.unpitched.is_some()))
        );
    }
}
