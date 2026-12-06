use super::*;
#[test]
fn resample_preserves_constant_and_duration() {
    let input = vec![0.5; 44_100];
    let output = resample_to(&input, 44_100, TARGET_RATE);
    assert_eq!(output.len(), 16_000);
    assert!(output.iter().all(|v| (v - 0.5).abs() < 0.00001));
}
#[test]
fn resample_rejects_out_of_band_tones() {
    let input: Vec<f32> = (0..48_000)
        .map(|i| (2.0 * std::f32::consts::PI * 12_000.0 * i as f32 / 48_000.0).sin())
        .collect();
    let output = resample_to(&input, 48_000, TARGET_RATE);
    let rms = (output[100..output.len() - 100]
        .iter()
        .map(|v| v * v)
        .sum::<f32>()
        / (output.len() - 200) as f32)
        .sqrt();
    assert!(rms < 0.01, "out-of-band RMS {rms}");
}

#[test]
fn reads_and_downmixes_stereo_wav() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 48_000,
        bits_per_sample: 24,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::new(file.reopen().unwrap(), spec).unwrap();
    for _ in 0..480 {
        writer.write_sample(4_194_304i32).unwrap();
        writer.write_sample(0i32).unwrap();
    }
    writer.finalize().unwrap();
    let samples = read_wav(file.path()).unwrap();
    assert_eq!(samples.len(), 160);
    assert!(samples.iter().all(|sample| (sample - 0.25).abs() < 0.00001));
    let beat_samples = read_wav_at_rate(file.path(), 22_050).unwrap();
    assert_eq!(beat_samples.len(), 220);
    assert!(beat_samples
        .iter()
        .all(|sample| (sample - 0.25).abs() < 0.00001));
}
