use crate::common::Fixture;
use ossia_backend::http;
use reqwest::Client;
use serde_json::{Value, json};
use uuid::Uuid;

const HEADER: &str = "x-ossia-library-id";
const IDENTITY: &str = "/api/v1/library/identity";

#[tokio::test]
async fn identity_and_pinned_reads_share_the_http_boundary() {
    let fixture = Fixture::new(false).await;
    let web = tempfile::tempdir().unwrap();
    let audio = web.path().join("audio");
    std::fs::create_dir_all(audio.join("salamander")).unwrap();
    std::fs::write(audio.join("salamander/test.mp3"), b"sample").unwrap();
    std::fs::write(
        audio.join("manifest.json"),
        json!({"instruments":{"piano":{"samples":[{"mp3":"salamander/test.mp3"}]}}}).to_string(),
    )
    .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let app = http::router(fixture.runtime.clone(), Some(web.path().to_owned()), None);
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let client = Client::new();
    let get = |path: &str| {
        client
            .get(format!("{base}{path}"))
            .header("Host", "127.0.0.1:3211")
    };
    let response = get(IDENTITY).send().await.unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()["cache-control"], "no-store");
    let expected = fixture.runtime.library.library_id();
    assert_eq!(
        response.json::<Value>().await.unwrap(),
        json!({"libraryId":expected})
    );
    assert_eq!(Uuid::parse_str(expected).unwrap().to_string(), expected);
    assert_ne!(expected, fixture.runtime.info().instance_id);

    let wrong = Uuid::new_v4().to_string();
    let context = format!("/api/v1/documents/{}/context", fixture.doc.document_id);
    let response = get(&context).send().await.unwrap();
    assert_eq!(response.status(), 200);
    assert!(!response.headers().contains_key(HEADER));
    let body: Value = response.json().await.unwrap();
    let key = body["render"]["renderKey"].as_str().unwrap();
    for path in [
        IDENTITY,
        &context,
        &format!("/api/v1/renders/{key}/pages/1"),
        &format!("/api/v1/renders/{key}/geometry"),
        "/audio/manifest.json",
        "/audio/salamander/test.mp3",
    ] {
        let response = get(path).header(HEADER, &wrong).send().await.unwrap();
        assert_eq!(response.status(), 409, "{path}");
        assert!(!response.headers().contains_key(HEADER));
        let response = get(path).header(HEADER, expected).send().await.unwrap();
        assert_eq!(response.status(), 200, "{path}");
        assert_eq!(response.headers()[HEADER], expected);
        assert_eq!(response.headers()["cache-control"], "no-store");
    }
    let duplicate = get(IDENTITY)
        .header(HEADER, expected)
        .header(HEADER, &wrong);
    assert_eq!(duplicate.send().await.unwrap().status(), 409);
    for request in [
        client
            .get(format!("{base}{IDENTITY}"))
            .header("Host", "192.168.1.20:3211"),
        get(IDENTITY).header("Origin", "http://192.168.1.20:3211"),
    ] {
        assert_eq!(
            request
                .header(HEADER, &wrong)
                .send()
                .await
                .unwrap()
                .status(),
            403
        );
    }
    server.abort();
    fixture.finish().await;
}
