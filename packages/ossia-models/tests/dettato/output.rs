use super::*;

#[test]
fn percussion_time_base_is_independent_of_program_number() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.mid");
    let track = |program, percussion| Track {
        name: "test",
        program,
        percussion,
        notes: vec![Note {
            on: 1.,
            off: 1.1,
            key: 50,
            conf: 1.,
            slot: 0,
        }],
    };
    midi(
        &path,
        vec![
            track(Some(47), false),
            track(Some(47), true),
            track(None, true),
        ],
        1.01,
    )
    .unwrap();
    let data = std::fs::read(&path).unwrap();
    let smf = Smf::parse(&data).unwrap();
    let mut attacks = vec![];
    for tr in smf.tracks {
        for event in tr {
            if let K::Midi {
                channel,
                message: Msg::NoteOn { .. },
            } = event.kind
            {
                attacks.push((channel.as_int(), event.delta.as_int()));
            }
        }
    }
    assert_eq!(attacks, [(0, 970), (1, 960), (9, 960)]);
}

#[test]
fn invalid_track_head_is_rejected_before_inference() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("grouper-head.json"), br#"{"th":[]}"#).unwrap();
    assert!(load(dir.path()).is_err());
}
