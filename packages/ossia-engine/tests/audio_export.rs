use ossia_engine::{RunContext, render_sound_preview, render_wav};
use ossia_types::{ContentHash, ErrorCode, PlaybackNote, SampleInstrument, ScorePlayback};
use std::{io::Cursor, path::PathBuf, time::Duration};

fn audio_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../resources/audio")
}

fn playback(notes: Vec<PlaybackNote>) -> ScorePlayback {
    let hash = ContentHash::of(b"audio-test");
    ScorePlayback {
        columns: None,
        beats: None,
        render_key: hash.clone(),
        source_hash: hash,
        duration_seconds: notes
            .iter()
            .map(|note| note.start_seconds + note.duration_seconds)
            .fold(0.0, f64::max),
        notes,
        parts: Vec::new(),
        groups: Vec::new(),
        systems: Vec::new(),
    }
}

#[test]
fn renders_stereo_pcm_wav_with_audible_piano_samples() {
    let timeline = playback(vec![PlaybackNote {
        unpitched: None,
        velocity: None,
        expression: None,
        piano_delay_seconds: None,
        piano_balance_gain: None,
        tremolo: None,
        ornament_anchor: None,
        part_id: "part".into(),
        instrument: SampleInstrument::Piano,
        pitch: 69,
        start_seconds: 0.0,
        duration_seconds: 0.25,
    }]);
    let context = RunContext::default();
    let bytes = render_wav(&timeline, &audio_root(), &context).unwrap();
    let progress = context.progress().unwrap();
    assert_eq!(progress.phase, "audio");
    assert_eq!((progress.completed, progress.total), (Some(100), Some(100)));
    assert!(bytes.starts_with(b"RIFF"));
    assert_eq!(&bytes[8..12], b"WAVE");

    let mut reader = hound::WavReader::new(Cursor::new(bytes)).unwrap();
    assert_eq!(
        reader.spec(),
        hound::WavSpec {
            channels: 2,
            sample_rate: 44_100,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        }
    );
    let samples = reader
        .samples::<i16>()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    let frames = samples.len() / 2;
    assert!(frames >= 27_000);
    assert!(samples.iter().any(|sample| sample.unsigned_abs() > 0));
}

#[test]
fn renders_each_melodic_instrument_with_its_own_samples() {
    let mut results = Vec::new();
    for &instrument in SampleInstrument::ALL.iter().filter(|id| !id.is_keyed()) {
        let timeline = playback(vec![PlaybackNote {
            unpitched: None,
            velocity: None,
            expression: None,
            piano_delay_seconds: None,
            piano_balance_gain: None,
            tremolo: None,
            ornament_anchor: None,
            part_id: "part".into(),
            instrument,
            pitch: 69,
            start_seconds: 0.0,
            duration_seconds: 0.2,
        }]);
        let bytes = render_wav(&timeline, &audio_root(), &RunContext::default()).unwrap();
        let mut reader = hound::WavReader::new(Cursor::new(&bytes)).unwrap();
        assert!(reader.samples::<i16>().any(|sample| sample.unwrap() != 0));
        assert!(
            !results.contains(&bytes),
            "{instrument:?} rendered like another bank"
        );
        results.push(bytes);
    }
}

#[test]
fn orchestral_samples_sustain_transposed_notes_and_release_after_note_off() {
    for (instrument, pitch, velocity) in [
        (SampleInstrument::Flute, 61, 80),
        (SampleInstrument::Flute, 87, 81),
        (SampleInstrument::Violin, 56, 84),
        (SampleInstrument::Violin, 95, 85),
        (SampleInstrument::Cello, 37, 50),
        (SampleInstrument::Cello, 75, 110),
        (SampleInstrument::Viola, 61, 72),
        (SampleInstrument::Strings, 51, 85),
        (SampleInstrument::Contrabass, 35, 64),
        (SampleInstrument::Piccolo, 87, 68),
        (SampleInstrument::Oboe, 66, 88),
        (SampleInstrument::Bassoon, 43, 56),
        (SampleInstrument::Clarinet, 78, 92),
        (SampleInstrument::Horn, 67, 82),
        (SampleInstrument::Trumpet, 78, 90),
        (SampleInstrument::Trombone, 57, 75),
        (SampleInstrument::Tuba, 33, 100),
        (SampleInstrument::Erhu, 65, 60),
        (SampleInstrument::Erhu, 77, 100),
    ] {
        let note = PlaybackNote {
            unpitched: None,
            velocity: Some(velocity),
            expression: None,
            piano_delay_seconds: None,
            piano_balance_gain: None,
            tremolo: None,
            ornament_anchor: None,
            part_id: "solo".into(),
            instrument,
            pitch,
            start_seconds: 0.0,
            duration_seconds: 6.0,
        };
        let samples = render_strokes(&audio_root(), vec![note]);
        let second = 44_100 * 2;
        for window in samples[..6 * second].chunks(second / 4) {
            assert!(
                window.iter().any(|v| v.unsigned_abs() > 100),
                "{instrument:?} {pitch} dropped out"
            );
        }
        assert!(samples[6 * second..].iter().any(|v| v.unsigned_abs() > 100));
        assert!(samples.last().unwrap().unsigned_abs() < 100);
    }
}

