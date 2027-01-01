use super::compile_playback;
use ossia_engine::{RunContext, render_wav};
use ossia_score::{build_index, playback_measure_bounds};
use ossia_types::{MeasureRange, ScorePlayback};
use std::path::PathBuf;

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_sustain_and_fermata_share_the_expressive_timeline() {
    let source = r#"\version "2.26.0"
\score {
  \new Staff { \time 4/4 \tempo 4 = 60 c'4\sustainOn d'4\fermata e'4\sustainOff f'4 | }
  \layout {} \midi {}
}

"#;
    let (_, midi, playback, _) = compile_playback(source);
    assert!(midi.sustain.iter().any(|event| event.down));
    assert!(midi.sustain.iter().any(|event| !event.down));
    let first = playback.notes.iter().find(|note| note.pitch == 60).unwrap();
    assert!((first.start_seconds - 0.).abs() < 0.001);
    assert!((first.duration_seconds - 3.).abs() < 0.001, "{first:?}");
    let group = playback
        .groups
        .iter()
        .find(|group| group.pitches.contains(&60))
        .unwrap();
    assert_eq!(group.duration_seconds, Some(1.));
    let mut isolated = playback.clone();
    isolated.notes.retain(|note| note.pitch == 60);
    let audio_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../resources/audio");
    let render = |timeline: &ScorePlayback| {
        let wav = render_wav(timeline, &audio_root, &RunContext::default()).unwrap();
        let mut reader = hound::WavReader::new(std::io::Cursor::new(wav)).unwrap();
        reader
            .samples::<i16>()
            .map(Result::unwrap)
            .collect::<Vec<_>>()
    };
    let held = render(&isolated);
    isolated.notes[0].duration_seconds = 1.;
    let released = render(&isolated);
    let window = (44_100 * 2 * 2)..(44_100 * 2 * 2 + 8_000);
    assert!(held[window.clone()].iter().any(|sample| *sample != 0));
    assert!(released[window].iter().all(|sample| *sample == 0));
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_ornament_attacks_follow_sustain_pedal() {
    let source = r#"\version "2.26.0"
\score {
  \new Staff { \time 4/4 \tempo 4 = 60 c'4\sustainOn\trill d'4\sustainOff e'2 | }
  \layout {} \midi {}
}
"#;
    let (_, _, playback, _) = compile_playback(source);
    let attacks: Vec<_> = playback
        .notes
        .iter()
        .filter(|note| note.ornament_anchor.is_some())
        .collect();
    assert!(attacks.len() > 2);
    assert!(attacks.iter().any(
        |note| note.start_seconds + note.duration_seconds > 0.9 && note.duration_seconds > 0.1
    ));
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_fermatas_hold_the_release_once_and_shift_all_voices() {
    let source = r#"\version "2.26.0"
\score {
  \new PianoStaff <<
    \new Staff {
      \tempo 4 = 60
      c'4 d'4\fermata e'4 r4\fermata |
      f'4~ f'4\fermata <g' b'>2\fermata |
    }
    \new Staff { g,2\fermata a,2 | r2 c2 | }
  >>
  \layout {} \midi {}
}
"#;
    let (layout, midi, playback, baseline) = compile_playback(source);
    let timing = |pitch| {
        let note = playback
            .notes
            .iter()
            .find(|note| note.pitch == pitch)
            .unwrap();
        (note.start_seconds, note.duration_seconds)
    };
    assert_eq!(timing(60), (0., 1.));
    assert_eq!(timing(62), (1., 3.));
    assert_eq!(timing(43), (0., 4.));
    assert_eq!(timing(64), (4., 1.));
    assert_eq!(timing(45), (4., 3.));
    assert_eq!(timing(65), (7., 3.));
    for pitch in [48, 67, 71] {
        assert_eq!(timing(pitch), (10., 4.));
    }
    assert!(playback.groups.iter().any(|group| group.pitches.is_empty()
        && group.start_seconds == Some(5.)
        && group.duration_seconds == Some(2.)));
    assert_eq!(playback.duration_seconds, 14.);
    assert_eq!(baseline.duration_seconds, 8.);
    let index = build_index(source);
    let bounds = |measure| {
        playback_measure_bounds(
            &index,
            &layout,
            &midi,
            MeasureRange {
                start: measure,
                end: measure,
            },
        )
        .unwrap()
    };
    assert_eq!(bounds(1), 0. ..7.);
    assert_eq!(bounds(2), 7. ..14.);
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn native_fermata_on_full_measure_rest_delays_the_next_attack() {
    let source = r#"\version "2.26.0"
\score {
  \new Staff { \time 4/4 \tempo 4 = 60 c'1 | R1\fermata | d'1 | R1\fermata | }
  \layout {} \midi {}
}
"#;
    let (layout, midi, playback, _) = compile_playback(source);
    assert_eq!(playback.notes.len(), 2);
    assert_eq!(playback.notes[0].duration_seconds, 4.);
    assert_eq!(playback.notes[1].start_seconds, 12.);
    assert_eq!(playback.duration_seconds, 24.);
    assert!(playback.systems.iter().any(|span| span.measure_end == 4));
    let final_measure = MeasureRange { start: 4, end: 4 };
    assert_eq!(
        playback_measure_bounds(&build_index(source), &layout, &midi, final_measure).unwrap(),
        16. ..24.
    );
}
