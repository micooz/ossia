use crate::common::Fixture;
use ossia_backend::*;
use serde_json::json;
use uuid::Uuid;

#[tokio::test]
async fn pinned_marks_are_atomic_retryable_and_preserve_agent_selection() {
    let fixture = Fixture::new(false).await;
    let rt = &fixture.runtime;
    let id = fixture.doc.document_id;
    let target = |n| SelectionTarget::Measure {
        locator: Locator {
            staff_index: 0,
            measure_start: n,
            measure_end: n,
            voice: None,
        },
    };
    let selection = Selection {
        document_id: id,
        source_hash: fixture.doc.source_hash.clone(),
        targets: vec![target(1)],
        annotations: vec![],
    };
    let context = rt.selection(selection.clone()).unwrap();
    let key = context.render.unwrap().render_key;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!(
        "http://{}/api/v1/documents/{id}",
        listener.local_addr().unwrap()
    );
    let app = http::router(rt.clone(), None, None);
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let url = format!("{base}/marks/{key}/{}", Uuid::new_v4());
    let client = reqwest::Client::new();
    let header = "x-ossia-library-id";
    let pin = |r: reqwest::RequestBuilder| {
        r.header("host", "127.0.0.1:3211")
            .header(header, rt.library.library_id())
    };
    let snapshot = pin(client.get(&url))
        .send()
        .await
        .unwrap()
        .json::<MarkSnapshot>()
        .await
        .unwrap();
    let note = json!({"id":"one","targets":[target(2)],"text":"slower"});
    let stroke = json!({"page":1,"width":0.01,"points":[{"x":0.4,"y":0.3}]});
    let write = json!({"expected":snapshot.revision, "operation":Uuid::new_v4(),
        "marks":{"annotations":[note],"strokes":[stroke]}});
    let put = |body: &serde_json::Value| pin(client.put(&url)).json(body).send();
    let unpinned = client
        .put(&url)
        .header("host", "127.0.0.1:3211")
        .json(&write);
    assert_eq!(
        unpinned.try_clone().unwrap().send().await.unwrap().status(),
        400
    );
    assert_eq!(
        unpinned
            .header(header, Uuid::new_v4().to_string())
            .send()
            .await
            .unwrap()
            .status(),
        409
    );
    let mut invalid = write.clone();
    invalid["marks"]["strokes"][0]["width"] = json!(-1);
    assert_eq!(put(&invalid).await.unwrap().status(), 400);
    assert!(
        rt.context(id)
            .unwrap()
            .selection
            .unwrap()
            .annotations
            .is_empty()
    );
    let first = put(&write)
        .await
        .unwrap()
        .json::<MarkSnapshot>()
        .await
        .unwrap();
    assert_eq!(json!(first.receipt), write["operation"]);
    let after = rt.context(id).unwrap();
    assert_eq!(after.selection.as_ref().unwrap().targets, selection.targets);
    assert_eq!(after.selection.unwrap().annotations[0].text, "slower");
    assert_eq!(after.annotation_regions[0].target, target(2));
    let retry = put(&write)
        .await
        .unwrap()
        .json::<MarkSnapshot>()
        .await
        .unwrap();
    assert_eq!(first.revision, retry.revision);
    assert_eq!(rt.library.drawing(id).unwrap().revision, 1);

    // An earlier browser context adds a different annotation after the upload.
    let mut browser = json!(selection);
    browser["previousAnnotations"] = json!([]);
    browser["annotations"] = json!([{"id":"two","targets":[target(1)],"text":"desktop"}]);
    let response = pin(client.put(format!("{base}/selection")))
        .json(&browser)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let mut stale = write.clone();
    stale["expected"] = json!(first.revision);
    stale["operation"] = json!(Uuid::new_v4());
    stale["marks"]["strokes"] = json!([]);
    for request in [stale, write] {
        let current = put(&request)
            .await
            .unwrap()
            .json::<MarkSnapshot>()
            .await
            .unwrap();
        assert_eq!(current.receipt, first.receipt);
        assert_eq!(current.marks.annotations.len(), 2);
        assert_eq!(current.marks.strokes.len(), 1);
    }
    let version = snapshot.head_version_id.unwrap();
    let archive = format!("{url}/{version}");
    let response = pin(client.get(&archive)).send().await.unwrap();
    assert_eq!(response.status(), 200);
    let frozen = response.json::<MarkSnapshot>().await.unwrap();
    assert_eq!(frozen.head_version_id, Some(version));
    assert_eq!(frozen.render_key, key);
    assert_eq!(frozen.marks.annotations.len(), 2);
    assert_eq!(frozen.marks.strokes, first.marks.strokes);
    assert_eq!(frozen.receipt, first.receipt);
    assert!(
        !pin(client.put(&archive))
            .json(&invalid)
            .send()
            .await
            .unwrap()
            .status()
            .is_success()
    );
    assert_eq!(
        client
            .get(&archive)
            .header("host", "127.0.0.1:3211")
            .send()
            .await
            .unwrap()
            .status(),
        400
    );
    server.abort();
    fixture.finish().await;
}