#[test]
fn catalog_gain_scales_rendered_samples() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::copy(
        audio_root().join("salamander/A4.ogg"),
        dir.path().join("sample.ogg"),
    )
    .unwrap();
    std::fs::write(dir.path().join("manifest.json"), r#"{"instruments":{"piano":{"samples":[{"pitch":69,"ogg":"sample.ogg"}]},"violin":{"gain":2.0,"samples":[{"pitch":69,"ogg":"sample.ogg"}]}}}"#).unwrap();
    let render = |instrument| {
        // Compare raw bank levels before piano-specific acoustics.
        let bytes = render_sound_preview(
            &playback(vec![PlaybackNote {
                unpitched: None,
                velocity: None,
                expression: None,
                piano_delay_seconds: None,
                piano_balance_gain: None,
                tremolo: None,
                ornament_anchor: None,
                part_id: "part".into(),
                instrument,
                pitch: 69,
                start_seconds: 0.0,
                duration_seconds: 0.2,
            }]),
            dir.path(),
            &RunContext::default(),
        )
        .unwrap();
        hound::WavReader::new(Cursor::new(bytes))
            .unwrap()
            .samples::<i16>()
            .map(Result::unwrap)
            .collect::<Vec<_>>()
    };
    let piano = render(SampleInstrument::Piano);
    let violin = render(SampleInstrument::Violin);
    let index = piano
        .iter()
        .position(|sample| sample.unsigned_abs() > 1000)
        .unwrap();
    assert!((i32::from(violin[index]) - 2 * i32::from(piano[index])).abs() <= 1);
}

#[test]
fn plain_piano_expands_soft_dynamics_without_boosting_peaks_or_layered_samples() {
    let root = drum_catalog();
    // Two roots of the same piano use identical recordings, one with velocity layers.
    std::fs::write(
        root.path().join("manifest.json"),
        r#"{"instruments":{"piano":{"samples":[
            {"pitch":48,"gain":0,"ogg":"A4.ogg"},
            {"pitch":60,"gain":0.8,"ogg":"A4.ogg"},
            {"pitch":72,"minVelocity":1,"maxVelocity":64,"ogg":"A4.ogg"},
            {"pitch":72,"minVelocity":65,"maxVelocity":127,"ogg":"A4.ogg"}
        ]}}}"#,
    )
    .unwrap();
    let note = |pitch, velocity| PlaybackNote {
        instrument: SampleInstrument::Piano,
        unpitched: None,
        duration_seconds: 0.2,
        ..stroke(pitch, velocity, 0.)
    };
    let peak = |pitch, velocity| {
        let samples = render_strokes(root.path(), vec![note(pitch, velocity)]);
        f64::from(samples.iter().map(|v| v.unsigned_abs()).max().unwrap())
    };
    let full = peak(72, 127);
    assert!(full > 1000.);
    for (velocity, factor) in [
        (32, 0.25),
        (64, 0.5),
        (80, 0.5_f64.sqrt()),
        (96, 1.),
        (127, 1.),
    ] {
        let base = full * (f64::from(velocity) / 127.).sqrt();
        assert!((peak(72, velocity) - base).abs() <= 1.);
        assert!((peak(60, velocity) - 0.8 * base * factor).abs() <= 1.);
    }
    let invalid = playback(vec![note(48, 90)]);
    let error = render_wav(&invalid, root.path(), &RunContext::default()).unwrap_err();
    assert!(error.message.contains("gain"));
}

#[test]
fn rejects_silent_timelines() {
    let error =
        render_wav(&playback(Vec::new()), &audio_root(), &RunContext::default()).unwrap_err();
    assert_eq!(error.code, ErrorCode::UnsupportedSource);
}

