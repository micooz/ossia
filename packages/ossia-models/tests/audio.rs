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

#[test]
fn rejects_oversize_overlong_and_nonfinite_wavs_before_inference() {
    let file = tempfile::NamedTempFile::new().unwrap();
    file.as_file().set_len(128 * 1024 * 1024 + 1).unwrap();
    assert!(read_mono(file.path())
        .unwrap_err()
        .to_string()
        .contains("128 MiB"));
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 8000,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    for value in [f32::NAN, f32::INFINITY, f32::MAX] {
        let mut wav = hound::WavWriter::create(file.path(), spec).unwrap();
        wav.write_sample(value).unwrap();
        wav.write_sample(value).unwrap();
        wav.finalize().unwrap();
        assert!(read_mono(file.path()).is_err());
    }
    let mut header = std::fs::read(file.path()).unwrap();
    let data = header.windows(4).position(|b| b == b"data").unwrap() + 4;
    let size = (8000u32 * 1800 + 1) * 8;
    header[data..data + 4].copy_from_slice(&size.to_le_bytes());
    header[4..8].copy_from_slice(&(size + data as u32 - 4).to_le_bytes());
    std::fs::write(file.path(), header).unwrap();
    assert!(read_mono(file.path())
        .unwrap_err()
        .to_string()
        .contains("30 minute"));
}

#[test]
fn stereo_read_and_write_preserve_channels() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let left = vec![0.5f32; 441];
    let right = vec![-0.25f32; 441];
    write_stereo_wav(file.path(), 44_100, &left, &right).unwrap();
    let (rate, [rl, rr]) = read_stereo(file.path()).unwrap();
    assert_eq!(rate, 44_100);
    assert_eq!(rl.len(), 441);
    assert!(rl.iter().all(|v| (v - 0.5).abs() < 1e-3));
    assert!(rr.iter().all(|v| (v + 0.25).abs() < 1e-3));

    // Mono input is duplicated cleanly to stereo.
    let mono_file = tempfile::NamedTempFile::new().unwrap();
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(mono_file.path(), spec).unwrap();
    for _ in 0..200 {
        writer.write_sample(16384i16).unwrap();
    }
    writer.finalize().unwrap();
    let [ml, mr] = read_stereo_at_rate(mono_file.path(), 44_100).unwrap();
    assert_eq!(ml, mr);
    assert!(ml.iter().all(|v| (v - 0.5).abs() < 1e-3));
}
