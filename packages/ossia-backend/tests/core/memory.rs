use super::*;
use crate::common::Fixture;

#[tokio::test]
async fn memory_patches_are_scoped_and_migration_cannot_resurrect_clears() {
    let f = Fixture::new(false).await;
    let id = f.doc.document_id;
    let key = f.runtime.context(id).unwrap().render.unwrap().render_key;
    let write = |values, seed| {
        f.runtime
            .update_score_memory(id, &key, json!({"values":values}), seed, "")
    };
    write(json!({"minimap":true,"loop":null}), false).unwrap();
    let initial = write(
        json!({"minimap":false,"view":{"layout":"horizontal","zoom":110,"x":3,"y":8}}),
        true,
    )
    .unwrap();
    assert_eq!(initial["minimap"], true);
    assert_eq!(initial["view"]["zoom"], 110);
    assert_eq!(initial.get("loop"), Some(&Value::Null));
    assert!(write(json!({"active":"other"}), false).is_err());
    assert!(write(json!({"view":{"x":42}}), false).is_err());
    assert!(f
        .runtime
        .read_score_memory(id, &key, "version=other")
        .is_err());
    assert_eq!(initial, f.runtime.read_score_memory(id, &key, "").unwrap());
}

#[tokio::test]
async fn incompatible_ink_is_archived_not_applied_and_import_retry_preserves_edits() {
    let f = Fixture::new(false).await;
    let id = f.doc.document_id;
    let key = f.runtime.context(id).unwrap().render.unwrap().render_key;
    let snapshot = json!({
        "sourceHash":f.doc.source_hash,"geometryHash":ContentHash::of(b"other"),
        "view":{"layout":"vertical","zoom":120,"x":120,"y":23},
        "drawing":{"revision":1,"strokes":[{"page":1,"width":0.005,"points":[{"x":0.1,"y":0.1}]}]},
        "minimap":true
    });
    f.runtime.import_score_memory(id, snapshot.clone()).unwrap();
    assert!(f.runtime.library.drawing(id).unwrap().strokes.is_empty());
    assert_eq!(
        f.runtime
            .library
            .score_memory(id, "", &["original"])
            .unwrap()["original"],
        snapshot
    );
    f.runtime
        .update_score_memory(id, &key, json!({"values":{"minimap":false}}), false, "")
        .unwrap();
    f.runtime.import_score_memory(id, snapshot).unwrap();
    let current = f.runtime.read_score_memory(id, &key, "").unwrap();
    assert_eq!(current["minimap"], false);
    assert_eq!(
        current["view"],
        json!({"layout":"vertical","zoom":120,"x":0,"y":0})
    );
}

#[test]
fn invalid_payloads_cannot_replace_persistent_state() {
    for value in [
        json!({"source":"file:///bad"}),
        json!({"view":{"layout":"vertical","zoom":-1,"x":0,"y":0}}),
        json!({"loop":{"active":true}}),
        json!({"annotations":[{"id":"bad","text":"no target"}]}),
        json!({"drawing":{"revision":3,"strokes":[{"page":0,"points":[],"width":10}]}}),
        json!({"tempo":{"rate":1,"bpm":1,"accents":[256]}}),
    ] {
        assert!(Runtime::validate_import_memory(&value).is_err());
    }
}