#[test]
fn honours_cancellation_while_mixing() {
    let context = RunContext::new(Duration::from_secs(30));
    context.cancellation.cancel();
    let error = render_wav(
        &playback(vec![PlaybackNote {
            unpitched: None,
            velocity: None,
            expression: None,
            piano_delay_seconds: None,
            piano_balance_gain: None,
            tremolo: None,
            ornament_anchor: None,
            part_id: "part".into(),
            instrument: SampleInstrument::Piano,
            pitch: 60,
            start_seconds: 0.0,
            duration_seconds: 1.0,
        }]),
        &audio_root(),
        &context,
    )
    .unwrap_err();
    assert_eq!(error.code, ErrorCode::Cancelled);
}

#[test]
fn reports_missing_catalog_and_corrupt_sample_paths() {
    let dir = tempfile::tempdir().unwrap();
    let timeline = playback(vec![PlaybackNote {
        unpitched: None,
        velocity: None,
        expression: None,
        piano_delay_seconds: None,
        piano_balance_gain: None,
        tremolo: None,
        ornament_anchor: None,
        part_id: "part".into(),
        instrument: SampleInstrument::Piano,
        pitch: 69,
        start_seconds: 0.0,
        duration_seconds: 0.25,
    }]);
    let error = render_wav(&timeline, dir.path(), &RunContext::default()).unwrap_err();
    assert!(error.message.contains("manifest.json"));

    std::fs::write(
        dir.path().join("manifest.json"),
        r#"{"instruments":{"piano":{"samples":[{"pitch":69,"ogg":"bad.ogg"}]}}}"#,
    )
    .unwrap();
    std::fs::write(dir.path().join("bad.ogg"), b"not audio").unwrap();
    let error = render_wav(&timeline, dir.path(), &RunContext::default()).unwrap_err();
    assert!(error.message.contains("bad.ogg"));
}

fn stroke(pitch: u8, velocity: u8, start_seconds: f64) -> PlaybackNote {
    PlaybackNote {
        unpitched: ossia_types::DrumSound::from_midi(pitch).map(Into::into),
        velocity: Some(velocity),
        expression: None,
        piano_delay_seconds: None,
        piano_balance_gain: None,
        tremolo: None,
        ornament_anchor: None,
        part_id: "kit".into(),
        instrument: SampleInstrument::Drums,
        pitch,
        start_seconds,
        duration_seconds: 0.02,
    }
}

// Distinct long samples keep these tests independent of the installed drum recordings.
fn drum_catalog() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    for key in ["A3", "A4", "A5"] {
        let file = format!("{key}.ogg");
        std::fs::copy(
            audio_root().join("salamander").join(&file),
            root.path().join(file),
        )
        .unwrap();
    }
    std::fs::write(
        root.path().join("manifest.json"),
        r#"{"instruments":{"drums":{
        "mapping":"exact","oneShot":true,
        "chokeGroups":[{"targets":[46],"triggers":[42,44],"fadeMs":12}],
        "samples":[
        {"pitch":36,"minVelocity":1,"maxVelocity":127,"ogg":"A3.ogg"},
        {"pitch":38,"minVelocity":1,"maxVelocity":64,"ogg":"A3.ogg"},
        {"pitch":38,"minVelocity":65,"maxVelocity":127,"ogg":"A4.ogg"},
        {"pitch":38,"minVelocity":65,"maxVelocity":127,"ogg":"A5.ogg"},
        {"pitch":42,"minVelocity":1,"maxVelocity":127,"ogg":"A4.ogg"},
        {"pitch":44,"minVelocity":1,"maxVelocity":127,"ogg":"A5.ogg"},
        {"pitch":46,"minVelocity":1,"maxVelocity":127,"ogg":"A3.ogg"}
    ]}}}"#,
    )
    .unwrap();
    root
}

fn render_strokes(root: &std::path::Path, notes: Vec<PlaybackNote>) -> Vec<i16> {
    let bytes = render_wav(&playback(notes), root, &RunContext::default()).unwrap();
    hound::WavReader::new(Cursor::new(bytes))
        .unwrap()
        .samples::<i16>()
        .map(Result::unwrap)
        .collect()
}

#[test]
fn drums_require_exact_keys_and_velocity_layers() {
    let root = drum_catalog();
    for (pitch, velocity) in [(37, 80), (38, 0), (38, 128)] {
        let notes = playback(vec![stroke(pitch, velocity, 0.0)]);
        assert!(render_wav(&notes, root.path(), &RunContext::default()).is_err());
    }
    let hit = |key, velocity| render_strokes(root.path(), vec![stroke(key, velocity, 0.0)]);
    assert!(hit(38, 64) == hit(46, 64));
    assert!(hit(38, 65) == hit(42, 65));
    assert!(hit(38, 65) != hit(38, 127));
    let mut default = stroke(38, 80, 0.0);
    default.velocity = None;
    assert!(render_strokes(root.path(), vec![default]) == hit(38, 80));
}

