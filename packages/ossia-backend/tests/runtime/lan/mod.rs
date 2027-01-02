use super::*;
use crate::{common::Fixture, http, ipc};
use reqwest::{Certificate, Client, StatusCode};
use tokio::net::TcpListener;
use transport::{Peer, WebListener};

#[test]
fn device_lifecycle_preserves_issuer_and_revocation() {
    let home = tempfile::tempdir().unwrap();
    let original = Lan::open(home.path()).unwrap();
    let id = Uuid::new_v4();
    assert!(original.start(id, "iPad", false, None).is_err());
    let commitment = digest(&format!("{id}{}", original.authority.pem));
    let wrong = original.prepare(commitment.clone()).unwrap();
    assert!(
        original
            .start(Uuid::new_v4(), "iPad", false, Some(wrong))
            .is_err()
    );
    assert!(original.start(id, "iPad", false, Some(wrong)).is_err());
    let nonce = original.prepare(commitment).unwrap();
    let response = original.start(id, "iPad", false, Some(nonce)).unwrap();
    assert_eq!(response["nonce"], nonce.to_string());
    let expected = crate::ContentHash::of(
        format!(
            "{id}{}{}",
            original.authority.pem,
            response["nonce"].as_str().unwrap()
        )
        .as_bytes(),
    );
    assert_eq!(
        response["code"],
        format!(
            "{:06}",
            u32::from_str_radix(&expected.as_str()[..8], 16).unwrap() % 1_000_000
        )
    );
    assert!(original.start(id, "iPhone", false, Some(nonce)).is_err());
    assert_eq!(
        original.poll(id, false, false).unwrap().0["state"],
        "pending"
    );
    original
        .manage(Some(Change {
            action: "approve".into(),
            value: id.to_string(),
        }))
        .unwrap();
    assert!(original.poll(id, true, false).unwrap().1.is_none());
    let token = original.poll(id, false, false).unwrap().1.unwrap();
    assert!(original.poll(id, false, false).unwrap().1.is_none());
    let device = original.authenticate(&token, false).unwrap();
    assert!(original.authenticate(&token, true).is_none());
    let job = crate::JobId::new();
    original.remember_job(device, job);
    assert!(original.owns_job(device, job));
    assert!(!original.owns_job(Uuid::new_v4(), job));
    assert!(!original.owns_job(device, crate::JobId::new()));
    assert!(
        !std::fs::read_to_string(&original.path)
            .unwrap()
            .contains(&token)
    );
    let reloaded = Lan::open(home.path()).unwrap();
    assert_eq!(reloaded.authority.pem, original.authority.pem);
    assert_eq!(reloaded.authenticate(&token, false), Some(device));
    reloaded
        .manage(Some(Change {
            action: "revoke".into(),
            value: device.to_string(),
        }))
        .unwrap();
    assert!(!reloaded.active(device));
    assert!(
        Lan::open(home.path())
            .unwrap()
            .authenticate(&token, false)
            .is_none()
    );
}

#[test]
fn cancelled_expired_and_declined_requests_never_issue_credentials() {
    let home = tempfile::tempdir().unwrap();
    let lan = Lan::open(home.path()).unwrap();
    for case in ["cancel", "expire", "deny"] {
        let id = Uuid::new_v4();
        lan.start(id, "Safari", true, None).unwrap();
        match case {
            "expire" => {
                lan.state
                    .lock()
                    .unwrap()
                    .requests
                    .get_mut(&id)
                    .unwrap()
                    .expires = now() - 1
            }
            "deny" => {
                lan.manage(Some(Change {
                    action: "deny".into(),
                    value: id.to_string(),
                }))
                .unwrap();
            }
            _ => {}
        }
        let (status, token) = lan.poll(id, true, case == "cancel").unwrap();
        assert!(token.is_none());
        assert_eq!(
            status["state"],
            if case == "deny" { "denied" } else { "expired" }
        );
        assert!(
            lan.manage(Some(Change {
                action: "approve".into(),
                value: id.to_string()
            }))
            .is_err()
        );
    }
    assert_eq!(lan.manage(None).unwrap()["devices"], json!([]));
}

