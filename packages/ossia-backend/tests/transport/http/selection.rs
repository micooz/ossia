use crate::common::Fixture;
use ossia_backend::{DocumentContext, Locator, SelectionTarget, http};
use serde_json::{Value, json};

#[tokio::test]
async fn stale_browser_selections_merge_independent_edits_and_reject_conflicts() {
    let fixture = Fixture::new(false).await;
    let id = fixture.doc.document_id;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!(
        "http://{}/api/v1/documents/{id}/selection",
        listener.local_addr().unwrap()
    );
    let app = http::router(fixture.runtime.clone(), None, None);
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let target = SelectionTarget::Measure {
        locator: Locator {
            staff_index: 0,
            measure_start: 1,
            measure_end: 1,
            voice: None,
        },
    };
    let note = |id: &str, text: &str| json!({"id":id,"targets":[target],"text":text});
    let client = reqwest::Client::new();
    let put = |tab: &str, previous: Value, next: Value| {
        client
            .put(&url)
            .header("host", "127.0.0.1:3211")
            .header("x-ossia-client-id", tab)
            .json(&json!({
                "documentId":id, "sourceHash":fixture.doc.source_hash, "targets":[target],
                "previousAnnotations":previous, "annotations":next
            }))
            .send()
    };
    let a = note("a", "first");
    let b = note("b", "second");
    let updated = note("a", "revised");
    assert_eq!(
        put("one", json!([]), json!([a])).await.unwrap().status(),
        200
    );
    // A click from a tab opened before the first write leaves that write intact.
    let clicked = put("two", json!([]), json!([]))
        .await
        .unwrap()
        .json::<DocumentContext>()
        .await
        .unwrap();
    assert_eq!(clicked.selection.unwrap().annotations[0].text, "first");
    assert_eq!(
        put("two", json!([]), json!([b])).await.unwrap().status(),
        200
    );
    assert_eq!(
        put("one", json!([a]), json!([updated]))
            .await
            .unwrap()
            .status(),
        200
    );
    for proposed in [json!([note("a", "other")]), json!([])] {
        assert_eq!(
            put("two", json!([a]), proposed).await.unwrap().status(),
            409
        );
    }
    let current = fixture.runtime.context(id).unwrap().selection.unwrap();
    assert_eq!(current.annotations.len(), 2);
    assert_eq!(current.annotations[0].text, "revised");
    assert_eq!(current.annotations[1].text, "second");
    server.abort();
    fixture.finish().await;
}