#[test]
fn drums_rotate_per_layer_in_manifest_order_and_ring_past_note_off() {
    let root = drum_catalog();
    let render = |keys: [u8; 4]| {
        render_strokes(
            root.path(),
            vec![
                stroke(keys[0], 65, 0.0),
                stroke(keys[1], 45, 0.125),
                stroke(keys[2], 110, 0.25),
                stroke(keys[3], 110, 0.375),
            ],
        )
    };
    let attacks = render([38; 4]);
    assert!(attacks == render([42, 36, 44, 42]));
    assert!(attacks[2 * 44_100..].iter().any(|v| *v != 0));
}

#[test]
fn closed_and_pedal_hats_choke_all_open_tails_only_on_the_same_kit() {
    let root = drum_catalog();
    for key in [42, 44] {
        let closing = stroke(key, 90, 0.25);
        let mut notes = vec![stroke(46, 90, 0.0), stroke(46, 90, 0.125), closing.clone()];
        let choked = render_strokes(root.path(), notes.clone());
        let closed = render_strokes(root.path(), vec![closing]);
        let after = 2 * 44_100 * 27 / 100;
        assert!(choked[after..] == closed[after..]);
        assert!(choked[..after] != closed[..after]);
        notes[2].part_id = "other".into();
        let ringing = render_strokes(root.path(), notes);
        assert!(ringing[after..] != closed[after..]);
    }
}

#[test]
fn bundled_drums_cover_all_recorded_keys_and_velocity_boundaries() {
    let catalog: serde_json::Value =
        serde_json::from_slice(&std::fs::read(audio_root().join("manifest.json")).unwrap())
            .unwrap();
    let samples = catalog["instruments"]["drums"]["samples"]
        .as_array()
        .unwrap();
    let mut notes = Vec::new();
    let keys = samples
        .iter()
        .map(|s| s["pitch"].as_u64().unwrap() as u8)
        .collect::<std::collections::BTreeSet<_>>();
    // Recording coverage is independent of LilyPond's larger notation vocabulary.
    for key in [36, 38, 42, 44, 46, 49, 51, 69, 70] {
        assert!(keys.contains(&key));
    }
    for key in keys {
        // Cabasa and maracas use LilyPond’s percussion style outside drums-style.
        assert!(matches!(key, 69 | 70) || ossia_types::DrumSound::from_midi(key).is_some());
        for velocity in 1..=127 {
            let matches = samples
                .iter()
                .filter(|sample| {
                    sample["pitch"] == key
                        && sample["minVelocity"].as_u64().unwrap() <= velocity
                        && sample["maxVelocity"].as_u64().unwrap() >= velocity
                })
                .count();
            assert!(matches > 0, "missing MIDI key {key}, velocity {velocity}");
            if matches!(key, 38 | 42) {
                assert!(
                    matches >= 2,
                    "missing repeated takes for key {key}, velocity {velocity}"
                );
            }
        }
        let layers = samples
            .iter()
            .filter(|sample| sample["pitch"] == key)
            .map(|sample| sample["minVelocity"].as_u64().unwrap())
            .collect::<std::collections::BTreeSet<_>>();
        assert!(layers.len() >= 3, "missing layers for key {key}");
        notes.push(stroke(key, 80, notes.len() as f64 * 0.125));
    }
    let count = notes.len();
    let samples = render_strokes(&audio_root(), notes);
    assert!(
        samples
            .chunks(2 * 44100 / 8)
            .take(count)
            .all(|segment| segment.iter().any(|value| *value != 0))
    );
}

#[test]
fn excerpt_fades_the_mix_at_the_requested_boundary() {
    let root = drum_catalog();
    let mut timeline = playback(vec![stroke(46, 110, 0.0), stroke(38, 80, 0.495)]);
    timeline.duration_seconds = 0.5;
    let whole = render_strokes(root.path(), timeline.notes.clone());
    let mut context = RunContext::default();
    context.audio_excerpt = true;
    let bytes = render_wav(&timeline, root.path(), &context).unwrap();
    let excerpt = hound::WavReader::new(Cursor::new(bytes))
        .unwrap()
        .samples::<i16>()
        .map(Result::unwrap)
        .collect::<Vec<_>>();
    assert_eq!(excerpt.len(), 44_100);
    let fade = excerpt.len() - 441 * 2;
    assert!(excerpt[..fade] == whole[..fade]);
    assert!(excerpt[fade..] != whole[fade..excerpt.len()]);
    assert_eq!(&excerpt[excerpt.len() - 2..], &[0; 2]);
}

