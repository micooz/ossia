use super::*;
use serde_json::json;

#[test]
fn runtime_events_normalize_paths_without_rewriting_content() {
    let event = RuntimeEvent {
        instance_id: "test".into(),
        seq: 7,
        r#type: "job".into(),
        document_id: None,
        source_hash: None,
        payload: json!({
            "path": r"\\?\E:\Projects\ossia\exports\score.pdf",
            "content": r"literal \\?\E:\Projects\ossia\score.ly"
        }),
    };

    let data = event_data(&event);
    let value: Value = serde_json::from_str(&data).unwrap();

    assert_eq!(
        value["payload"]["path"],
        r"E:\Projects\ossia\exports\score.pdf"
    );
    assert_eq!(
        value["payload"]["content"],
        r"literal \\?\E:\Projects\ossia\score.ly"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn score_drop_requires_local_peer_and_confirmation_for_the_exact_package() {
    use axum::{
        body::{to_bytes, Body},
        extract::ConnectInfo,
    };
    use std::{io::Write, net::SocketAddr};
    let f = crate::common::Fixture::new(true).await;
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    encoder
        .write_all(include_bytes!(
            "../../../../../tests/fixtures/contracts/website-score.json"
        ))
        .unwrap();
    let bytes = encoder.finish().unwrap();
    let request = |ip: &str, query: &str| {
        Request::builder()
            .method("POST")
            .uri(format!("/api/v1/library/score-package{query}"))
            .extension(ConnectInfo(ip.parse::<SocketAddr>().unwrap()))
            .header("Origin", "http://127.0.0.1:3211")
            .header("Content-Type", "application/octet-stream")
            .body(Body::from(bytes.clone()))
            .unwrap()
    };
    let run = |request| score_package(f.runtime.clone(), request);
    let local = "127.0.0.1:4444";
    let query = format!("?confirm={}", ContentHash::of(&bytes));
    assert_eq!(
        run(request("203.0.113.5:4444", &query))
            .await
            .unwrap_err()
            .code,
        ErrorCode::Forbidden
    );
    let mut no_origin = request(local, &query);
    no_origin.headers_mut().remove("Origin");
    assert!(run(no_origin).await.is_err());
    assert!(run(request(local, "?confirm=wrong")).await.is_err());
    async fn data(response: Response) -> Value {
        serde_json::from_slice(&to_bytes(response.into_body(), 4096).await.unwrap()).unwrap()
    }
    let preview = data(run(request("[::1]:4444", "")).await.unwrap()).await;
    assert_eq!(
        preview,
        json!({"slug":"memory-check","digest":ContentHash::of(&bytes)})
    );
    assert!(f
        .runtime
        .library
        .website_document("memory-check")
        .unwrap()
        .is_none());
    let imported = data(run(request(local, &query)).await.unwrap()).await;
    assert!(imported["documentId"].is_string());
    let existing = data(run(request(local, "")).await.unwrap()).await;
    assert_eq!(existing["documentId"], imported["documentId"]);
}
