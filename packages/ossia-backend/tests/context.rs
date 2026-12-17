mod common;

use common::{wait_job, Fixture, SOURCE};
use ossia_backend::*;
use ossia_engine::RunContext;
use ossia_library::ImportRequest;
use serde_json::json;

fn selection(fixture: &Fixture) -> Selection {
    Selection {
        document_id: fixture.doc.document_id,
        source_hash: fixture.doc.source_hash.clone(),
        targets: vec![SelectionTarget::Measure {
            locator: Locator {
                staff_index: 0,
                measure_start: 1,
                measure_end: 1,
                voice: None,
            },
        }],
        annotations: Vec::new(),
    }
}

fn measure(staff_index: usize, measure: u32) -> SelectionTarget {
    SelectionTarget::Measure {
        locator: Locator {
            staff_index,
            measure_start: measure,
            measure_end: measure,
            voice: None,
        },
    }
}

fn annotation(id: &str, text: &str, targets: Vec<SelectionTarget>) -> SelectionAnnotation {
    SelectionAnnotation {
        id: id.into(),
        text: text.into(),
        targets,
        boxes: Vec::new(),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn annotations_are_independent_from_selection_and_report_both_counts() {
    let f = Fixture::new(false).await;
    let cursor = f.runtime.agent_status().unwrap().seq;
    let mut selected = selection(&f);
    selected.annotations = vec![annotation(
        "note-1",
        "  make this softer  ",
        vec![measure(0, 2)],
    )];
    let context = f.runtime.selection(selected).unwrap();
    assert_eq!(
        context.selection.as_ref().unwrap().targets,
        vec![measure(0, 1)]
    );
    assert_eq!(
        context.selection.as_ref().unwrap().annotations,
        vec![annotation(
            "note-1",
            "make this softer",
            vec![measure(0, 2)]
        )]
    );
    assert_eq!(context.regions.len(), 1);
    assert_eq!(context.annotation_regions.len(), 1);
    assert_eq!(context.annotation_regions[0].target, measure(0, 2));
    let events = f
        .runtime
        .events(
            Some(f.doc.document_id),
            &f.runtime.info().instance_id,
            cursor,
        )
        .unwrap();
    let selection_event = events
        .iter()
        .find(|event| event.r#type == "selection-changed")
        .unwrap();
    assert_eq!(selection_event.payload["documentTitle"], "synthetic");
    assert_eq!(selection_event.payload["targetCount"], 1);
    assert_eq!(selection_event.payload["annotationCount"], 1);

    let cursor = f.runtime.agent_status().unwrap().seq;
    f.runtime.clear_selection(f.doc.document_id).unwrap();
    let events = f
        .runtime
        .events(
            Some(f.doc.document_id),
            &f.runtime.info().instance_id,
            cursor,
        )
        .unwrap();
    let selection_event = events
        .iter()
        .find(|event| event.r#type == "selection-changed")
        .unwrap();
    assert_eq!(selection_event.payload["documentTitle"], "synthetic");
    assert_eq!(selection_event.payload["targetCount"], 0);
    assert_eq!(selection_event.payload["annotationCount"], 0);
    f.finish().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn annotation_only_context_remains_available_to_the_agent() {
    let f = Fixture::new(false).await;
    let mut selected = selection(&f);
    selected.targets.clear();
    selected.annotations = vec![annotation(
        "note-1",
        "shorten the fermata",
        vec![measure(0, 1)],
    )];
    f.runtime.selection(selected).unwrap();
    let context = f.runtime.context(f.doc.document_id).unwrap();
    assert!(context.selection.as_ref().unwrap().targets.is_empty());
    assert_eq!(context.regions.len(), 0);
    assert_eq!(context.annotation_regions.len(), 1);
    let agent = f.runtime.agent_context(f.doc.document_id).unwrap();
    assert_eq!(
        agent.document.url,
        format!(
            "{}/scores?documentId={}",
            f.runtime.info().web_base_url,
            f.doc.document_id
        )
    );
    assert_eq!(
        agent.selection.unwrap().annotations[0].text,
        "shorten the fermata"
    );
    assert_eq!(agent.annotation_regions[0].target, measure(0, 1));
    let cleared = f
        .runtime
        .selection(Selection {
            document_id: f.doc.document_id,
            source_hash: f.doc.source_hash.clone(),
            targets: Vec::new(),
            annotations: Vec::new(),
        })
        .unwrap();
    assert!(cleared.selection.is_none());
    assert!(cleared.annotation_regions.is_empty());
    f.finish().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn invalid_annotations_are_rejected() {
    let f = Fixture::new(false).await;
    let mut empty = selection(&f);
    empty.annotations = vec![annotation("empty", "   ", vec![measure(0, 1)])];
    assert_eq!(
        f.runtime.selection(empty).unwrap_err().code,
        ErrorCode::InvalidRequest
    );

    let mut shared_target = selection(&f);
    shared_target.annotations = vec![
        annotation("one", "first", vec![measure(0, 1)]),
        annotation("two", "second", vec![measure(0, 1)]),
    ];
    let shared = f.runtime.selection(shared_target).unwrap();
    let selected = shared.selection.unwrap();
    assert_eq!(selected.annotations.len(), 2);
    assert_eq!(
        selected.annotations[0].targets,
        selected.annotations[1].targets
    );
    assert_eq!(shared.annotation_regions.len(), 1);

    let mut boxed = selection(&f);
    let mut boxed_annotation = annotation("boxed", "marquee", vec![measure(0, 1)]);
    boxed_annotation.boxes = vec![
        AnnotationBox {
            page: 1,
            bounds: GeometryBounds {
                x0: 10.0,
                y0: 20.0,
                x1: 40.0,
                y1: 50.0,
            },
            pin: false,
        },
        AnnotationBox {
            page: 2,
            bounds: GeometryBounds {
                x0: 10.0,
                y0: 20.0,
                x1: 40.0,
                y1: 50.0,
            },
            pin: false,
        },
    ];
    boxed.annotations = vec![boxed_annotation];
    let boxed_context = f.runtime.selection(boxed).unwrap();
    let boxes = &boxed_context.selection.as_ref().unwrap().annotations[0].boxes;
    assert_eq!(boxes.len(), 2);
    assert!(boxes[0].pin);
    assert!(!boxes[1].pin);

    let mut invalid_box = selection(&f);
    let mut invalid_box_annotation = annotation("invalid-box", "invalid", vec![measure(0, 1)]);
    invalid_box_annotation.boxes = vec![AnnotationBox {
        page: 0,
        bounds: GeometryBounds {
            x0: 10.0,
            y0: 20.0,
            x1: 40.0,
            y1: 50.0,
        },
        pin: true,
    }];
    invalid_box.annotations = vec![invalid_box_annotation];
    assert_eq!(
        f.runtime.selection(invalid_box).unwrap_err().code,
        ErrorCode::InvalidRequest
    );

    let mut duplicate_id = selection(&f);
    duplicate_id.annotations = vec![
        annotation("same", "first", vec![measure(0, 1)]),
        annotation("same", "second", vec![measure(0, 2)]),
    ];
    assert_eq!(
        f.runtime.selection(duplicate_id).unwrap_err().code,
        ErrorCode::InvalidRequest
    );
    f.finish().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn selections_are_shared_by_document_and_cleared_when_source_changes() {
    let f = Fixture::new(true).await;
    let second = f
        .runtime
        .library
        .import(
            f.engine.as_ref(),
            ImportRequest {
                title: "second",
                input: SOURCE,
                format: InputFormat::Ly,
                confirmation: None,
                author: "test",
            },
            &RunContext::default(),
        )
        .unwrap()
        .document
        .unwrap();
    f.runtime.selection(selection(&f)).unwrap();
    assert!(f
        .runtime
        .context(f.doc.document_id)
        .unwrap()
        .selection
        .is_some());
    assert!(f
        .runtime
        .context(second.document_id)
        .unwrap()
        .selection
        .is_none());
    let changed = f.save(b"\\score { \\new Staff { e'1 | d'1 | } \\layout {} }");
    assert!(f
        .runtime
        .context(f.doc.document_id)
        .unwrap()
        .selection
        .is_none());
    assert_eq!(
        f.runtime.selection(selection(&f)).unwrap_err().code,
        ErrorCode::StaleSelection
    );
    assert_eq!(
        f.runtime
            .context(f.doc.document_id)
            .unwrap()
            .document
            .source_hash,
        changed
    );
    f.finish().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn any_source_hash_change_clears_selection_and_annotations() {
    let f = Fixture::new(true).await;
    let mut selected = selection(&f);
    selected.annotations = vec![annotation("note-1", "try an echo", vec![measure(0, 1)])];
    f.runtime.selection(selected).unwrap();
    let cursor = f.runtime.agent_status().unwrap().seq;
    let annotated = f.save(
        b"\\version \"2.26.0\"\n% comment\n\\score { \\new Staff { c'1 | d'1 | } \\layout {} }\n",
    );
    let context = f.runtime.context(f.doc.document_id).unwrap();
    let events = f
        .runtime
        .events(
            Some(f.doc.document_id),
            &f.runtime.info().instance_id,
            cursor,
        )
        .unwrap();
    let selection_event = events
        .iter()
        .find(|event| event.r#type == "selection-changed")
        .unwrap();
    assert_eq!(selection_event.payload["documentTitle"], "synthetic");
    assert_eq!(selection_event.payload["targetCount"], 0);
    assert_eq!(selection_event.payload["annotationCount"], 0);
    assert_eq!(context.document.source_hash, annotated);
    assert!(context.selection.is_none());
    assert!(context.annotation_regions.is_empty());
    f.finish().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn events_are_runtime_wide_or_filtered_to_one_document() {
    let f = Fixture::new(false).await;
    let second = f
        .runtime
        .library
        .import(
            f.engine.as_ref(),
            ImportRequest {
                title: "second",
                input: SOURCE,
                format: InputFormat::Ly,
                confirmation: None,
                author: "test",
            },
            &RunContext::default(),
        )
        .unwrap()
        .document
        .unwrap();
    let cursor = f.runtime.agent_status().unwrap().seq;
    f.runtime.emit("global", None, None, json!({}));
    f.runtime
        .emit("first", Some(f.doc.document_id), None, json!({}));
    f.runtime
        .emit("second", Some(second.document_id), None, json!({}));
    let all = f
        .runtime
        .events(None, &f.runtime.info().instance_id, cursor)
        .unwrap();
    assert_eq!(all.len(), 3);
    let first = f
        .runtime
        .events(
            Some(f.doc.document_id),
            &f.runtime.info().instance_id,
            cursor,
        )
        .unwrap();
    assert!(first.iter().any(|event| event.r#type == "global"));
    assert!(first.iter().any(|event| event.r#type == "first"));
    assert!(first.iter().all(|event| event.r#type != "second"));
    assert_eq!(
        f.runtime
            .events(Some(f.doc.document_id), "previous-instance", cursor)
            .unwrap_err()
            .code,
        ErrorCode::Conflict
    );
    f.finish().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn context_reports_edit_activity_without_credentials_and_version_renders_are_immutable() {
    let f = Fixture::new(true).await;
    let edit = f.begin();
    let context = f.runtime.context(f.doc.document_id).unwrap();
    let activity = context.edit_activity.as_ref().unwrap();
    assert_eq!(activity.author, "test-agent");
    let focus = activity.focus.as_ref().unwrap();
    assert_eq!(focus.source_hash, f.doc.source_hash);
    assert!(focus.target_measures.is_empty());
    let public = serde_json::to_string(&context).unwrap();
    assert!(!public.contains(&edit.edit_id.to_string()));
    let changed = f.save(b"\\score { { g'1 } }");
    let before = f.runtime.context(f.doc.document_id).unwrap().document;
    let job = f
        .runtime
        .render_version(f.doc.document_id, f.doc.head_version_id.unwrap())
        .unwrap();
    assert_eq!(job.source_hash, Some(f.doc.source_hash.clone()));
    let job = wait_job(&f.runtime, job.job_id).await;
    assert_eq!(job.state, JobState::Done);
    let reference: RenderReference = serde_json::from_value(job.result.unwrap()).unwrap();
    let geometry = f.runtime.geometry(&reference.render_key).unwrap();
    assert_eq!(geometry.source_hash, f.doc.source_hash);
    let after = f.runtime.context(f.doc.document_id).unwrap().document;
    assert_eq!(after, before);
    assert_eq!(after.source_hash, changed);
    assert_eq!(
        f.runtime.library.history(f.doc.document_id).unwrap().len(),
        1
    );
    f.finish().await;
}

#[tokio::test]
async fn edit_focus_tracks_the_reported_snapshot_independently_of_selection() {
    let f = Fixture::new(false).await;
    let doc = &f.doc;
    let submit = |args| f.runtime.edit(serde_json::from_value(args).unwrap());
    let context = || f.runtime.context(doc.document_id).unwrap();
    let target = json!({"staffIndex":1,"measureStart":5,"measureEnd":7});
    let begin = json!({"action":"begin","documentId":doc.document_id,
        "baseVersionId":doc.head_version_id,"expectedSourceHash":doc.source_hash,
        "targetMeasures":[target]});
    let mut invalid = begin.clone();
    invalid["targetMeasures"][0]["measureStart"] = json!(0);
    assert!(submit(invalid).is_err());
    let edit = submit(begin).unwrap();
    let before = context();
    let initial = before.edit_activity.unwrap().focus.unwrap();
    assert_eq!(initial.target_measures[0].staff_index, 1);
    assert_eq!(initial.source_hash, doc.source_hash);

    let mut focus = json!({"action":"focus","documentId":doc.document_id,
        "expectedSourceHash":doc.source_hash,"editId":edit["editId"],
        "targetMeasures":[{"staffIndex":0,"measureStart":8,"measureEnd":8}]});
    for (field, value) in [
        ("editId", json!(EditId::new())),
        ("editId", json!(null)),
        ("expectedSourceHash", json!(ContentHash::of(b"stale"))),
    ] {
        let mut bad = focus.clone();
        bad[field] = value;
        assert!(submit(bad).is_err());
    }
    assert_eq!(context().edit_activity.unwrap().focus.unwrap(), initial);
    submit(focus.clone()).unwrap();
    let after = context();
    assert!(after.seq > before.seq);
    assert!(!serde_json::to_string(&after)
        .unwrap()
        .contains(edit["editId"].as_str().unwrap()));
    let changed = after.edit_activity.unwrap().focus.unwrap();
    assert_eq!(changed.target_measures.len(), 1);
    assert_eq!(changed.target_measures[0].measure_start, 8);
    assert_eq!(after.document.source_hash, doc.source_hash);

    let next = f.save(b"\\score { { d'1 } }");
    assert_eq!(context().edit_activity.unwrap().focus.unwrap(), changed);
    assert!(submit(focus.clone()).is_err());
    focus["expectedSourceHash"] = json!(next);
    submit(focus.clone()).unwrap();
    assert_eq!(
        context().edit_activity.unwrap().focus.unwrap().source_hash,
        next
    );
    focus["targetMeasures"] = json!([]);
    submit(focus.clone()).unwrap();
    assert!(context().edit_activity.unwrap().focus.is_none());
    focus.as_object_mut().unwrap().remove("targetMeasures");
    submit(focus.clone()).unwrap();
    let whole = context().edit_activity.unwrap().focus.unwrap();
    assert_eq!(whole.source_hash, next);
    assert!(whole.target_measures.is_empty());
    let mut end = focus.clone();
    end["action"] = json!("end");
    submit(end).unwrap();
    assert!(context().edit_activity.is_none());
    assert!(submit(focus).is_err());
    f.finish().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn compare_immutable_snapshots_only_within_one_document() {
    let f = Fixture::new(true).await;
    let key = |id| f.runtime.context(id).unwrap().render.unwrap().render_key;
    let first = key(f.doc.document_id);
    let second = f
        .runtime
        .library
        .import(
            f.engine.as_ref(),
            ImportRequest {
                title: "second",
                input: SOURCE,
                format: InputFormat::Ly,
                confirmation: None,
                author: "test",
            },
            &RunContext::default(),
        )
        .unwrap()
        .document
        .unwrap();
    assert_eq!(
        f.runtime
            .compare_renders(first.clone(), key(second.document_id))
            .unwrap_err()
            .code,
        ErrorCode::InvalidRequest
    );
    let job = f.check(f.save(br"\score { \new Staff { c'1 | f'1 | } \layout {} }"));
    assert_eq!(wait_job(&f.runtime, job.job_id).await.state, JobState::Done);
    let changed = key(f.doc.document_id);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let router = http::router(f.runtime.clone(), None, None);
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    // The fixture advertises a fixed authority while the test listener uses a free port.
    let result: ScoreComparison = reqwest::Client::new()
        .get(format!(
            "http://localhost:{port}/api/v1/renders/{first}/compare/{changed}"
        ))
        .header("Host", "127.0.0.1:3211")
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    server.abort();
    assert_eq!(result.left_key, first);
    assert_eq!(result.right_key, changed);
    assert_eq!(result.differences.len(), 1);
    assert_eq!(result.differences[0].left.start, 2);
    assert!(f
        .runtime
        .compare_renders(first.clone(), first)
        .unwrap()
        .differences
        .is_empty());
    f.finish().await;
}