#[test]
fn bundled_backbeat_keeps_headroom_and_audible_cymbal_tail() {
    let mut notes = Vec::new();
    for beat in 0..8 {
        let start = f64::from(beat) * 0.25;
        notes.push(stroke(42, 82, start));
        if beat % 2 == 0 {
            notes.push(stroke(if beat % 4 == 0 { 36 } else { 38 }, 105, start));
        }
    }
    notes.push(stroke(49, 110, 2.0));
    let samples = render_strokes(&audio_root(), notes);
    assert!(
        samples
            .iter()
            .all(|value| !matches!(*value, i16::MIN | i16::MAX))
    );
    assert!(
        samples[3 * 44_100 * 2..]
            .iter()
            .any(|v| v.unsigned_abs() > 16)
    );
}

#[test]
fn melodic_bank_can_rotate_layered_transposed_one_shots_and_choke_by_root() {
    let root = drum_catalog();
    std::fs::write(
        root.path().join("manifest.json"),
        r#"{"instruments":{"guitar":{
        "oneShot":true,
        "chokeGroups":[{"targets":[60],"triggers":[72],"fadeMs":40}],
        "samples":[
            {"pitch":60,"minVelocity":1,"maxVelocity":70,"ogg":"A3.ogg"},
            {"pitch":60,"minVelocity":71,"maxVelocity":127,"ogg":"A4.ogg"},
            {"pitch":60,"minVelocity":71,"maxVelocity":127,"ogg":"A5.ogg"},
            {"pitch":72,"ogg":"A5.ogg"}
        ]}}}"#,
    )
    .unwrap();
    let note = |pitch, velocity, time| PlaybackNote {
        instrument: SampleInstrument::Guitar,
        unpitched: None,
        ..stroke(pitch, velocity, time)
    };
    let render = |notes| render_strokes(root.path(), notes);
    let first = note(61, 71, 0.0);
    let second = note(61, 105, 0.125);
    let mute = note(73, 90, 0.25);
    let single = render(vec![first.clone()]);
    let layered = render(vec![first.clone(), second.clone()]);
    assert!(layered[..11024] == single[..11024]);
    assert!(layered != render(vec![note(61, 70, 0.), second.clone()]));
    let ring = render(vec![first, second, mute.clone()]);
    let muted = render(vec![mute]);
    assert!(ring[24_000..25_000] != muted[24_000..25_000]);
    assert!(ring[26_000..] == muted[26_000..]);
    assert!(single.len() > 2 * 44_100);
    assert!(single.len() < render(vec![note(60, 71, 0.)]).len());
}

#[test]
fn unlayered_samples_follow_velocity_independently_of_mapping_and_release() {
    let root = drum_catalog();
    let render = |mut bank: serde_json::Value, pitch, velocity| {
        bank["samples"] = serde_json::json!([{"pitch":60,"ogg":"A4.ogg"}]);
        let catalog = serde_json::json!({"instruments":{"violin":bank}});
        std::fs::write(root.path().join("manifest.json"), catalog.to_string()).unwrap();
        render_strokes(
            root.path(),
            vec![PlaybackNote {
                instrument: SampleInstrument::Violin,
                unpitched: None,
                ..stroke(pitch, velocity, 0.)
            }],
        )
    };
    let default = render(serde_json::json!({}), 60, 30);
    assert!(
        default
            == render(
                serde_json::json!({"mapping":"exact","oneShot":false,"releaseMs":350}),
                60,
                30
            )
    );
    let loud = render(serde_json::json!({}), 60, 120);
    let peak = |samples: &[i16]| samples.iter().map(|v| v.unsigned_abs()).max().unwrap();
    assert!(peak(&loud).abs_diff(2 * peak(&default)) <= 1);
    assert!(default != render(serde_json::json!({}), 61, 30));
    let short = render(serde_json::json!({"releaseMs":40}), 60, 30);
    assert!(short[12_000..].iter().all(|v| *v == 0));
    assert!(default[12_000..].iter().any(|v| *v != 0));
}

