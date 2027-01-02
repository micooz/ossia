use super::*;
use crate::library::tests::{PUBLIC, save};
use serde_json::json;

#[test]
fn changes_are_local_to_the_open_edition_and_survive_restart_and_cleanup() {
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().into());
    let open = save(&store, PUBLIC, b"one");
    let edition = open.edition;
    let change = |value| {
        serde_json::from_value(json!({"instrument": {"partId":"p", "value":value}})).unwrap()
    };
    assert_eq!(
        store.save_sound(edition, SoundChange::Reverb(None), |_, _| {}),
        Err(Error::VersionChanged)
    );
    let root = store.root.join("audio");
    fs::create_dir_all(&root).unwrap();
    let file = |bytes: &[u8]| {
        let hash = ContentHash::of(bytes);
        fs::write(root.join(hash.as_str()), bytes).unwrap();
        hash
    };
    let timeline = json!({
        "renderKey": open.render.render_key, "sourceHash": open.render.manifest.source_hash,
        "durationSeconds": 2, "parts": [{"id":"p","name":"Piano","instrument":"piano"}],
        "notes": [], "groups": [], "systems": [], "beats": []
    });
    let audio: Audio = serde_json::from_value(json!({
        "playback": file(&serde_json::to_vec(&timeline).unwrap()), "catalog": file(b"catalog"),
        "samples": [{"instrument": "piano", "hash": file(b"sample")}]
    }))
    .unwrap();
    store.finish(edition, Ok(audio)).unwrap();
    let edit = store
        .save_sound(edition, change(Some("piano")), |_, _| {
            panic!("already on device")
        })
        .unwrap();
    assert_eq!(edit.instruments["p"], SampleInstrument::Piano);
    let edit = store
        .save_sound(
            edition,
            serde_json::from_value(json!({"reverb":"practiceRoom"})).unwrap(),
            |_, _| {},
        )
        .unwrap();
    assert_eq!(edit.reverb, Some(Reverb::PracticeRoom));
    assert_eq!(
        store.save_sound(edition, change(Some("drums")), |_, _| {}),
        Err(Error::Invalid)
    );
    store.close(edition).unwrap();
    assert_eq!(
        store.save_sound(edition, change(None), |_, _| {}),
        Err(Error::VersionChanged)
    );
    store.clean(None).unwrap();
    let store = Library::new(store.root);
    let reopened = store.open_saved(open.entry.id.clone()).unwrap();
    assert_eq!(reopened.settings, edit);
    assert_eq!(reopened.entry.offline.state, State::Playable);
    assert!(
        store
            .save_sound(edition, change(None), |_, _| {})
            .unwrap()
            .instruments
            .is_empty()
    );
    let off = store
        .save_sound(
            edition,
            serde_json::from_value(json!({"reverb":null})).unwrap(),
            |_, _| {},
        )
        .unwrap();
    assert_eq!(off.reverb, None);
    assert_eq!(store.open_saved(open.entry.id).unwrap().settings, off);
}
