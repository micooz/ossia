mod common;

use common::{Engine, SOURCE, wait_job};
use ossia_backend::*;
use ossia_library::Library;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};

#[path = "http_ipc/document_checks.rs"]
mod document_checks;
#[path = "http_ipc/documents.rs"]
mod documents;
#[path = "transport/http/identity.rs"]
mod identity;
#[path = "transport/http/marks.rs"]
mod marks;
#[path = "http_ipc/routing.rs"]
mod routing;
#[path = "transport/http/score_copy.rs"]
mod score_copy;
#[path = "transport/http/selection.rs"]
mod selection;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn browser_diagnostics_validate_origin_payload_and_rate() {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let runtime = Runtime::new(library, Arc::new(Engine::default()), base.clone());
    let server = tokio::spawn(async move {
        axum::serve(listener, http::router(runtime, None, None))
            .await
            .unwrap()
    });
    let client = reqwest::Client::new();
    let url = format!("{base}/api/v1/diagnostics/browser");
    let body = json!({"failure":"svg-parse", "documentId":null, "requestId":null});
    assert_eq!(
        client.post(&url).json(&body).send().await.unwrap().status(),
        403
    );
    let rejected = client
        .post(&url)
        .header("Origin", "https://evil.example")
        .json(&body)
        .send()
        .await
        .unwrap();
    assert_eq!(rejected.status(), 403);
    assert!(rejected.headers().contains_key("x-ossia-request-id"));
    let rejected_host = client
        .get(&url)
        .header("Host", "evil.example:1")
        .send()
        .await
        .unwrap();
    assert_eq!(rejected_host.status(), 403);
    assert!(rejected_host.headers().contains_key("x-ossia-request-id"));
    assert_eq!(
        client
            .post(&url)
            .header("Origin", &base)
            .json(&json!({"failure":"unrecognized"}))
            .send()
            .await
            .unwrap()
            .status(),
        400
    );
    for _ in 0..30 {
        let response = client
            .post(&url)
            .header("Origin", &base)
            .json(&body)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 204);
        assert!(response.headers().contains_key("x-ossia-request-id"));
    }
    assert_eq!(
        client
            .post(&url)
            .header("Origin", &base)
            .json(&body)
            .send()
            .await
            .unwrap()
            .status(),
        429
    );
    server.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn language_route_persists_and_broadcasts_only_valid_changes() {
    let root = tempfile::tempdir().unwrap();
    let mut initial = preferences::load(root.path()).unwrap();
    initial.theme = UiTheme::Dark;
    preferences::save(root.path(), &initial).unwrap();
    let library = Library::open(root.path()).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let runtime = Runtime::new(library, Arc::new(Engine::default()), base.clone());
    let app = http::router(runtime.clone(), None, None);
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let client = reqwest::Client::new();
    let before = runtime.agent_status().unwrap();
    assert_eq!(
        client
            .put(format!("{base}/api/v1/ui-language"))
            .json(&json!({"language":"zh-CN"}))
            .send()
            .await
            .unwrap()
            .status(),
        200
    );
    let saved = preferences::load(root.path()).unwrap();
    assert_eq!(saved.language, Some(UiLanguage::ZhCn));
    assert_eq!(saved.theme, UiTheme::Dark);
    assert_eq!(runtime.ui_language(), saved.language);
    let events = runtime
        .events(None, &before.instance_id, before.seq)
        .unwrap();
    assert!(
        events
            .iter()
            .any(|event| event.r#type == "ui-language-changed")
    );
    assert!(
        !client
            .put(format!("{base}/api/v1/ui-language"))
            .json(&json!({"language":"invalid"}))
            .send()
            .await
            .unwrap()
            .status()
            .is_success()
    );
    assert_eq!(runtime.ui_language(), Some(UiLanguage::ZhCn));
    server.abort();
}

#[test]
fn ipc_handshake_rejects_wrong_home_schema_and_protocol() {
    let f = tempfile::tempdir().unwrap();
    let home = f.path().canonicalize().unwrap();
    let home_text = path_text(&home);
    let mut info = RuntimeInfo {
        runtime_version: "test".into(),
        protocol_version: PROTOCOL_VERSION,
        schema_version: SCHEMA_VERSION,
        instance_id: "test".into(),
        home: home_text,
        web_base_url: "http://localhost:3211".into(),
        capabilities: vec![],
    };
    assert!(ipc::verify_handshake(&home, &info).is_ok());
    info.home = home.to_string_lossy().into_owned();
    assert!(ipc::verify_handshake(&home, &info).is_ok());
    info.home = path_text(&home);
    info.protocol_version = PROTOCOL_VERSION + 1;
    assert_eq!(
        ipc::verify_handshake(&home, &info).unwrap_err().code,
        ErrorCode::RuntimeIncompatible
    );
    info.protocol_version = PROTOCOL_VERSION;
    info.schema_version = SCHEMA_VERSION + 1;
    assert!(ipc::verify_handshake(&home, &info).is_err());
}