#[test]
fn excerpt_skips_prior_one_shots_before_rotation_but_keeps_gated_notes() {
    let root = drum_catalog();
    std::fs::write(
        root.path().join("manifest.json"),
        r#"{"instruments":{
            "guitar":{"oneShot":true,"samples":[{"pitch":60,"ogg":"A3.ogg"},{"pitch":60,"ogg":"A4.ogg"}]},
            "violin":{"samples":[{"pitch":60,"ogg":"A5.ogg"}]}
        }}"#,
    ).unwrap();
    let note = |instrument, start_seconds| PlaybackNote {
        instrument,
        start_seconds,
        duration_seconds: 0.15,
        unpitched: None,
        ..stroke(60, 80, 0.0)
    };
    let mut context = RunContext::default();
    context.audio_excerpt = true;
    let render = |notes| {
        let mut timeline = playback(notes);
        timeline.duration_seconds = 0.5;
        render_wav(&timeline, root.path(), &context).unwrap()
    };
    let earlier = note(SampleInstrument::Guitar, -0.2);
    let next = note(SampleInstrument::Guitar, 0.25);
    let held = note(SampleInstrument::Violin, -0.2);
    let actual = render(vec![earlier.clone(), held.clone(), next.clone()]);
    // Skipping a prior one-shot changes neither seating nor take rotation.
    assert!(actual == render(vec![held.clone(), next.clone()]));
    let solo = render(vec![held.clone()]);
    assert!(solo == render(vec![earlier.clone(), held]));
    // The clipped note has 150 ms left after entering at 200 ms.
    let mut full = note(SampleInstrument::Violin, 0.0);
    full.duration_seconds = 0.35;
    let full = render_strokes(root.path(), vec![full]);
    let offset = 8820 * 2;
    let excerpt = hound::WavReader::new(Cursor::new(&solo))
        .unwrap()
        .samples::<i16>()
        .take(8000)
        .map(Result::unwrap)
        .collect::<Vec<_>>();
    assert!(excerpt == full[offset..offset + excerpt.len()]);
    assert!(actual != render(vec![next]));
    let silent = render(vec![earlier]);
    assert!(
        hound::WavReader::new(Cursor::new(silent))
            .unwrap()
            .samples::<i16>()
            .all(|value| value.unwrap() == 0)
    );
}

#[test]
fn managed_render_lists_unavailable_banks_and_keeps_piano_independent() {
    let note = |instrument| PlaybackNote {
        unpitched: None,
        velocity: None,
        expression: None,
        piano_delay_seconds: None,
        piano_balance_gain: None,
        tremolo: None,
        ornament_anchor: None,
        part_id: "test".into(),
        instrument,
        pitch: 60,
        start_seconds: 0.0,
        duration_seconds: 0.3,
    };
    let mut context = RunContext::default();
    context.sound_banks = Some(std::collections::HashMap::from([
        ("guitar", Err("download")),
        ("violin", Err("enable")),
    ]));
    let mixed = playback(vec![
        note(SampleInstrument::Guitar),
        note(SampleInstrument::Violin),
        note(SampleInstrument::Guitar),
    ]);
    let error = render_wav(&mixed, &audio_root(), &context).unwrap_err();
    assert_eq!(error.code, ErrorCode::RuntimeUnavailable);
    assert_eq!(
        error.detail.unwrap()["sounds"],
        serde_json::json!({"guitar":"download","violin":"enable"})
    );
    let piano = playback(vec![note(SampleInstrument::Piano)]);
    assert!(render_wav(&piano, &audio_root(), &context).is_ok());
}

#[test]
fn bowed_cello_sustains_do_not_repeat_the_recorded_release() {
    let root = audio_root();
    let catalog: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join("manifest.json")).unwrap()).unwrap();
    let mut swells = Vec::new();
    for entry in catalog["instruments"]["cello"]["samples"]
        .as_array()
        .unwrap()
    {
        let pitch = entry["pitch"].as_u64().unwrap() as u8;
        let note = PlaybackNote {
            instrument: SampleInstrument::Cello,
            unpitched: None,
            duration_seconds: 6.0,
            ..stroke(pitch, 80, 0.)
        };
        let samples = render_strokes(&root, vec![note]);
        // Ignore the initial bow attack. A loop must not fade to the recorded
        // release and jump back to full sustain within a few hundred ms.
        let levels = samples[..6 * 44100 * 2]
            .as_chunks::<{ 4410 * 2 }>()
            .0
            .iter()
            .skip(8)
            .map(|chunk| chunk.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>())
            .collect::<Vec<_>>();
        if levels
            .windows(4)
            .any(|w| w[1..].iter().any(|level| *level > 8.0 * w[0]))
        {
            swells.push(pitch);
        }
    }
    assert!(
        swells.is_empty(),
        "repeated cello swells at MIDI keys {swells:?}"
    );
}

