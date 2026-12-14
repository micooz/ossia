use midly::{MidiMessage, Smf, TrackEventKind};

#[test]
#[ignore = "requires OSSIA_TEST_DETTATO_MODEL and OSSIA_TEST_DETTATO_WAV"]
fn real_recording_produces_named_tracks_and_releases_every_note() {
    let model = std::env::var_os("OSSIA_TEST_DETTATO_MODEL").unwrap();
    let audio = std::env::var_os("OSSIA_TEST_DETTATO_WAV").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("output.mid");
    ossia_models::dettato::run(&[model, audio, output.as_os_str().to_owned()]).unwrap();
    let data = std::fs::read(output).unwrap();
    let midi = Smf::parse(&data).unwrap();
    assert!(midi.tracks.len() > 1);
    for track in &midi.tracks[1..] {
        assert!(track.iter().any(|event|matches!(event.kind,TrackEventKind::Meta(midly::MetaMessage::TrackName(name)) if !name.is_empty())));
        let mut active = [0u32; 128];
        let mut attacks = 0;
        for event in track {
            if let TrackEventKind::Midi { message, .. } = event.kind {
                match message {
                    MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => {
                        attacks += 1;
                        active[key.as_int() as usize] += 1;
                    }
                    MidiMessage::NoteOff { key, .. } | MidiMessage::NoteOn { key, .. } => {
                        let count = &mut active[key.as_int() as usize];
                        assert!(*count > 0);
                        *count -= 1;
                    }
                    _ => {}
                }
            }
        }
        assert!(attacks > 0);
        assert_eq!(active, [0; 128]);
    }
}
