use super::*;
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
};

fn call(runtime: &Value, args: Value) -> Value {
    let mut sock = UnixStream::connect(runtime["endpoint"].as_str().unwrap()).unwrap();
    let body = serde_json::to_vec(&json!({"method":"management-lan","params":args})).unwrap();
    sock.write_all(&(body.len() as u32).to_be_bytes()).unwrap();
    sock.write_all(&body).unwrap();
    let mut len = [0u8; 4];
    sock.read_exact(&mut len).unwrap();
    let mut data = vec![0; u32::from_be_bytes(len) as usize];
    sock.read_exact(&mut data).unwrap();
    let value: Value = serde_json::from_slice(&data).unwrap();
    assert!(value["error"].is_null(), "{value}");
    value["result"].clone()
}

#[test]
#[ignore = "requires an isolated desktop with OSSIA_TEST_PAIRING_HOME and a score named practice"]
fn paired_read_and_revoke() {
    let home = PathBuf::from(std::env::var_os("OSSIA_TEST_PAIRING_HOME").unwrap());
    assert!(home.join("mobile-integration-fixture").is_file());
    let runtime: Value =
        serde_json::from_slice(&fs::read(home.join("run/runtime.json")).unwrap()).unwrap();
    let base = runtime["runtime"]["webBaseUrl"].as_str().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().into());
    let info = store.probe(base).unwrap();
    assert!(!info.authorized);
    let name = format!("Fixture {}", Uuid::new_v4());
    let pair = store.pair(base, info.library_id, name.clone()).unwrap();
    assert!(store.poll(pair.id).unwrap().is_none());
    let pending = call(&runtime, Value::Null);
    let id = pair.id.to_string();
    let pending = pending["pending"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["id"] == id)
        .unwrap();
    assert_eq!(pending["code"], json!(pair)["code"]);
    call(&runtime, json!({"action":"approve","value":id}));
    let approved = store.poll(pair.id).unwrap().unwrap();
    assert!(approved.authorized);
    assert!(store.probe(base).unwrap().authorized);
    let catalog = json!(store.remote(info.library_id, 0).unwrap());
    let item = catalog["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["title"] == "practice")
        .unwrap();
    let current = store
        .import_score(item["url"].as_str().unwrap(), Some(info.library_id))
        .unwrap();
    assert!(!store.reader.is_open().unwrap());
    let active = store.open_saved(current.id.clone()).unwrap();
    store.sync_score(current.id.clone(), |_, _| {}).unwrap();
    assert!(store.reader.current_audio(active.edition).is_ok());
    let rows = store.list().unwrap();
    assert_eq!(rows.iter().filter(|r| !r.archived).count(), 1);
    assert!(rows.iter().all(|r| r.offline.state == State::Playable));
    let older = rows
        .iter()
        .find(|r| r.archived)
        .expect("fixture needs a second saved version");
    let key = older.mark_key.clone().unwrap();
    let active_key = current.mark_key.clone().unwrap();
    assert_ne!(key, active_key);
    let mut ink = crate::marks::tests::marks("do not write this note", 0.3);
    assert_eq!(
        store
            .save_marks(key.clone(), MarkEdit::addition(ink.clone()))
            .unwrap_err(),
        Error::Rejected
    );
    ink.annotations.clear();
    let previous = store.marks.load(&key).unwrap().transferable();
    let edit = serde_json::from_value(json!({"previous":previous,"marks":ink})).unwrap();
    store.save_marks(key.clone(), edit).unwrap();
    let view = store.sync_marks(key.clone()).unwrap();
    assert_eq!(view.status, crate::marks::Status::Synced);
    let remote = store
        .lookup(&older.id)
        .unwrap()
        .connect()
        .unwrap()
        .historical_drawing(&active.render.render_key, older.version_id.unwrap(), None)
        .unwrap();
    assert_eq!(remote.strokes, ink.strokes);
    assert!(
        store
            .marks
            .load(&active_key)
            .unwrap()
            .transferable()
            .strokes
            .is_empty()
    );
    store.sync_score(current.id.clone(), |_, _| {}).unwrap();
    assert_eq!(store.list().unwrap().len(), rows.len());
    let paired = call(&runtime, Value::Null);
    let device = paired["devices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["name"] == name)
        .unwrap();
    call(&runtime, json!({"action":"revoke","value":device["id"]}));
    assert!(matches!(
        store.remote(info.library_id, 0),
        Err(Error::Unauthorized)
    ));
    assert!(!store.probe(base).unwrap().authorized);
    assert!(store.open_saved(current.id.clone()).is_ok());
}
