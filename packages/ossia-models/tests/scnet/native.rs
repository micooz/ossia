use std::ffi::OsString;

#[test]
#[ignore = "requires OSSIA_TEST_SCNET_MODEL"]
fn real_model_separates_audio_into_requested_stems() {
    let model = std::env::var_os("OSSIA_TEST_SCNET_MODEL").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("input.wav");
    // Synthesize a 2-second 44.1 kHz stereo clip (centered vocal-band tone + panned bass/chime).
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&input, spec).unwrap();
    let n = 44_100 * 2;
    for i in 0..n {
        let t = i as f32 / 44_100.0;
        let center = 0.35 * (2.0 * std::f32::consts::PI * 523.25 * t).sin();
        let left_only = 0.25 * (2.0 * std::f32::consts::PI * 110.0 * t).sin();
        let right_only = 0.2 * (2.0 * std::f32::consts::PI * 1760.0 * t).sin();
        writer
            .write_sample(((center + left_only).clamp(-1.0, 1.0) * 32767.0) as i16)
            .unwrap();
        writer
            .write_sample(((center + right_only).clamp(-1.0, 1.0) * 32767.0) as i16)
            .unwrap();
    }
    writer.finalize().unwrap();

    let out_dir = dir.path().join("stems");
    let stems = OsString::from(r#"["vocals","accompaniment"]"#);
    ossia_models::scnet::run(&[
        model,
        input.as_os_str().to_owned(),
        out_dir.as_os_str().to_owned(),
        stems,
    ])
    .unwrap();

    for name in ["vocals.wav", "accompaniment.wav"] {
        let path = out_dir.join(name);
        let mut reader = hound::WavReader::open(&path).unwrap();
        assert_eq!(reader.spec().channels, 2);
        assert_eq!(reader.spec().sample_rate, 44_100);
        assert_eq!(reader.duration() as usize, n);
        let samples: Vec<i16> = reader.samples::<i16>().map(|s| s.unwrap()).collect();
        assert!(
            samples.iter().any(|&s| s != 0),
            "{name} should be non-silent"
        );
    }
}
