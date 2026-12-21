use midly::{MidiMessage, Smf, TrackEventKind};
use std::path::PathBuf;

#[test]
#[ignore = "requires OSSIA_TEST_ROSVOT_MODEL"]
fn real_model_transcribes_vocal_melody_to_balanced_midi() {
    let model = std::env::var_os("OSSIA_TEST_ROSVOT_MODEL").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let wav_path = match std::env::var_os("OSSIA_TEST_ROSVOT_WAV") {
        Some(p) => PathBuf::from(p),
        None => {
            // Synthesize a 3-second vowel-like vocal melody (C4 -> D4 -> E4 with light vibrato).
            let p = dir.path().join("vocal.wav");
            let spec = hound::WavSpec {
                channels: 1,
                sample_rate: 24_000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            };
            let mut w = hound::WavWriter::create(&p, spec).unwrap();
            let notes = [
                (0.2f32, 1.0, 261.63f32),
                (1.05, 1.85, 293.66),
                (1.9, 2.75, 329.63),
            ];
            for i in 0..(24_000 * 3) {
                let t = i as f32 / 24_000.0;
                let mut sample = 0.0f32;
                for &(start, end, f0) in &notes {
                    if t >= start && t <= end {
                        let dt = t - start;
                        let env = (dt / 0.03).min(1.0) * ((end - t) / 0.03).min(1.0);
                        let vib = 1.0 + 0.008 * (2.0 * std::f32::consts::PI * 5.5 * dt).sin();
                        for h in 1..=6 {
                            let f = f0 * vib * h as f32;
                            // Simple formant-like envelope emphasizing 500–1200 Hz.
                            let formant = 1.0 / (1.0 + ((f - 700.0) / 500.0).powi(2));
                            sample +=
                                env * 0.4 * formant * (2.0 * std::f32::consts::PI * f * dt).sin();
                        }
                    }
                }
                w.write_sample((sample.clamp(-1.0, 1.0) * 32767.0) as i16)
                    .unwrap();
            }
            w.finalize().unwrap();
            p
        }
    };

    let output = dir.path().join("output.mid");
    ossia_models::rosvot::run(&[
        model,
        wav_path.as_os_str().to_owned(),
        output.as_os_str().to_owned(),
    ])
    .unwrap();

    let data = std::fs::read(&output).unwrap();
    let smf = Smf::parse(&data).unwrap();
    assert_eq!(smf.tracks.len(), 1);
    let mut active = [0u32; 128];
    let mut pitches = Vec::new();
    for event in &smf.tracks[0] {
        if let TrackEventKind::Midi { message, .. } = event.kind {
            match message {
                MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => {
                    pitches.push(key.as_int());
                    active[key.as_int() as usize] += 1;
                }
                MidiMessage::NoteOff { key, .. } | MidiMessage::NoteOn { key, .. } => {
                    let count = &mut active[key.as_int() as usize];
                    assert!(*count > 0, "unmatched note-off for pitch {}", key.as_int());
                    *count -= 1;
                }
                _ => {}
            }
        }
    }
    eprintln!("ROSVOT decoded {} notes: {pitches:?}", pitches.len());
    assert!(pitches.contains(&60) && pitches.contains(&62) && pitches.contains(&64));
    assert_eq!(active, [0; 128], "every note must be released");
}
