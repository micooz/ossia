use super::*;
#[test]
fn tempo_changes_affect_seconds_after_the_change() {
    let tempos = vec![MidiTempo {
        tick: 480,
        microseconds_per_quarter: 1_000_000,
    }];
    assert_eq!(seconds(960, 480, &tempos), 1.5);
}

#[test]
fn midi_inspection_returns_bounded_note_events() {
    let bytes = include_bytes!("../../../../tests/fixtures/inputs/midi-valid.mid");
    let args = MidiNotesArgs {
        path: "test.mid".into(),
        offset: Some(0),
        limit: Some(1),
    };
    let result = inspect(bytes, &args).unwrap();
    assert_eq!(result["notes"].as_array().unwrap().len(), 1);
    assert!(result["notes"][0]["startSeconds"].is_number());
    assert!(result["notes"][0]["pitch"].is_number());
    let invalid = MidiNotesArgs {
        limit: Some(513),
        ..args
    };
    assert!(inspect(bytes, &invalid).is_err());
}

#[test]
fn programs_follow_attack_order_before_sorting_and_paging() {
    // A later controller track sets channel 0. On channel 1 a program
    // change separates two attacks whose pitch order reverses on the page.
    let tracks: &[&[u8]] = &[
        &[0, 0x90, 60, 80, 48, 0x80, 60, 0],
        &[0, 0x91, 64, 80, 0, 0xc1, 40, 0, 0x91, 60, 80],
        &[0, 0xc2, 40, 0, 0xc2, 73, 0, 0x92, 60, 80],
        &[0, 0xc3, 40, 0, 0x93, 60, 80],
        &[0, 0xc0, 40],
    ];
    let mut bytes = b"MThd\0\0\0\x06\0\x01\0".to_vec();
    bytes.extend([tracks.len() as u8, 0, 48]);
    for track in tracks {
        bytes.extend(b"MTrk");
        bytes.extend((track.len() as u32 + 4).to_be_bytes());
        bytes.extend_from_slice(track);
        bytes.extend([0, 0xff, 0x2f, 0]);
    }
    let args = MidiNotesArgs {
        path: "programs.mid".into(),
        offset: None,
        limit: None,
    };
    let page = inspect(&bytes, &args).unwrap();
    let notes = page["notes"].as_array().unwrap();
    let programs: Vec<_> = notes.iter().map(|n| &n["program"]).collect();
    assert_eq!(json!(programs), json!([40, 40, null, 73, 40]));
    assert_eq!(notes[3]["family"], "pipe");
    let args = MidiNotesArgs {
        offset: Some(2),
        limit: Some(1),
        ..args
    };
    let paged = inspect(&bytes, &args).unwrap();
    assert_eq!(paged["notes"][0]["family"], "piano");
}

#[test]
fn inspection_distinguishes_unpitched_keys_and_melodic_families() {
    let bytes = include_bytes!("../native_runtime/fixtures/piano-drums.mid");
    let result = inspect(
        bytes,
        &MidiNotesArgs {
            path: "ensemble.mid".into(),
            offset: None,
            limit: Some(512),
        },
    )
    .unwrap();
    let notes = result["notes"].as_array().unwrap();
    assert!(notes.iter().any(|n| n["family"] == "piano"
        && n.get("unpitched").is_none()
        && n["velocity"].is_number()));
    assert!(notes.iter().any(|n| n["family"] == "percussion"
        && n["unpitched"]["id"].is_string()
        && n["velocity"].is_number()));
}