#[test]
fn piano_tremolo_uses_sample_offset_and_fade_in_wav() {
    // Compare both velocities on the same recording, independent of installed layers.
    let root = drum_catalog();
    std::fs::write(
        root.path().join("manifest.json"),
        r#"{"instruments":{"piano":{"samples":[{"pitch":69,"ogg":"A4.ogg"}]}}}"#,
    )
    .unwrap();
    let mut note = PlaybackNote {
        instrument: SampleInstrument::Piano,
        unpitched: None,
        duration_seconds: 0.4,
        ..stroke(69, 127, 0.)
    };
    // Crop the dry sample before the room response adds its own history.
    let dry = |stroke| {
        let wav =
            render_sound_preview(&playback(vec![stroke]), root.path(), &RunContext::default())
                .unwrap();
        hound::WavReader::new(Cursor::new(wav))
            .unwrap()
            .samples::<i16>()
            .map(Result::unwrap)
            .collect::<Vec<_>>()
    };
    let original = dry(note.clone());
    note.velocity = Some(32);
    note.tremolo = Some(ossia_types::PianoTremolo {
        gain: 0.5,
        offset_seconds: 0.1,
        fade_seconds: 0.05,
    });
    let rendered = dry(note);
    assert_eq!(original.len(), rendered.len());
    assert!(rendered.iter().any(|v| v.unsigned_abs() > 100));
    for frame in 0..8820 {
        let gain = 0.5 * (32.0_f64 / 127.).sqrt() * (frame as f64 / 2205.).min(1.);
        let expected = f64::from(original[2 * (frame + 4410)]) * gain;
        assert!((f64::from(rendered[2 * frame]) - expected).abs() <= 1.);
    }
}

#[test]
fn calibrated_piano_blends_adjacent_layers_at_the_same_transposed_frame() {
    let root = drum_catalog();
    let note = |velocity| PlaybackNote {
        instrument: SampleInstrument::Piano,
        unpitched: None,
        duration_seconds: 0.12,
        ..stroke(61, velocity, 0.)
    };
    let manifest = root.path().join("manifest.json");
    let recording = |name| {
        let catalog =
            serde_json::json!({"instruments":{"piano":{"samples":[{"pitch":60,"ogg":name}]}}});
        std::fs::write(&manifest, catalog.to_string()).unwrap();
        render_strokes(root.path(), vec![note(127)])
    };
    let soft = recording("A3.ogg");
    let middle = recording("A4.ogg");
    let loud = recording("A5.ogg");
    std::fs::write(
        &manifest,
        r#"{"instruments":{"piano":{"pianoVelocities":[48,80,112],"samples":[
      {"pitch":60,"minVelocity":64,"maxVelocity":95,"ogg":"A4.ogg","correlationToNext":0.5},
      {"pitch":60,"minVelocity":1,"maxVelocity":63,"ogg":"A3.ogg","correlationToNext":1.0},
      {"pitch":60,"minVelocity":96,"maxVelocity":127,"ogg":"A5.ogg"}
    ]}}}"#,
    )
    .unwrap();
    let third = 1.0 / 3.0_f64.sqrt();
    for (velocity, weights) in [
        (1, [1., 0., 0.]),
        (48, [1., 0., 0.]),
        (64, [0.5, 0.5, 0.]),
        (80, [0., 1., 0.]),
        (96, [0., third, third]),
        (112, [0., 0., 1.]),
        (127, [0., 0., 1.]),
    ] {
        let actual = render_strokes(root.path(), vec![note(velocity)]);
        let gain = (f64::from(velocity) / 127.).sqrt()
            * 2.0_f64.powf(f64::from(velocity.min(96)) / 32. - 3.);
        for (frame, &value) in actual.iter().enumerate() {
            let expected = gain
                * (weights[0] * f64::from(soft[frame])
                    + weights[1] * f64::from(middle[frame])
                    + weights[2] * f64::from(loud[frame]));
            assert!(
                (f64::from(value) - expected).abs() < 1.5,
                "velocity {velocity} frame {frame}"
            );
        }
    }
}

#[test]
fn piano_balance_scales_both_layers_without_changing_other_instruments() {
    let render = |instrument, piano_balance_gain| {
        let note = PlaybackNote {
            instrument,
            unpitched: None,
            duration_seconds: 0.3,
            piano_balance_gain,
            ..stroke(60, 64, 0.)
        };
        render_strokes(&audio_root(), vec![note])
    };
    let piano = SampleInstrument::Piano;
    let full = render(piano, None);
    let half = render(piano, Some(0.5));
    assert_eq!(full.len(), half.len());
    assert!(full.iter().any(|x| x.unsigned_abs() > 100));
    assert!(
        full.iter()
            .zip(half)
            .all(|(&a, b)| (i32::from(a) - 2 * i32::from(b)).abs() <= 1)
    );
    for gain in [0., -1., 1.5, f64::NAN] {
        assert!(render(piano, Some(gain)) == full);
    }
    let guitar = SampleInstrument::Guitar;
    assert!(render(guitar, Some(0.5)) == render(guitar, None));
}

