use super::*;
use crate::common::{Fixture, SOURCE};

fn request() -> Request {
    Request {
        slug: "air-1".into(),
        revision: ContentHash::of(b"1"),
        snapshot: json!({}),
        embedded: None,
    }
}

fn manifest() -> Value {
    json!({"schemaVersion":1,"slug":"air-1","revision":request().revision,
        "title":{"zh":"练习","en":"Practice"},
        "import":{"source":"score.ly","sourceHash":ContentHash::of(SOURCE)}})
}

#[test]
fn slug_rejects_paths_and_other_origins() {
    for bad in [
        "",
        "/foo",
        "https://localhost",
        "%2e",
        "foo.ly",
        "-foo",
        "foo--bar",
        "foo-",
        "a?b",
        "A",
    ] {
        assert!(check_slug(bad).is_err());
    }
    assert!(check_slug("air-on-the-g-string").is_ok());
}

#[tokio::test]
async fn rejects_disabled_changed_or_corrupt_publications_before_compile() {
    let f = Fixture::new(false).await;
    for (key, val) in [
        ("import", Value::Null),
        ("slug", json!("other")),
        ("revision", json!(ContentHash::of(b"2"))),
        ("schemaVersion", json!(2)),
    ] {
        let mut m = manifest();
        m[key] = val;
        assert!(f
            .runtime
            .import_published(request(), |_, file, _| {
                assert_eq!(file, "manifest.json");
                Ok(m.to_string().into_bytes())
            })
            .is_err());
    }
    assert!(f
        .runtime
        .import_published(request(), |_, _, _| Ok(manifest().to_string().into_bytes()))
        .is_err());
    assert!(f
        .runtime
        .library
        .website_document("air-1")
        .unwrap()
        .is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn imports_once_even_when_browser_and_file_arrive_together() {
    let f = Fixture::new(true).await;
    let run = || {
        let rt = f.runtime.clone();
        tokio::task::spawn_blocking(move || {
            rt.import_published(request(), |_, file, _| {
                Ok(match file {
                    "manifest.json" => manifest().to_string().into_bytes(),
                    "score.ly" => SOURCE.to_vec(),
                    _ => panic!(),
                })
            })
            .unwrap()
        })
    };
    let (a, b) = tokio::join!(run(), run());
    let (a, b) = (a.unwrap(), b.unwrap());
    assert_eq!(a["documentId"], b["documentId"]);
    assert_ne!(a["existing"], b["existing"]);
    let result =
        crate::ipc::dispatch(&f.runtime, "website.lookup", json!({"slug":"air-1"})).unwrap();
    assert_eq!(result["documentId"], a["documentId"]);
    assert!(f
        .runtime
        .library
        .website_document("air-1")
        .unwrap()
        .unwrap()
        .pending
        .is_none());
}

fn offline_package() -> Request {
    let mut package: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/contracts/website-score.json"
    ))
    .unwrap();
    assert_eq!(package.as_object_mut().unwrap().remove("v"), Some(json!(1)));
    decode(package).unwrap()
}

