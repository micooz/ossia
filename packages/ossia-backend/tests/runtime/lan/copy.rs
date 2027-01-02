use super::*;
use crate::{
    common::Fixture,
    http, ipc,
    runtime::lan::transport::{Peer, WebListener},
};
use reqwest::{Certificate, Client};
use tokio::net::TcpListener;

#[tokio::test]
async fn browser_offer_is_claimed_over_pinned_https_and_approved_once() {
    let fixture = Fixture::new(false).await;
    let runtime = fixture.runtime.clone();
    let lan = runtime
        .lan
        .get_or_init(|| Lan::open(fixture.root.path()).unwrap());
    let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = socket.local_addr().unwrap();
    let advertised = format!("192.168.1.66:{}", addr.port());
    runtime.update_web_access(crate::runtime::web_access::WebAccess {
        base_url: format!("http://{advertised}"),
        allowed_hosts: vec!["192.168.1.66".into(), "127.0.0.1".into()],
    });
    let service =
        http::router(runtime.clone(), None, None).into_make_service_with_connect_info::<Peer>();
    let socket = WebListener::new(socket, runtime.clone());
    let server = tokio::spawn(async move { axum::serve(socket, service).await.unwrap() });
    let client = Client::builder()
        .no_proxy()
        .tls_certs_only([Certificate::from_pem(lan.authority.pem.as_bytes()).unwrap()])
        .build()
        .unwrap();
    let manage = |data| ipc::dispatch(&runtime, "management-lan", data).unwrap();
    let id = Uuid::new_v4();
    lan.start(id, "Browser", true, None).unwrap();
    manage(json!({"action":"approve","value":id}));
    let token = lan.poll(id, true, false).unwrap().1.unwrap();
    let device = lan.authenticate(&token, true).unwrap();
    let post = |operation: &str| {
        client
            .post(format!(
                "https://{addr}/api/v1/library/copy-once/{operation}"
            ))
            .header("Host", &advertised)
    };
    let origin = format!("https://{advertised}");
    for action in ["denyCopy", "expire", "cancel", "approveCopy", "revoke"] {
        let claim = ScoreClaim {
            offer: ScoreOffer {
                origin: origin.clone(),
                ca: Some(lan.authority.pem.clone()),
                source: runtime.local_info.instance_id.parse().unwrap(),
                ticket: Uuid::new_v4(),
            },
            claim: Uuid::new_v4(),
            target: Uuid::new_v4(),
            offset: 0,
        };
        let args = json!({"offer":claim.offer,"documentId":fixture.doc.document_id});
        let prepare = || {
            post("prepare")
                .header("Origin", &origin)
                .header("Cookie", format!("__Host-ossia={token}"))
                .json(&args)
        };
        let read = || post("read").json(&claim);
        assert_eq!(
            post("prepare").json(&args).send().await.unwrap().status(),
            401
        );
        assert_eq!(
            prepare()
                .send()
                .await
                .unwrap()
                .json::<Value>()
                .await
                .unwrap(),
            json!({"kind":"ready"})
        );
        assert_eq!(prepare().send().await.unwrap().status(), 410);
        assert_eq!(
            read()
                .header("Origin", &origin)
                .send()
                .await
                .unwrap()
                .status(),
            403
        );
        assert!(matches!(
            lan.claim_copy(
                &runtime,
                "192.168.1.55".parse().unwrap(),
                claim.clone(),
                false
            ),
            Err(CopyError::Gone)
        ));
        assert_eq!(manage(Value::Null)["copies"], json!([]));
        assert!(
            read()
                .send()
                .await
                .unwrap()
                .json::<Value>()
                .await
                .unwrap()
                .is_null()
        );
        let state = manage(Value::Null);
        let request = &state["copies"][0];
        assert_eq!(request["name"], "Browser");
        assert_eq!(request["title"], fixture.doc.title);
        assert_ne!(request["id"], claim.offer.ticket.to_string());
        for key in ["claim", "target", "offset"] {
            let mut changed = serde_json::to_value(&claim).unwrap();
            changed[key] = if key == "offset" {
                json!(1)
            } else {
                json!(Uuid::new_v4())
            };
            assert_eq!(
                post("read").json(&changed).send().await.unwrap().status(),
                410
            );
            if key != "offset" {
                assert_eq!(
                    post("cancel").json(&changed).send().await.unwrap().status(),
                    410
                );
            }
        }
        match action {
            "cancel" => assert_eq!(
                post("cancel").json(&claim).send().await.unwrap().status(),
                200
            ),
            "revoke" => {
                manage(json!({"action":"approveCopy","value":request["id"]}));
                manage(json!({"action":"revoke","value":device}));
            }
            "expire" => {
                lan.state
                    .lock()
                    .unwrap()
                    .copies
                    .sessions
                    .get_mut(&claim.offer.ticket)
                    .unwrap()
                    .expires = now() - 1
            }
            _ => {
                manage(json!({"action":action,"value":request["id"]}));
            }
        }
        assert_eq!(manage(Value::Null)["copies"], json!([]));
        if action == "approveCopy" {
            let fetch = async {
                loop {
                    let response = read().send().await.unwrap();
                    assert_eq!(response.status(), 200);
                    if let Some(chunk) = response.json::<Option<ScoreChunk>>().await.unwrap() {
                        break chunk;
                    }
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            };
            let chunk = tokio::time::timeout(Duration::from_secs(5), fetch)
                .await
                .unwrap();
            let bytes = STANDARD.decode(chunk.data).unwrap();
            assert!(bytes.starts_with(b"PK\x03\x04"));
            assert_eq!(chunk.total, bytes.len() as u64);
        }
        assert_eq!(
            read().send().await.unwrap().status(),
            if action == "denyCopy" { 403 } else { 410 }
        );
    }
    server.abort();
    fixture.finish().await;
}

#[tokio::test]
async fn abandoned_drags_never_displace_a_claimed_transfer() {
    let f = Fixture::new(false).await;
    let runtime = &f.runtime;
    let lan = runtime
        .lan
        .get_or_init(|| Lan::open(f.root.path()).unwrap());
    let authorize = || {
        let id = Uuid::new_v4();
        lan.start(id, "Browser", true, None).unwrap();
        ipc::dispatch(
            runtime,
            "management-lan",
            json!({"action":"approve","value":id}),
        )
        .unwrap();
        let token = lan.poll(id, true, false).unwrap().1.unwrap();
        lan.authenticate(&token, true).unwrap()
    };
    let ip = "192.168.1.25".parse().unwrap();
    let prepare = |device| {
        let offer = ScoreOffer {
            source: runtime.local_info.instance_id.parse().unwrap(),
            ticket: Uuid::new_v4(),
            origin: "https://192.168.1.16:1234".into(),
            ca: Some(lan.authority.pem.clone()),
        };
        lan.offer_copy(runtime, ip, device, offer.clone(), f.doc.document_id)?;
        Ok::<_, CopyError>(ScoreClaim {
            offer,
            target: Uuid::new_v4(),
            claim: Uuid::new_v4(),
            offset: 0,
        })
    };
    let device = authorize();
    let other = prepare(authorize()).unwrap();
    let pending = prepare(device).unwrap();
    assert!(
        lan.claim_copy(runtime, ip, pending.clone(), false)
            .unwrap()
            .is_none()
    );
    let abandoned = prepare(device).unwrap();
    let mut recent = VecDeque::new();
    for _ in 0..10 {
        recent.push_front(prepare(device).unwrap());
    }
    assert!(matches!(
        lan.claim_copy(runtime, ip, abandoned, false),
        Err(CopyError::Gone)
    ));
    for item in [pending, other]
        .into_iter()
        .chain(recent.into_iter().take(6))
    {
        assert!(lan.claim_copy(runtime, ip, item, false).unwrap().is_none());
    }
    assert_eq!(
        lan.manage(None).unwrap()["copies"]
            .as_array()
            .unwrap()
            .len(),
        8
    );
    assert!(matches!(prepare(device), Err(CopyError::Busy)));
    f.finish().await;
}

#[tokio::test]
async fn large_copy_advances_once_per_block_and_releases_its_file() {
    use std::io::{Seek, Write};
    let f = Fixture::new(false).await;
    let runtime = &f.runtime;
    let lan = runtime
        .lan
        .get_or_init(|| Lan::open(f.root.path()).unwrap());
    let ip = "192.168.1.25".parse().unwrap();
    let ticket = Uuid::new_v4();
    let offer = ScoreOffer {
        source: runtime.local_info.instance_id.parse().unwrap(),
        ticket,
        origin: "https://192.168.1.16:1234".into(),
        ca: Some(lan.authority.pem.clone()),
    };
    let mut request = ScoreClaim {
        offer: offer.clone(),
        target: Uuid::new_v4(),
        claim: Uuid::new_v4(),
        offset: 0,
    };
    let mut file = tempfile::tempfile().unwrap();
    file.set_len(BLOCK).unwrap();
    file.seek(std::io::SeekFrom::End(0)).unwrap();
    file.write_all(b"last").unwrap();
    file.rewind().unwrap();
    let total = BLOCK + 4;
    lan.state.lock().unwrap().copies.sessions.insert(
        ticket,
        Session {
            id: Uuid::new_v4(),
            device: Uuid::new_v4(),
            ip,
            offer,
            document: f.doc.document_id,
            name: "Mac".into(),
            title: f.doc.title.clone(),
            started: Instant::now(),
            expires: now() + IDLE,
            receiver: Some((request.target, request.claim)),
            offset: 0,
            phase: Phase::Sending(file, total),
        },
    );
    let read = |r: &ScoreClaim| lan.claim_copy(runtime, ip, r.clone(), false);
    let first = read(&request).unwrap().unwrap();
    assert_eq!(first.total, total);
    assert_eq!(STANDARD.decode(first.data).unwrap().len(), BLOCK as usize);
    assert!(matches!(read(&request), Err(CopyError::Gone)));
    request.offset = BLOCK + 1;
    assert!(matches!(read(&request), Err(CopyError::Gone)));
    request.offset = BLOCK;
    let last = read(&request).unwrap().unwrap();
    assert_eq!(last.total, total);
    assert_eq!(STANDARD.decode(last.data).unwrap(), b"last");
    assert!(matches!(read(&request), Err(CopyError::Gone)));
    assert!(matches!(
        lan.state.lock().unwrap().copies.sessions[&ticket].phase,
        Phase::Closed
    ));
    f.finish().await;
}
