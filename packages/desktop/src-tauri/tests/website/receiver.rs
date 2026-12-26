use super::*;
use reqwest::Client;
use serde_json::Value;

const TOKEN: &str = "a21a2bd5-dac8-48dc-833c-aeb585a40510";
const ORIGIN: &str = "https://ossia.apporz.com";

fn link(version: u32) -> Link {
    let raw = format!(
        "ossia://import/canon?v={version}&revision={}&session={TOKEN}",
        "a".repeat(64)
    );
    Link::parse(Url::parse(&raw).unwrap()).unwrap()
}

#[test]
fn links_require_only_known_parameters_and_valid_identifiers() {
    for url in [
        "ossia://import/abc",
        "ossia://evil/canon",
        "ossia://import/a/b",
        "ossia://user@import/canon",
        "https://import/canon",
        "ossia://import:1234/abc",
    ] {
        let raw = format!("{url}?v=1&revision={}&session={TOKEN}", "a".repeat(64));
        if url == "ossia://import/abc" {
            for suffix in [
                "&session=test",
                "&v=2",
                "&url=file:///score.ly",
                "#fragment",
            ] {
                assert!(Link::parse(Url::parse(&format!("{raw}{suffix}")).unwrap()).is_err());
            }
        } else {
            assert!(Link::parse(Url::parse(&raw).unwrap()).is_err());
        }
    }
}

async fn fixture(version: u32, existing: bool) -> (Client, String, oneshot::Receiver<Action>) {
    let shared = Shared::default();
    let link = link(version);
    let key = link.digest();
    let (sender, receiver) = oneshot::channel();
    shared.lock().unwrap().sessions.insert(
        key.clone(),
        Session {
            link,
            started: Instant::now(),
            existing,
            ready: false,
            sender,
        },
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1/import/{key}", listener.local_addr().unwrap());
    tokio::spawn(serve(listener, shared));
    let mut headers = HeaderMap::new();
    headers.insert(header::HOST, ADDRESS.parse().unwrap());
    headers.insert(header::ORIGIN, ORIGIN.parse().unwrap());
    let client = Client::builder()
        .default_headers(headers)
        .timeout(Duration::from_secs(5))
        .no_proxy()
        .build()
        .unwrap();
    (client, url, receiver)
}

async fn json_body(response: reqwest::Response) -> Value {
    serde_json::from_slice(&response.bytes().await.unwrap()).unwrap()
}

#[tokio::test]
async fn launch_proof_cors_and_one_use_upload() {
    let (client, url, receiver) = fixture(1, false).await;
    for (header, value) in [
        (header::ORIGIN, "https://example.org"),
        (header::HOST, "evil.example.com"),
    ] {
        let rejected = client.get(&url).header(header, value).send().await.unwrap();
        assert_eq!(rejected.status(), StatusCode::FORBIDDEN);
        assert!(rejected
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .is_none());
    }
    let preflight = client.request(Method::OPTIONS, &url).send().await.unwrap();
    assert_eq!(preflight.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        preflight.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN],
        ORIGIN
    );
    let hello = json_body(client.get(&url).send().await.unwrap()).await;
    assert_eq!(hello["session"], TOKEN);
    assert_eq!(hello["existing"], false);
    assert_eq!(hello["supportedSnapshotVersions"], json!([1]));
    let body =
        json!({"v":1,"slug":"canon","revision":"a".repeat(64),"snapshot":{"annotations":[]}})
            .to_string();
    let upload = || {
        client
            .post(&url)
            .header(header::CONTENT_TYPE, "application/json")
            .body(body.clone())
            .send()
    };
    let (response, ()) = tokio::join!(upload(), async move {
        let Action::Import(package, reply) = receiver.await.unwrap() else {
            panic!("expected import")
        };
        assert_eq!(package.slug, "canon");
        reply.send(true).unwrap();
    });
    assert_eq!(json_body(response.unwrap()).await, json!({"ok":true}));
    assert_eq!(upload().await.unwrap().status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn lookup_returns_existing_or_requests_an_upgrade() {
    let (client, url, receiver) = fixture(1, true).await;
    assert_eq!(
        json_body(client.get(&url).send().await.unwrap()).await["existing"],
        true
    );
    assert!(matches!(receiver.await.unwrap(), Action::Reveal));
    let (client, url, _guard) = fixture(2, false).await;
    let response = client.get(&url).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::UPGRADE_REQUIRED);
    assert_eq!(json_body(response).await["session"], TOKEN);
}

#[tokio::test]
async fn a_different_score_or_missing_handshake_is_rejected() {
    for handshake in [true, false] {
        let (client, url, receiver) = fixture(1, false).await;
        if handshake {
            client.get(&url).send().await.unwrap();
        }
        let body =
            json!({"v":1,"slug":"other","revision":"a".repeat(64),"snapshot":{}}).to_string();
        let response = client
            .post(url)
            .header(header::CONTENT_TYPE, "application/json")
            .body(body)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CONFLICT);
        assert!(receiver.await.is_err());
    }
}
