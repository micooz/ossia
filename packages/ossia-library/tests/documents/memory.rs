use super::*;
use crate::test_support::Fixture;

#[test]
fn migration_preserves_clears_and_separates_renders() {
    let fixture = Fixture::new();
    let id = fixture.doc.document_id;
    let library = &fixture.library;
    library
        .save_score_memory(id, "a", &json!({"loop": null,"tempo":{"rate":0.75}}), false)
        .unwrap();
    library
        .save_score_memory(
            id,
            "a",
            &json!({"loop":true,"tempo":{"rate":1},"minimap":true}),
            true,
        )
        .unwrap();
    assert_eq!(
        library
            .score_memory(id, "a", &["loop", "tempo", "minimap"])
            .unwrap(),
        json!({"loop":null,"tempo":{"rate":0.75},"minimap":true})
    );
    assert_eq!(
        library.score_memory(id, "b", &["loop", "tempo"]).unwrap(),
        json!({"tempo":{"rate":0.75}})
    );
}

#[test]
fn switching_renders_cannot_discard_a_concurrent_edit() {
    let fixture = Fixture::new();
    let id = fixture.doc.document_id;
    let library = &fixture.library;
    let blank = library.drawing(id).unwrap();
    assert!(library
        .activate_score_memory(id, None, "a", 0, blank.clone(), &json!({}))
        .unwrap());
    let saved = library.save_drawing(id, blank.clone()).unwrap();
    assert!(!library
        .activate_score_memory(id, Some("a"), "b", 0, blank.clone(), &json!({}))
        .unwrap());
    assert!(library
        .activate_score_memory(id, Some("a"), "b", saved.revision, blank, &json!({}))
        .unwrap());
    assert_eq!(
        library.score_memory(id, "a", &["drawing"]).unwrap()["drawing"],
        json!(saved)
    );
}

#[test]
fn historical_ink_is_separate_and_revision_guarded() {
    let fixture = Fixture::new();
    let id = fixture.doc.document_id;
    let library = &fixture.library;
    let a = ContentHash::of(b"active");
    let b = ContentHash::of(b"historical");
    let blank = library.drawing(id).unwrap();
    library
        .activate_score_memory(id, None, a.as_str(), 0, blank.clone(), &json!({}))
        .unwrap();
    let saved = library
        .drawing_for_render(id, &b, Some(blank.clone()))
        .unwrap();
    assert_eq!(library.drawing_for_render(id, &b, None).unwrap(), saved);
    assert_eq!(
        library
            .drawing_for_render(id, &b, Some(blank.clone()))
            .unwrap_err()
            .code,
        ErrorCode::Conflict
    );
    assert_eq!(library.drawing_for_render(id, &a, None).unwrap(), blank);
    assert_eq!(library.drawing(id).unwrap(), blank);
}

#[test]
fn export_uses_the_drawing_of_the_requested_render() {
    let f = Fixture::new();
    let id = f.doc.document_id;
    let library = &f.library;
    let source = library.source_snapshot(id).unwrap();
    let previous = crate::artifacts::render_identity(
        id,
        source.source_hash(),
        f.engine.build_id(),
        &ossia_engine::render_options_hash(true),
    );
    let blank = library.drawing(id).unwrap();
    library
        .activate_score_memory(id, None, previous.as_str(), 0, blank.clone(), &json!({}))
        .unwrap();
    let ink = Drawing {
        revision: 0,
        strokes: vec![DrawingStroke {
            page: 1,
            width: 0.01,
            color: DrawingColor::Black,
            points: vec![DrawingPoint { x: 0.5, y: 0.25 }],
        }],
    };
    let saved = library.save_drawing(id, ink).unwrap();
    let next = ContentHash::of(b"different layout");
    assert!(library
        .activate_score_memory(
            id,
            Some(previous.as_str()),
            next.as_str(),
            saved.revision,
            blank,
            &json!({})
        )
        .unwrap());
    assert!(library.drawing(id).unwrap().strokes.is_empty());
    assert_eq!(
        library.drawing_for_snapshot(&f.engine, &source).unwrap(),
        saved
    );
}

#[test]
fn delayed_render_write_targets_the_archive_after_recompilation() {
    let f = Fixture::new();
    let id = f.doc.document_id;
    let lib = &f.library;
    let a = ContentHash::of(b"first");
    let b = ContentHash::of(b"second");
    let blank = lib.drawing(id).unwrap();
    lib.activate_score_memory(id, None, a.as_str(), 0, blank.clone(), &json!({}))
        .unwrap();
    let saved = lib.drawing_for_render(id, &a, Some(blank.clone())).unwrap();
    assert_eq!(lib.drawing(id).unwrap(), saved);
    lib.activate_score_memory(
        id,
        Some(a.as_str()),
        b.as_str(),
        saved.revision,
        saved.clone(),
        &json!({}),
    )
    .unwrap();
    let mut retry = saved.clone();
    retry.strokes.push(DrawingStroke {
        page: 1,
        width: 0.01,
        color: DrawingColor::Black,
        points: vec![DrawingPoint { x: 0.1, y: 0.2 }],
    });
    let archived = lib.drawing_for_render(id, &a, Some(retry)).unwrap();
    assert_eq!(lib.drawing_for_render(id, &a, None).unwrap(), archived);
    assert_eq!(lib.drawing(id).unwrap(), saved);
}
