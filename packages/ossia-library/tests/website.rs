use super::*;
use crate::test_support::Fixture;

#[test]
fn website_identity_follows_active_copy_and_recovers_pending_memory() {
    let f = Fixture::new();
    let library = &f.library;
    let slug = "practice";
    let mut settings = ScoreSettings::default();
    settings
        .instruments
        .insert("piano".into(), SampleInstrument::Guitar);
    let origin = WebsiteImport {
        slug: slug.into(),
        revision: ContentHash::of(b"rev1"),
        snapshot: serde_json::json!({"minimap": true}),
        settings,
    };
    let import = || {
        library.import_website(
            &f.engine,
            ImportRequest {
                title: "Test",
                input: b"test",
                format: InputFormat::Ly,
                confirmation: None,
                author: "Website",
            },
            &origin,
            &RunContext::default(),
        )
    };
    let first = import().unwrap().document.unwrap();
    assert_eq!(import().unwrap_err().code, ErrorCode::Conflict);
    let lookup = || library.website_document(slug).unwrap();
    assert_eq!(lookup().unwrap().pending.as_ref(), Some(&origin.snapshot));
    assert_eq!(
        library
            .score_settings(first.document_id)
            .unwrap()
            .instruments,
        origin.settings.instruments
    );
    library.finish_website_import(first.document_id).unwrap();
    assert!(lookup().unwrap().pending.is_none());
    library
        .trash(first.document_id, &first.source_hash)
        .unwrap();
    assert!(lookup().is_none());
    let second = import().unwrap().document.unwrap();
    assert_ne!(second.document_id, first.document_id);
    library.untrash(first.document_id).unwrap();
    assert_eq!(lookup().unwrap().id, second.document_id);
    assert!(library.website_document("another").unwrap().is_none());
}

#[test]
fn version_four_library_preserves_existing_ink_and_settings() {
    let f = Fixture::new();
    let id = f.doc.document_id;
    let mut ink = f.library.drawing(id).unwrap();
    ink.strokes.push(DrawingStroke {
        page: 1,
        width: 0.003,
        color: DrawingColor::Red,
        points: vec![DrawingPoint { x: 0.25, y: 0.5 }],
    });
    let saved = f.library.save_drawing(id, ink).unwrap();
    let settings = f
        .library
        .save_score_settings(id, ScoreSettings::default())
        .unwrap();
    drop(f.library);
    let root = f._root.path();
    let db = Connection::open(root.join("library.sqlite")).unwrap();
    db.execute_batch("DROP TABLE score_memory; DROP TABLE website_imports; PRAGMA user_version=4;")
        .unwrap();
    drop(db);
    let library = Library::open(root).unwrap();
    assert!(library.website_document("practice").unwrap().is_none());
    assert_eq!(library.drawing(id).unwrap(), saved);
    assert_eq!(library.score_settings(id).unwrap(), settings);
    let fields = serde_json::json!({"minimap":true});
    library.save_score_memory(id, "", &fields, true).unwrap();
    assert_eq!(library.score_memory(id, "", &["minimap"]).unwrap(), fields);
    assert_eq!(
        library.get_document(id).unwrap().head_version_id,
        f.doc.head_version_id
    );
}