#[test]
fn sustained_expression_scales_the_waveform_through_release() {
    let mut note = PlaybackNote {
        instrument: SampleInstrument::Flute,
        unpitched: None,
        duration_seconds: 1.,
        ..stroke(74, 70, 0.)
    };
    let plain = render_strokes(&audio_root(), vec![note.clone()]);
    note.expression = Some(ossia_types::NoteExpression {
        end_gain: 0.7,
        legato: false,
    });
    let shaped = render_strokes(&audio_root(), vec![note.clone()]);
    assert_eq!(plain.len(), shaped.len());
    for (frame, (dry, wet)) in plain.iter().zip(&shaped).enumerate() {
        let expected = f64::from(*dry) * (1. - 0.3 * (frame as f64 / 88200.).min(1.));
        assert!((expected - f64::from(*wet)).abs() <= 2.);
    }
    note.instrument = SampleInstrument::Guitar;
    let guitar = render_strokes(&audio_root(), vec![note.clone()]);
    note.expression = None;
    assert_eq!(guitar, render_strokes(&audio_root(), vec![note]));
}

#[test]
fn pace_piano_delay_shifts_the_waveform_but_keeps_the_release() {
    let mut note = stroke(60, 80, 0.);
    note.instrument = SampleInstrument::Piano;
    note.duration_seconds = 0.5;
    note.unpitched = None;
    let plain = render_strokes(&audio_root(), vec![note.clone()]);
    note.piano_delay_seconds = Some(0.02);
    let shifted = render_strokes(&audio_root(), vec![note]);
    let onset = |samples: &[i16]| samples.iter().position(|v| *v != 0).unwrap();
    assert_eq!(onset(&shifted) - onset(&plain), 2 * 882);
    assert!(plain.len().abs_diff(shifted.len()) <= 2);
}

#[test]
fn held_piano_string_responds_to_an_octave_only_while_open() {
    let support = PlaybackNote {
        instrument: SampleInstrument::Piano,
        unpitched: None,
        duration_seconds: 0.4,
        ..stroke(57, 70, 0.)
    };
    let attack = PlaybackNote {
        instrument: SampleInstrument::Piano,
        unpitched: None,
        duration_seconds: 0.6,
        ..stroke(69, 85, 0.2)
    };
    let root = audio_root();
    let bass = render_strokes(&root, vec![support.clone()]);
    let top = render_strokes(&root, vec![attack.clone()]);
    let duet = render_strokes(&root, vec![support.clone(), attack.clone()]);
    let mut peak = 0;
    for (i, &value) in duet.iter().enumerate() {
        let difference =
            (i32::from(value) - i32::from(*bass.get(i).unwrap_or(&0)) - i32::from(top[i])).abs();
        if !(8820 * 2..=24000 * 2).contains(&i) {
            assert!(difference <= 1);
        }
        peak = peak.max(difference);
    }
    assert!(peak > 5);
}

#[test]
fn late_reverb_preserves_attacks_and_excerpt_bounds_and_skips_previews() {
    let mut note = stroke(60, 80, 0.);
    note.instrument = SampleInstrument::Guitar;
    note.unpitched = None;
    note.duration_seconds = 0.3;
    let score = playback(vec![note]);
    let root = audio_root();
    let render = |ctx: &RunContext| {
        let bytes = render_wav(&score, &root, ctx).unwrap();
        hound::WavReader::new(Cursor::new(bytes))
            .unwrap()
            .samples::<i16>()
            .map(Result::unwrap)
            .collect::<Vec<_>>()
    };
    let mut context = RunContext::default();
    let dry = render(&context);
    let preview = render_sound_preview(&score, &root, &context).unwrap();
    context.reverb = Some(ossia_types::Reverb::ConcertHall);
    let wet = render(&context);
    assert_eq!(&dry[..2000], &wet[..2000]);
    assert_eq!(wet.len(), dry.len() + 2 * 44100 * 19 / 10);
    assert!(
        wet[dry.len()..]
            .as_chunks::<2>()
            .0
            .iter()
            .any(|p| p[0].abs_diff(p[1]) > 5)
    );
    assert!(wet[wet.len() - 1000..].iter().all(|s| s.unsigned_abs() < 4));
    assert!(render_sound_preview(&score, &root, &context).unwrap() == preview);
    context.audio_excerpt = true;
    let excerpt = render(&context);
    assert_eq!(excerpt.len(), 2 * 13230);
    assert_eq!(&excerpt[..20000], &wet[..20000]);
    assert_eq!(excerpt.last(), Some(&0));
}
