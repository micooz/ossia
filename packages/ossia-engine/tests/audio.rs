use super::pitch_step;

#[test]
fn pitch_step_matches_equal_temperament() {
    assert_eq!(pitch_step(69, 69), 1.0);
    assert!((pitch_step(70, 69) - 2f64.powf(1.0 / 12.0)).abs() < 1e-12);
    assert!((pitch_step(81, 69) - 2.0).abs() < 1e-12);
    assert!((pitch_step(57, 69) - 0.5).abs() < 1e-12);
}

#[test]
fn piano_room_is_exclusive_to_score_playback() {
    use super::*;
    use ossia_types::{ContentHash, PlaybackNote, SampleInstrument};
    let root = tempfile::tempdir().unwrap();
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/public/audio/salamander/A4.ogg"),
        root.path().join("strike.ogg"),
    )
    .unwrap();
    fs::write(
        root.path().join("manifest.json"),
        r#"{"instruments":{
      "piano":{"samples":[{"pitch":69,"ogg":"strike.ogg"}]},
      "violin":{"samples":[{"pitch":69,"ogg":"strike.ogg"}]}
    }}"#,
    )
    .unwrap();
    let note = |instrument| PlaybackNote {
        instrument,
        pitch: 69,
        part_id: "keys".into(),
        start_seconds: 0.,
        duration_seconds: 0.12,
        velocity: Some(127),
        piano_sustain_seconds: None,
        expression: None,
        piano_delay_seconds: None,
        piano_balance_gain: None,
        unpitched: None,
        ornament_anchor: None,
        tremolo: None,
    };
    let hash = ContentHash::of(b"room");
    let mut timeline = ScorePlayback {
        render_key: hash.clone(),
        source_hash: hash,
        duration_seconds: 0.12,
        columns: None,
        beats: None,
        parts: vec![],
        notes: vec![note(SampleInstrument::Piano)],
        groups: vec![],
        systems: vec![],
    };
    let ctx = RunContext::default();
    let render = |timeline: &ScorePlayback| render_wav(timeline, root.path(), &ctx).unwrap();
    let piano = render(&timeline);
    let dry = super::render(&timeline, root.path(), &ctx, Mix::BeatInput(&[1.])).unwrap();
    assert!(dry == render_sound_preview(&timeline, root.path(), &ctx).unwrap());
    assert_eq!(piano.len(), dry.len());
    assert!(piano != dry);
    timeline.notes[0].piano_delay_seconds = Some(0.02);
    assert!(dry == render_sound_preview(&timeline, root.path(), &ctx).unwrap());
    assert!(dry == super::render(&timeline, root.path(), &ctx, Mix::BeatInput(&[1.])).unwrap());
    timeline.notes = vec![note(SampleInstrument::Violin)];
    assert!(render(&timeline) == dry);
    timeline.notes.push(note(SampleInstrument::Piano));
    let combined = render(&timeline);
    let pcm = |bytes: Vec<u8>| {
        hound::WavReader::new(Cursor::new(bytes))
            .unwrap()
            .samples::<i16>()
            .map(Result::unwrap)
            .collect::<Vec<_>>()
    };
    let mut excerpt = ctx.clone();
    excerpt.audio_excerpt = true;
    let clipped = pcm(render_wav(&timeline, root.path(), &excerpt).unwrap());
    let combined = pcm(combined);
    assert_eq!(clipped.len(), 5292 * 2);
    let end = clipped.len() - 441 * 2;
    assert!(clipped[..end] == combined[..end]);
    assert_eq!(&clipped[clipped.len() - 2..], &[0, 0]);
    assert!(combined.iter().all(|s| s.unsigned_abs() < i16::MAX as u16));

    // Before the first reflection, the opposite pans cross-feed the dry
    // channels and only the piano contributes a body response.
    let (cross, keep) = (0.22 * std::f32::consts::FRAC_PI_2).sin_cos();
    let dry = pcm(dry);
    let piano = pcm(piano);
    for i in 0..800 * 2 {
        let expected =
            (f32::from(piano[i]) + keep * f32::from(dry[i]) + cross * f32::from(dry[i ^ 1]))
                / 1.25_f32.sqrt();
        assert!((f32::from(combined[i]) - expected).abs() < 2.);
    }
}
