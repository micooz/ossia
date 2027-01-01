use super::*;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn http_boundary_accepts_configured_lan_hosts_and_origins() {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let engine = Arc::new(Engine::default());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let base = format!("http://192.168.1.20:{port}");
    let runtime = Runtime::new(library, engine, base.clone());
    let scheduler = tokio::spawn(runtime.clone().schedule());
    let app = http::router(runtime.clone(), None, None);
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let client = reqwest::Client::new();
    let local = format!("http://127.0.0.1:{port}");
    assert_eq!(
        client
            .get(format!("{local}/health"))
            .header("Host", format!("192.168.1.20:{port}"))
            .send()
            .await
            .unwrap()
            .status(),
        200
    );
    let response = client
        .get(format!("{local}/api/v1/status"))
        .header("Host", format!("192.168.1.20:{port}"))
        .header("Origin", &base)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()["access-control-allow-origin"], base);
    for (host, origin) in [
        (format!("evil.example:{port}"), None),
        (format!("192.168.1.20:{port}"), Some("https://evil.example")),
    ] {
        let mut request = client
            .get(format!("{local}/api/v1/status"))
            .header("Host", host);
        if let Some(origin) = origin {
            request = request.header("Origin", origin);
        }
        assert_eq!(request.send().await.unwrap().status(), 403);
    }
    runtime.stop().unwrap();
    scheduler.await.unwrap();
    server.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dev_pages_without_lan_redirect_to_vite() {
    let root = tempfile::tempdir().unwrap();
    let library = Library::open(root.path()).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let runtime = Runtime::new(
        library,
        Arc::new(Engine::default()),
        format!("http://localhost:{port}"),
    );
    let origin = "http://127.0.0.1:5173";
    let app = http::router(runtime, Some(root.path().join("dist")), Some(origin.into()));
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    for route in ["/", "/index.html", "/scores?documentId=missing&view=page"] {
        let response = client
            .get(format!("http://127.0.0.1:{port}{route}"))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 307);
        assert_eq!(response.headers()["location"], format!("{origin}{route}"));
    }
    server.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dev_routes_redirect_loopback_to_lan_and_proxy_pages_to_vite() {
    let root = tempfile::tempdir().unwrap();
    let web = tempfile::tempdir().unwrap();
    let dist = web.path().join("packages/desktop/dist");
    let audio = web.path().join("resources/audio");
    std::fs::create_dir_all(&dist).unwrap();
    std::fs::write(dist.join("index.html"), "stale library").unwrap();
    std::fs::create_dir_all(audio.join("salamander")).unwrap();
    std::fs::write(audio.join("salamander/test.ogg"), b"public sample").unwrap();
    std::fs::write(
        audio.join("manifest.json"),
        json!({"instruments":{"piano":{"samples":[{"ogg":"salamander/test.ogg"}]}}}).to_string(),
    )
    .unwrap();
    std::fs::write(
        dist.join("scores.html"),
        "<!doctype html><title>scores-entry</title>",
    )
    .unwrap();
    let library = Library::open(root.path()).unwrap();
    let engine = Arc::new(Engine::default());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let base = format!("http://localhost:{port}");
    let runtime = Runtime::new(library, engine, format!("http://192.168.1.20:{port}"));
    let scheduler = tokio::spawn(runtime.clone().schedule());
    let vite = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", vite.local_addr().unwrap());
    let upstream = axum::Router::new()
        .route("/", axum::routing::get(mock_vite_root))
        .fallback(|uri: axum::http::Uri| async move { format!("vite {uri}") });
    let vite_server = tokio::spawn(async move { axum::serve(vite, upstream).await.unwrap() });
    let app = http::router(runtime.clone(), Some(dist), Some(origin));
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();

    let scores = client
        .get(format!("{base}/scores?documentId=missing"))
        .send()
        .await
        .unwrap();
    assert_eq!(scores.status(), 307);
    assert_eq!(
        scores.headers()["location"],
        format!("http://192.168.1.20:{port}/scores?documentId=missing")
    );
    for path in [
        "/",
        "/index.html",
        "/src/library/index.tsx",
        "/scores?documentId=missing",
        "/@vite/client",
        "/src/score/index.tsx?t=42",
        "/@fs/workspace/packages/ossia-score-viewer/src/components/ScoreView.tsx",
    ] {
        let lan = client
            .get(format!("{base}{path}"))
            .header("Host", format!("192.168.1.20:{port}"))
            .send()
            .await
            .unwrap();
        assert_eq!(lan.status(), 200);
        assert_eq!(lan.text().await.unwrap(), format!("vite {path}"));
    }
    for path in [
        "/@fs/workspace/private.txt",
        "/@fs/workspace/packages/ossia-score-viewer/tests/private.txt",
        "/__open-in-editor",
    ] {
        let response = client
            .get(format!("{base}{path}"))
            .header("Host", format!("192.168.1.20:{port}"))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 404);
    }
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let upgrade = |origin: &str| {
        client
            .get(format!("{base}/?token=test"))
            .header("Host", format!("192.168.1.20:{port}"))
            .header("Origin", origin)
            .header("Connection", "Upgrade")
            .header("Upgrade", "websocket")
            .header("Sec-WebSocket-Protocol", "vite-hmr")
            .header("Sec-WebSocket-Key", STANDARD.encode([0u8; 16]))
            .header("Sec-WebSocket-Version", "13")
    };
    let rejected = upgrade("https://example.org").send().await.unwrap();
    assert_eq!(rejected.status(), 403);
    let handshake = upgrade(&format!("http://192.168.1.20:{port}"))
        .send()
        .await
        .unwrap();
    assert_eq!(handshake.status(), 101);
    let mut socket = handshake.upgrade().await.unwrap();
    socket.write_all(b"ping").await.unwrap();
    let mut reply = [0; 4];
    tokio::time::timeout(Duration::from_secs(3), socket.read_exact(&mut reply))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&reply, b"pong");
    vite_server.abort();

    let sample = client
        .get(format!("{base}/audio/salamander/test.ogg"))
        .send()
        .await
        .unwrap();
    assert_eq!(sample.status(), 200);
    assert_eq!(sample.bytes().await.unwrap().as_ref(), b"public sample");

    runtime.stop().unwrap();
    scheduler.await.unwrap();
    server.abort();
}