#[tokio::test]
async fn localhost_and_remote_reader_permissions_on_one_listener() {
    let f = Fixture::new(false).await;
    let runtime = f.runtime.clone();
    assert!(runtime.lan.set(Lan::open(f.root.path()).unwrap()).is_ok());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let port = addr.port();
    let advertised = format!("192.168.1.66:{port}");
    runtime.update_web_access(crate::runtime::web_access::WebAccess {
        base_url: format!("http://{advertised}"),
        allowed_hosts: vec!["192.168.1.66".into(), "127.0.0.1".into()],
    });
    let web = http::router(runtime.clone(), None, None);
    let service = web.into_make_service_with_connect_info::<Peer>();
    let listener = WebListener::new(listener, runtime.clone());
    let server = tokio::spawn(async move { axum::serve(listener, service).await.unwrap() });
    let client = Client::builder().no_proxy().build().unwrap();
    // A remotely served page running on the desktop is still a remote origin.
    let denied = client
        .post(format!("http://{addr}/api/v1/library/score-copy/read"))
        .header("Origin", format!("https://{advertised}"))
        .json(&json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);
    let local = client.get(format!("http://{addr}/api/v1/library/scores"));
    assert_eq!(
        local.try_clone().unwrap().send().await.unwrap().status(),
        200
    );
    assert_eq!(
        local
            .header("Host", &advertised)
            .send()
            .await
            .unwrap()
            .status(),
        401
    );
    let identity: Value = client
        .get(format!("http://{addr}/api/v1/library/identity"))
        .header("Host", &advertised)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let cert = Certificate::from_pem(identity["tlsRoot"].as_str().unwrap().as_bytes()).unwrap();
    let client = Client::builder()
        .no_proxy()
        .tls_certs_only([cert])
        .build()
        .unwrap();
    let get = |path: &str| {
        client
            .get(format!("https://{addr}{path}"))
            .header("Host", &advertised)
    };
    let post = |path: &str| {
        client
            .post(format!("https://{addr}{path}"))
            .header("Host", &advertised)
    };
    for path in [
        "/api/v1/library/scores",
        "/api/v1/status",
        "/audio/manifest.json",
        "/api/v1/events",
        "/assets/main.js",
    ] {
        assert_eq!(
            get(path).send().await.unwrap().status(),
            StatusCode::UNAUTHORIZED,
            "{path}"
        );
    }
    let page = get("/scores").send().await.unwrap().text().await.unwrap();
    assert!(page.contains("申请连接"));
    for browser in [true, false] {
        let id = Uuid::new_v4();
        let nonce = if browser {
            Value::Null
        } else {
            let commitment = digest(&format!("{id}{}", identity["tlsRoot"].as_str().unwrap()));
            let prepare = post("/api/v1/pair/prepare")
                .json(&json!({"commitment":commitment}))
                .send()
                .await
                .unwrap()
                .json::<Value>()
                .await
                .unwrap();
            assert!(prepare["nonce"].is_string());
            prepare["nonce"].clone()
        };
        let pair = |path: &str| {
            let req = post(path).json(&json!({"requestId":id,"name":"iPad","nonce":nonce}));
            if browser {
                req.header("Origin", format!("https://{advertised}"))
            } else {
                req
            }
        };
        let result: Value = pair("/api/v1/pair/start")
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(result["requestId"], id.to_string());
        let state = ipc::dispatch(&runtime, "management-lan", Value::Null).unwrap();
        assert_eq!(state["pending"][0]["code"], result["code"]);
        ipc::dispatch(
            &runtime,
            "management-lan",
            json!({"action":"approve","value":id}),
        )
        .unwrap();
        let response = pair("/api/v1/pair/poll").send().await.unwrap();
        let (header, credential) = if browser {
            let cookie = response.headers()["Set-Cookie"].to_str().unwrap();
            for flag in ["Secure", "HttpOnly", "SameSite=Strict"] {
                assert!(cookie.contains(flag));
            }
            let credential = cookie.split(';').next().unwrap().to_owned();
            assert!(
                response
                    .json::<Value>()
                    .await
                    .unwrap()
                    .get("token")
                    .is_none()
            );
            ("Cookie", credential)
        } else {
            let value = response.json::<Value>().await.unwrap();
            (
                "Authorization",
                format!("Bearer {}", value["token"].as_str().unwrap()),
            )
        };
        let read = || {
            get("/api/v1/library/scores")
                .header(header, &credential)
                .header(
                    "x-ossia-library-id",
                    identity["libraryId"].as_str().unwrap(),
                )
        };
        let response = read().send().await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()["x-ossia-library-id"],
            runtime.library.library_id()
        );
        assert_eq!(response.json::<Value>().await.unwrap()["total"], 1);
        let status = get("/api/v1/status")
            .header(header, &credential)
            .send()
            .await
            .unwrap()
            .json::<Value>()
            .await
            .unwrap();
        assert_eq!(status["runtime"]["home"], "");
        for path in [
            "/api/v1/jobs/unknown",
            "/api/v1/jobs/unknown/output",
            "/api/v1/jobs/unknown/outputs/0",
        ] {
            assert_eq!(
                get(path)
                    .header(header, &credential)
                    .send()
                    .await
                    .unwrap()
                    .status(),
                403
            );
        }
        for path in [
            "/api/v1/documents",
            "/api/v1/documents/test/restore",
            "/api/v1/documents/test/versions/delete",
            "/api/v1/jobs/test/reveal",
            "/api/v1/documents/test/edits",
            "/api/v1/other",
        ] {
            let response = post(path)
                .header(header, &credential)
                .header("Origin", format!("https://{advertised}"))
                .send()
                .await
                .unwrap();
            assert_eq!(response.status(), 403, "{path}");
        }
        let state = ipc::dispatch(&runtime, "management-lan", Value::Null).unwrap();
        ipc::dispatch(
            &runtime,
            "management-lan",
            json!({"action":"revoke","value":state["devices"][0]["id"]}),
        )
        .unwrap();
        assert_eq!(read().send().await.unwrap().status(), 401);
    }
    server.abort();
    f.finish().await;
}
