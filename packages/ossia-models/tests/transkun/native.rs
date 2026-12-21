use midly::{MidiMessage, Smf, TrackEventKind};
use std::path::PathBuf;

#[test]
#[ignore = "requires OSSIA_TEST_TRANSKUN_MODEL and optional OSSIA_TEST_TRANSKUN_WAV"]
fn real_model_transcribes_piano_audio_to_balanced_midi() {
    let model = std::env::var_os("OSSIA_TEST_TRANSKUN_MODEL").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let wav_path = match std::env::var_os("OSSIA_TEST_TRANSKUN_WAV") {
        Some(p) => PathBuf::from(p),
        None => {
            // Synthesize a 3-second piano-like harmonic C-major arpeggio (C4, E4, G4) at 44.1 kHz.
            let p = dir.path().join("piano.wav");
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
                        let env = (-dt * 2.5).exp() * (1.0 - (-dt * 120.0).exp());
                        for h in 1..=6 {
                            let amp = 0.35 / (h as f32).powf(1.2);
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
    ossia_models::transkun::run(&[
        model,
        wav_path.as_os_str().to_owned(),
        output.as_os_str().to_owned(),
    ])
    .unwrap();

    let data = std::fs::read(&output).unwrap();
    let smf = Smf::parse(&data).unwrap();
    assert_eq!(smf.tracks.len(), 1);
    let mut active = [0u32; 128];
    let mut attacks = 0usize;
    let mut pitches = Vec::new();
    for event in &smf.tracks[0] {
        if let TrackEventKind::Midi { message, .. } = event.kind {
            match message {
                MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => {
                    attacks += 1;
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
    eprintln!("Transkun decoded {attacks} notes: {pitches:?}");
    assert!(attacks > 0, "expected decoded piano notes");
    assert_eq!(active, [0; 128], "every note must be released");
}
