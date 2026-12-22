use super::*;
use crate::test_support::Fixture;

fn export(f: &Fixture) -> File {
    let mut file = tempfile::tempfile().unwrap();
    f.library
        .export_score_copy(f.doc.document_id, &mut file, |_| Default::default())
        .unwrap();
    file
}

#[test]
fn copies_gaps_repeated_content_dirty_workspace_and_attachments_independently() {
    let f = Fixture::new();
    let id = f.doc.document_id;
    let removed = f.change("B d'1");
    f.change("C e'1");
    f.restore(f.doc.head_version_id.unwrap()).unwrap();
    f.library
        .delete_versions(id, &[removed.version_id])
        .unwrap();
    f.begin();
    let workspace = f.write("invalid draft {");
    let drawing = f
        .library
        .save_drawing(
            id,
            Drawing {
                revision: 0,
                strokes: vec![DrawingStroke {
                    page: 1,
                    width: 0.01,
                    color: DrawingColor::Red,
                    points: vec![DrawingPoint { x: 0.1, y: 0.2 }],
                }],
            },
        )
        .unwrap();
    let settings = f
        .library
        .save_score_settings(id, ScoreSettings::default())
        .unwrap();
    let mut file = export(&f);
    f.write("changed after drag");
    let target = Fixture::new();
    let library = &target.library;
    for n in 2..=3 {
        let copy = library
            .import_score_copy(&mut file, |_| Ok(()), || Ok(()))
            .unwrap();
        assert_ne!(id, copy.document_id);
        assert_eq!(copy.title, format!("合成谱 ({n})"));
        let doc = library.get_document(copy.document_id).unwrap();
        assert!(doc.dirty);
        assert_eq!(doc.edit_state, DocumentEditState::Idle);
        assert_eq!(doc.source_hash, workspace);
        let versions = library.history(copy.document_id).unwrap();
        assert_eq!(
            versions.iter().map(|v| v.seq).collect::<Vec<_>>(),
            [1, 3, 4]
        );
        assert_eq!(doc.head_version_id, Some(versions[2].version_id));
        let mut previous = None;
        for (v, original) in versions.iter().zip(f.library.history(id).unwrap()) {
            assert_ne!(v.version_id, original.version_id);
            assert_eq!(v.parent_version_id, previous);
            previous = Some(v.version_id);
            assert_eq!(v.source_hash, original.source_hash);
            assert_eq!(v.created_at, original.created_at);
            assert_eq!(v.origin, original.origin);
            assert_eq!(v.author, original.author);
            assert_eq!(v.summary, original.summary);
        }
        assert_eq!(library.drawing(doc.document_id).unwrap(), drawing);
        assert_eq!(library.score_settings(doc.document_id).unwrap(), settings);
        assert_eq!(
            fs::read(
                Path::new(&doc.source_path)
                    .parent()
                    .unwrap()
                    .join("original/input.ly")
            )
            .unwrap(),
            b"A c'1"
        );
        fs::write(doc.source_path, "new target").unwrap();
        assert_eq!(
            f.library.source_snapshot(id).unwrap().source(),
            "changed after drag"
        );
    }
}

#[test]
fn corrupt_or_cancelled_snapshot_never_publishes() {
    let f = Fixture::new();
    let target = Fixture::new();
    let mut file = export(&f);
    assert!(target
        .library
        .import_score_copy(&mut file, |_| Ok(()), || Err(conflict("cancel")))
        .is_err());
    file.rewind().unwrap();
    file.write_all(b"bad").unwrap();
    assert!(target
        .library
        .import_score_copy(&mut file, |_| Ok(()), || Ok(()))
        .is_err());
    assert_eq!(
        target
            .library
            .management_score_page(false, 20, 0)
            .unwrap()
            .total,
        1
    );
}

#[test]
fn keeps_initial_source_even_after_deleting_first_version() {
    let f = Fixture::new();
    f.change("B d'1");
    f.library
        .delete_versions(f.doc.document_id, &[f.doc.head_version_id.unwrap()])
        .unwrap();
    let target = Fixture::source("C f'1");
    let copy = target
        .library
        .import_score_copy(&mut export(&f), |_| Ok(()), || Ok(()))
        .unwrap();
    assert_eq!(target.library.history(copy.document_id).unwrap()[0].seq, 2);
    assert!(target
        .library
        .has_initial_content(&f.doc.source_hash)
        .unwrap());
    assert!(!target.library.get_document(copy.document_id).unwrap().dirty);
}

#[test]
fn recovery_preserves_published_scores_and_unrelated_imports() {
    let f = Fixture::new();
    let lib = &f.library;
    let dir = lib.store.path(STAGING).unwrap();
    let pending = DocumentId::new();
    let partial = lib.store.path(&format!("documents/{pending}")).unwrap();
    let unrelated = lib.store.path("imports/copy-elsewhere").unwrap();
    for path in [&dir.join("copy-partial"), &partial, &unrelated] {
        fs::create_dir_all(path).unwrap();
    }
    for id in [pending, f.doc.document_id] {
        fs::write(dir.join(format!("publishing-{id}")), b"").unwrap();
    }
    lib.recover_score_copies().unwrap();
    assert!(!partial.exists());
    assert!(unrelated.exists());
    assert!(lib.source_snapshot(f.doc.document_id).is_ok());
    assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
}
