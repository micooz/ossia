use super::*;
use crate::common::Fixture;
use crate::runtime::lan::{
    Lan,
    transport::{Peer, WebListener},
};

async fn receive(runtime: &Arc<Runtime>, request: &ScoreClaim) -> Result<ScoreCopyResult> {
    let runtime = runtime.clone();
    let request = request.clone();
    tokio::task::spawn_blocking(move || runtime.score_copy(ScoreCopyRequest::Receive { request }))
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "set OSSIA_TEST_COPY_IP to a local private IPv4 interface for a temporary TLS listener"]
async fn pinned_copy_restores_versions_and_annotations_after_owner_approval() {
    let ip: std::net::Ipv4Addr = std::env::var("OSSIA_TEST_COPY_IP")
        .unwrap()
        .parse()
        .unwrap();
    assert!(ip.is_private());
    let a = Fixture::new(false).await;
    let b = Fixture::new(false).await;
    let document = a.doc.document_id;
    let source = &a.runtime;
    let target = &b.runtime;
    let first = a.doc.head_version_id.unwrap();
    source
        .library
        .restore(
            a.engine.as_ref(),
            ossia_library::RestoreRequest {
                target_version_id: first,
                base_version_id: Some(first),
                expected_source_hash: &a.doc.source_hash,
                discard_current_edit: false,
                author: "test",
                summary: "second revision",
            },
            &RunContext::default(),
        )
        .unwrap();
    let annotation = SelectionAnnotation {
        id: "note".into(),
        text: "softer".into(),
        boxes: vec![],
        targets: vec![SelectionTarget::Measure {
            locator: Locator {
                staff_index: 0,
                measure_start: 1,
                measure_end: 1,
                voice: None,
            },
        }],
    };
    source
        .selection(Selection {
            document_id: document,
            source_hash: a.doc.source_hash.clone(),
            targets: vec![],
            annotations: vec![annotation.clone()],
        })
        .unwrap();

    let lan = source.lan.get_or_init(|| Lan::open(a.root.path()).unwrap());
    let listener = tokio::net::TcpListener::bind((ip, 0)).await.unwrap();
    let socket = listener.local_addr().unwrap();
    let origin = format!("https://{socket}");
    source.update_web_access(WebAccess {
        base_url: format!("http://{socket}"),
        allowed_hosts: vec![ip.to_string()],
    });
    let service = crate::http::router(source.clone(), None, None)
        .into_make_service_with_connect_info::<Peer>();
    let listener = WebListener::new(listener, source.clone());
    let server = tokio::spawn(async move { axum::serve(listener, service).await.unwrap() });
    let decide = |action: &str, value: Value| {
        lan.manage(Some(
            decode(json!({"action":action,"value":value})).unwrap(),
        ))
        .unwrap()
    };
    let id = Uuid::new_v4();
    lan.start(id, "Test browser", true, None).unwrap();
    decide("approve", json!(id));
    let cookie = lan.poll(id, true, false).unwrap().1.unwrap();
    let client = reqwest::Client::builder()
        .no_proxy()
        .tls_certs_only([reqwest::Certificate::from_pem(lan.authority.pem.as_bytes()).unwrap()])
        .build()
        .unwrap();
    let mut request = ScoreClaim {
        offer: ScoreOffer {
            source: source.info().instance_id.parse().unwrap(),
            ticket: Uuid::new_v4(),
            origin: origin.clone(),
            ca: Some(lan.authority.pem.clone()),
        },
        target: target.info().instance_id.parse().unwrap(),
        claim: Uuid::new_v4(),
        offset: 0,
    };
    let prepare = |request: &ScoreClaim| {
        client
            .post(format!("{origin}/api/v1/library/copy-once/prepare"))
            .header("Origin", &origin)
            .header("Cookie", format!("__Host-ossia={cookie}"))
            .json(&json!({"offer":request.offer,"documentId":document}))
            .send()
    };
    let mut wrong = request.clone();
    wrong.offer.ca = Some(Lan::open(b.root.path()).unwrap().authority.pem);
    assert!(
        matches!(receive(target,&wrong).await,Err(e) if e.code == ErrorCode::RuntimeUnavailable)
    );
    request.offer.ticket = Uuid::new_v4();
    assert!(matches!(
        receive(target, &request).await.unwrap(),
        ScoreCopyResult::Waiting
    ));
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(matches!(receive(target,&request).await,Err(e) if e.message == "score-copy-expired"));
    for action in ["source closed", "cancel", "denyCopy", "approveCopy"] {
        request.offer.ticket = Uuid::new_v4();
        assert!(matches!(
            receive(target, &request).await.unwrap(),
            ScoreCopyResult::Waiting
        ));
        assert_eq!(prepare(&request).await.unwrap().status(), 200);
        assert!(matches!(
            receive(target, &request).await.unwrap(),
            ScoreCopyResult::Waiting
        ));
        let pending = lan.manage(None).unwrap()["copies"][0]["id"].clone();
        assert!(pending.is_string());
        let mut changed = request.clone();
        changed.offer.origin.push('/');
        assert!(matches!(receive(target,&changed).await,Err(e) if e.message=="score-copy-expired"));
        if action == "source closed" {
            let status = client
                .post(format!("{origin}/api/v1/library/copy-once/cancel"))
                .json(&request)
                .send()
                .await
                .unwrap()
                .status();
            assert_eq!(status, 200);
            assert!(
                matches!(receive(target,&request).await,Err(e) if e.message=="score-copy-expired")
            );
        } else if action == "cancel" {
            target
                .score_copy(ScoreCopyRequest::Cancel {
                    ticket: request.offer.ticket,
                })
                .unwrap();
            tokio::time::timeout(Duration::from_secs(4), async {
                while lan.manage(None).unwrap()["copies"] != json!([]) {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            })
            .await
            .unwrap();
        } else {
            decide(action, pending);
            if action == "denyCopy" {
                assert!(
                    matches!(receive(target,&request).await,Err(e) if e.message=="score-copy-denied")
                );
            }
        }
    }
    let result = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            match receive(target, &request).await.unwrap() {
                ScoreCopyResult::Waiting => tokio::time::sleep(Duration::from_millis(15)).await,
                ScoreCopyResult::Progress { offset, .. } => request.offset = offset,
                ScoreCopyResult::Copied { document_id, .. } => break document_id,
                _ => panic!("unexpected receiver result"),
            }
        }
    })
    .await
    .unwrap();
    assert_ne!(result, document);
    let context = target.context(result).unwrap();
    assert_eq!(context.selection.unwrap().annotations, vec![annotation]);
    assert_eq!(context.annotation_regions.len(), 1);
    let versions = target.library.history(result).unwrap();
    assert_eq!(versions.len(), 2);
    assert!(versions.iter().any(|v| v.summary == "second revision"));
    assert!(versions.iter().all(|v| v.source_hash == a.doc.source_hash));
    assert!(
        matches!(receive(target,&request).await.unwrap(),ScoreCopyResult::Copied {document_id,..} if document_id == result)
    );
    server.abort();
    a.finish().await;
    b.finish().await;
}