async fn mock_vite_root(mut request: axum::extract::Request) -> axum::response::Response {
    use axum::response::IntoResponse;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    if !request.headers().contains_key("upgrade") {
        return format!("vite {}", request.uri()).into_response();
    }
    assert_eq!(request.uri().query(), Some("token=test"));
    assert_eq!(request.headers()["sec-websocket-protocol"], "vite-hmr");
    assert!(request.headers().contains_key("origin"));
    let upgrade = hyper::upgrade::on(&mut request);
    tokio::spawn(async move {
        let mut socket = hyper_util::rt::TokioIo::new(upgrade.await.unwrap());
        let mut input = [0; 4];
        socket.read_exact(&mut input).await.unwrap();
        assert_eq!(&input, b"ping");
        socket.write_all(b"pong").await.unwrap();
    });
    (
        axum::http::StatusCode::SWITCHING_PROTOCOLS,
        [
            ("connection", "Upgrade"),
            ("upgrade", "websocket"),
            ("sec-websocket-protocol", "vite-hmr"),
        ],
    )
        .into_response()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn scores_route_serves_the_spa_and_old_score_route_is_absent() {
    let root = tempfile::tempdir().unwrap();
    let web = tempfile::tempdir().unwrap();
    std::fs::write(
        web.path().join("scores.html"),
        "<!doctype html><title>scores-entry</title>",
    )
    .unwrap();
    std::fs::write(
        web.path().join("index.html"),
        "<!doctype html><title>library-entry</title>",
    )
    .unwrap();
    let library = Library::open(root.path()).unwrap();
    let engine = Arc::new(Engine::default());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let base = format!("http://localhost:{port}");
    let runtime = Runtime::new(library, engine, base.clone());
    let scheduler = tokio::spawn(runtime.clone().schedule());
    let app = http::router(runtime.clone(), Some(web.path().to_owned()), None);
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let client = reqwest::Client::new();
    let home = client.get(&base).send().await.unwrap();
    assert_eq!(home.status(), 200);
    assert!(home.text().await.unwrap().contains("library-entry"));
    let scores = client
        .get(format!("{base}/scores?documentId=missing"))
        .send()
        .await
        .unwrap();
    assert_eq!(scores.status(), 200);
    assert!(scores.text().await.unwrap().contains("scores-entry"));
    assert_eq!(
        client
            .get(format!("{base}/score.html"))
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
    runtime.stop().unwrap();
    scheduler.await.unwrap();
    server.abort();
}
