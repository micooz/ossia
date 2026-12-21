use midly::{MidiMessage, Smf, TrackEventKind};
use std::path::PathBuf;

#[test]
#[ignore = "requires OSSIA_TEST_BASIC_PITCH_MODEL"]
fn real_model_transcribes_harmonic_arpeggio_to_balanced_midi() {
    let model = std::env::var_os("OSSIA_TEST_BASIC_PITCH_MODEL").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let wav_path = match std::env::var_os("OSSIA_TEST_BASIC_PITCH_WAV") {
        Some(p) => PathBuf::from(p),
        None => {
            let p = dir.path().join("arpeggio.wav");
            let spec = hound::WavSpec {
                channels: 1,
                sample_rate: 44_100,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            };
            let mut w = hound::WavWriter::create(&p, spec).unwrap();
            let freqs = [(0.2f32, 261.63f32), (0.9, 329.63), (1.6, 392.00)];
            for i in 0..(44_100 * 3) {
                let t = i as f32 / 44_100.0;
                let mut sample = 0.0f32;
                for &(onset, f0) in &freqs {
                    if t >= onset {
                        let dt = t - onset;
                        let env = (-dt * 2.0).exp() * (1.0 - (-dt * 100.0).exp());
                        for h in 1..=5 {
                            let amp = 0.35 / (h as f32);
                            sample +=
                                env * amp * (2.0 * std::f32::consts::PI * f0 * h as f32 * dt).sin();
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
    ossia_models::basic_pitch::run(&[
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
    eprintln!("Basic Pitch decoded {} notes: {pitches:?}", pitches.len());
    assert!(pitches.contains(&60) && pitches.contains(&64) && pitches.contains(&67));
    assert_eq!(active, [0; 128], "every note must be released");
}