#[tokio::test]
async fn offline_import_rejects_changed_source_without_network() {
    let f = Fixture::new(false).await;
    let mut package = offline_package();
    package.embedded.as_mut().unwrap().ly.push(' ');
    let err = f
        .runtime
        .import_published(package, |_, _, _| {
            panic!("offline import fetched the website")
        })
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::InvalidRequest);
    assert!(f
        .runtime
        .library
        .website_document("memory-check")
        .unwrap()
        .is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
async fn native_offline_package_restores_practice_without_network() {
    verify_reopened_import(true).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
async fn native_website_import_preserves_practice_after_reopening_library() {
    verify_reopened_import(false).await;
}

async fn verify_reopened_import(offline: bool) {
    let home = tempfile::tempdir().unwrap();
    let root = std::path::PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let library_path = home.path().join("library");
    let engine = Arc::new(
        ossia_engine::Engine::verify(&root, &home.path().join("scratch"), &RunContext::default())
            .unwrap(),
    );
    let library = Library::open(&library_path).unwrap();
    // Keep this exact input in sync with the browser package fixture and its source hash.
    const SCORE: &[u8] = br#"\version "2.27.6"
\score { \new Staff { c'1 | d'1 | } \layout {} \midi {} }
"#;
    let runtime = Runtime::new(library, engine, "http://127.0.0.1:3211".into());
    let mut package: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/contracts/website-import.json"
    ))
    .unwrap();
    assert_eq!(package.as_object_mut().unwrap().remove("v"), Some(json!(1)));
    let request: Request = if offline {
        offline_package()
    } else {
        decode(package).unwrap()
    };
    let mut publication = manifest();
    publication["slug"] = json!(request.slug);
    publication["revision"] = json!(request.revision);
    publication["import"]["sourceHash"] = json!(ContentHash::of(SCORE));
    let scheduler = tokio::spawn(runtime.clone().schedule());
    let rt = runtime.clone();
    let result = tokio::task::spawn_blocking(move || {
        rt.import_published(request, |_, file, _| {
            assert!(!offline, "offline import fetched the website");
            Ok(if file == "score.ly" {
                SCORE.to_vec()
            } else {
                publication.to_string().into_bytes()
            })
        })
    })
    .await
    .unwrap()
    .unwrap();
    let id: DocumentId = decode(result["documentId"].clone()).unwrap();
    // A package downloaded later may contain a new revision and a different
    // practice state. An active copy must work offline and keep its own values.
    let existing = runtime
        .import_published(
            Request {
                slug: "memory-check".into(),
                revision: ContentHash::of(b"updated publication"),
                snapshot: json!({"minimap": false, "annotations": []}),
                embedded: None,
            },
            |_, _, _| panic!("existing copies should not fetch the website"),
        )
        .unwrap();
    assert_eq!(existing["existing"], true);
    assert_eq!(existing["documentId"], result["documentId"]);
    let context = runtime.context(id).unwrap();
    assert_eq!(
        context.selection.unwrap().annotations[0].text,
        "Practice here"
    );
    let render = context.render.unwrap().render_key;
    runtime.stop().unwrap();
    scheduler.await.unwrap();
    drop(runtime);
    let reopened = Library::open(&library_path).unwrap();
    assert_eq!(
        reopened
            .score_memory(id, render.as_str(), &["annotations"])
            .unwrap()["annotations"][0]["text"],
        "Practice here"
    );
    let state = reopened
        .score_memory(id, render.as_str(), &["tempo", "view", "minimap", "loop"])
        .unwrap();
    assert_eq!(state["tempo"]["rate"], 0.75);
    assert_eq!(state["minimap"], true);
    assert_eq!(state["view"]["zoom"], 120);
    assert_eq!(state["loop"]["active"], false);
    assert_eq!(state["loop"]["last"], json!([1, 2, 2]));
    assert_eq!(reopened.drawing(id).unwrap().strokes.len(), 1);
    assert!(reopened
        .website_document("memory-check")
        .unwrap()
        .unwrap()
        .pending
        .is_none());
}

#[cfg(all(debug_assertions, any(target_os = "macos", windows)))]
#[test]
fn local_publications_are_exclusive_to_the_project_library() {
    let project = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    assert_eq!(development_root(&project.join(".ossia")), Some(project));
    let canonical = project.canonicalize().unwrap().join(".ossia");
    assert_eq!(development_root(&canonical), Some(project));
    assert_eq!(
        development_root(Path::new(&path_text(&canonical))),
        Some(project)
    );
    assert!(development_root(&project.join(".ossia-dev")).is_none());
    let other = tempfile::tempdir().unwrap();
    assert!(development_root(&other.path().join(".ossia")).is_none());
}

#[cfg(all(debug_assertions, any(target_os = "macos", windows)))]
#[test]
fn development_publications_only_read_bounded_local_score_assets() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("website/public/scores/air-1");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("score.ly"), SOURCE).unwrap();
    std::fs::write(dir.join("private.ly"), SOURCE).unwrap();
    let read = |slug, file, limit| development_file(root.path(), slug, file, limit);
    assert_eq!(
        read("air-1", "score.ly", SOURCE.len() as u64).unwrap(),
        SOURCE
    );
    assert!(read("air-1", "score.ly", 1).is_err());
    assert!(read("air-1", "private.ly", 65536).is_err());
    assert!(read("../scores/air-1", "score.ly", 65536).is_err());
}
