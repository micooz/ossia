use super::*;
use crate::playback::tests::{fixture, website};

#[test]
fn add_a_verified_bank_to_an_existing_edition_without_replacing_the_source_banks() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (link, snapshot) = fixture("jasmine-flower");
    let get = |url: String, _: u64| Ok(website(&url));
    let audio = link
        .prepare_audio_with(&snapshot, root, |_, _| {}, get)
        .unwrap();
    let timeline = link.timeline(&snapshot, get).unwrap();
    let original = &timeline.parts[0];
    let id = SampleInstrument::Guitar;
    assert!(
        audio
            .missing_bank(root, &original.id, original.instrument)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        audio
            .missing_bank(root, &original.id, SampleInstrument::Drums)
            .unwrap_err(),
        Error::Invalid
    );
    assert_eq!(
        audio.missing_bank(root, "unknown", id).unwrap_err(),
        Error::Invalid
    );
    let timeline = audio.missing_bank(root, &original.id, id).unwrap().unwrap();
    for (state, expected) in [
        ("disabled", Error::SoundDisabled),
        ("missing", Error::SoundMissing),
    ] {
        let failure = audio.extend_with(
            root,
            &link,
            &timeline,
            id,
            |_, _| {},
            |url, _| {
                assert!(url.ends_with("manifest.json"));
                Ok(serde_json::to_vec(
                    &json!({"version": 1, "instruments": {"guitar": {"unavailable": state}}}),
                )
                .unwrap())
            },
        );
        assert_eq!(failure.unwrap_err(), expected);
    }
    let failure = audio.extend_with(
        root,
        &link,
        &timeline,
        id,
        |_, _| {},
        |url, _| {
            if url.ends_with("manifest.json") {
                Ok(website(&url))
            } else {
                Ok(vec![0])
            }
        },
    );
    assert_eq!(failure.unwrap_err(), Error::Corrupt);
    audio.verify(root).unwrap();
    let steps = Mutex::new(Vec::new());
    let next = audio
        .extend_with(
            root,
            &link,
            &timeline,
            id,
            |done, total| steps.lock().unwrap().push((done, total)),
            get,
        )
        .unwrap();
    let count = next.samples.len() - audio.samples.len();
    assert!(count > 0);
    assert_eq!(
        steps.into_inner().unwrap(),
        (0..=count).map(|i| (i, count)).collect::<Vec<_>>()
    );
    next.verify(root).unwrap();
    assert_eq!(next.playback, audio.playback);
    assert_ne!(next.catalog, audio.catalog);
    assert!(next.missing_bank(root, &original.id, id).unwrap().is_none());
    let catalog: Value =
        serde_json::from_slice(&next.resource(root, "audio/manifest.json").unwrap().1).unwrap();
    for bank in [original.instrument, id] {
        let file = catalog["instruments"][bank.catalog_key()]["samples"][0]["mp3"]
            .as_str()
            .unwrap();
        assert!(next.resource(root, &format!("audio/{file}")).is_some());
    }
}
