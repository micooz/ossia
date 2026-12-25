use super::clip_playback;
use ossia_types::*;

#[test]
fn clips_playback_to_overlapping_measure_range() {
    let hash = ContentHash::of(b"clip");
    let playback = ScorePlayback {
        columns: None,
        beats: None,
        render_key: hash.clone(),
        source_hash: hash,
        duration_seconds: 8.0,
        parts: Vec::new(),
        notes: vec![
            PlaybackNote {
                unpitched: None,
                velocity: None,
                tremolo: None,
                ornament_anchor: None,
                part_id: "a".into(),
                instrument: SampleInstrument::Guitar,
                pitch: 60,
                start_seconds: 1.0,
                duration_seconds: 1.5,
            },
            PlaybackNote {
                unpitched: None,
                velocity: None,
                tremolo: None,
                ornament_anchor: None,
                part_id: "a".into(),
                instrument: SampleInstrument::Guitar,
                pitch: 62,
                start_seconds: 1.75,
                duration_seconds: 0.5,
            },
            PlaybackNote {
                unpitched: None,
                velocity: None,
                tremolo: None,
                ornament_anchor: None,
                part_id: "b".into(),
                instrument: SampleInstrument::Violin,
                pitch: 64,
                start_seconds: 2.5,
                duration_seconds: 1.0,
            },
            PlaybackNote {
                unpitched: None,
                velocity: None,
                tremolo: None,
                ornament_anchor: None,
                part_id: "a".into(),
                instrument: SampleInstrument::Guitar,
                pitch: 65,
                start_seconds: 6.5,
                duration_seconds: 1.0,
            },
        ],
        groups: Vec::new(),
        systems: vec![PlaybackSystemSpan {
            repeat_passes: None,
            page: 1,
            system_index: 0,
            measure_start: 1,
            measure_end: 4,
            start_seconds: 0.0,
            end_seconds: 8.0,
            x0: 0.0,
            x1: 1.0,
            y0: 0.0,
            y1: 1.0,
        }],
    };
    let clipped = clip_playback(playback, 2.0..6.0, 3).unwrap();
    assert_eq!(clipped.notes[2].part_id, "b");
    assert_eq!(clipped.notes[2].instrument, SampleInstrument::Violin);
    assert_eq!(clipped.duration_seconds, 4.0);
    assert_eq!(
        clipped
            .notes
            .iter()
            .map(|note| (note.pitch, note.start_seconds, note.duration_seconds))
            .collect::<Vec<_>>(),
        vec![(60, -1.0, 0.5), (62, -0.25, 0.25), (64, 0.5, 1.0)]
    );
}

#[test]
fn excerpt_distinguishes_earlier_hits_and_preserves_compatible_settings() {
    let hash = ContentHash::of(b"drum-clip");
    let playback = ScorePlayback {
        columns: None,
        beats: None,
        render_key: hash.clone(),
        source_hash: hash,
        duration_seconds: 3.0,
        parts: vec![],
        notes: [0.9, 1.0, 1.99, 2.0]
            .into_iter()
            .map(|start_seconds| PlaybackNote {
                unpitched: DrumSound::from_midi(38).map(Into::into),
                velocity: Some(98),
                tremolo: None,
                ornament_anchor: None,
                part_id: "kit".into(),
                instrument: SampleInstrument::Drums,
                pitch: 38,
                start_seconds,
                duration_seconds: 0.5,
            })
            .collect(),
        groups: vec![],
        systems: vec![PlaybackSystemSpan {
            repeat_passes: None,
            page: 1,
            system_index: 0,
            measure_start: 1,
            measure_end: 3,
            start_seconds: 0.0,
            end_seconds: 3.0,
            x0: 0.0,
            x1: 1.0,
            y0: 0.0,
            y1: 1.0,
        }],
    };
    let mut clipped = clip_playback(playback, 1.0..2.0, 2).unwrap();
    assert_eq!(clipped.notes.len(), 3);
    assert!(clipped.notes[0].start_seconds < 0.);
    assert_eq!(clipped.notes[1].start_seconds, 0.0);
    assert_eq!(clipped.notes[1].velocity, Some(98));
    assert_eq!(
        clipped.notes[1].unpitched,
        DrumSound::from_midi(38).map(Into::into)
    );
    let settings = ScoreSettings {
        instruments: [
            ("kit".into(), SampleInstrument::Piano),
            ("keys".into(), SampleInstrument::Drums),
            ("lead".into(), SampleInstrument::Violin),
        ]
        .into(),
        ..ScoreSettings::default()
    };
    for id in ["keys", "lead"] {
        clipped.notes.push(PlaybackNote {
            part_id: id.into(),
            instrument: SampleInstrument::Piano,
            unpitched: None,
            ..clipped.notes[0].clone()
        });
    }
    super::apply_instruments(&mut clipped.notes, &settings);
    assert_eq!(clipped.notes[0].instrument, SampleInstrument::Drums);
    assert_eq!(clipped.notes[3].instrument, SampleInstrument::Piano);
    assert_eq!(clipped.notes[4].instrument, SampleInstrument::Violin);
}
