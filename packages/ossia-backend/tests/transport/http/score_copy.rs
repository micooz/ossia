use crate::common::Fixture;
use ossia_backend::*;
use reqwest::{Client, StatusCode};
use serde_json::{json, Value};
use uuid::Uuid;

fn allow(f: &Fixture, enabled: bool) {
    let mut prefs = preferences::load(f.root.path()).unwrap();
    prefs.allow_lan_score_copy = enabled;
    preferences::save(f.root.path(), &prefs).unwrap();
}

async fn serve(f: &Fixture) -> (String, tokio::task::JoinHandle<()>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let api = http::router(f.runtime.clone(), None, None);
    (
        url,
        tokio::spawn(async move { axum::serve(listener, api).await.unwrap() }),
    )
}

async fn post(url: &str, read: bool, origin: &str, data: Value, expected: StatusCode) -> Value {
    let path = if read {
        "score-copy/read"
    } else {
        "score-copy"
    };
    let response = Client::new()
        .post(format!("{url}/api/v1/library/{path}"))
        .header("Host", "127.0.0.1:3211")
        .header("Origin", origin)
        .json(&data)
        .send()
        .await
        .unwrap();
    let status = response.status();
    let body: Value = response.json().await.unwrap();
    assert_eq!(
        status,
        expected,
        "{}",
        body.to_string().chars().take(250).collect::<String>()
    );
    body
}

// Fixtures deliberately have HTTP listeners and no local copy sockets, like
// distinct machines. The remote library page reads the source in bounded blocks.
#[tokio::test]
async fn score_copy_requires_both_permissions_and_rejects_self_replay_and_bad_origins() {
    let a = Fixture::new(false).await;
    let b = Fixture::new(false).await;
    let (src, sa) = serve(&a).await;
    let (dst, sb) = serve(&b).await;
    let origin = "http://127.0.0.1:3211";
    let remote = "http://192.168.0.18:3212";
    let original = std::path::Path::new(&a.doc.source_path)
        .parent()
        .unwrap()
        .join("original/input.ly");
    let bytes = vec![b'a'; 1100000];
    std::fs::write(original, &bytes).unwrap();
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
    a.runtime
        .selection(Selection {
            document_id: a.doc.document_id,
            source_hash: a.doc.source_hash.clone(),
            targets: vec![],
            annotations: vec![annotation.clone()],
        })
        .unwrap();
    let source = a.runtime.info().instance_id;
    let target = b.runtime.info().instance_id;
    let offer = json!({"source":source,"ticket":Uuid::new_v4(),"origin":origin});
    let prepare = json!({"kind":"prepare","offer":offer,"documentId":a.doc.document_id});
    let mut request = json!({"offer":offer,"target":target,"claim":Uuid::new_v4(),"offset":0});
    let receive = json!({"kind":"receive","request":request});
    let mut same = request.clone();
    same["target"] = json!(source);
    let refusal = post(
        &src,
        false,
        origin,
        json!({"kind":"receive","request":same}),
        StatusCode::BAD_REQUEST,
    )
    .await;
    assert_eq!(refusal["error"]["message"], "score-copy-self");
    post(&src, false, remote, prepare.clone(), StatusCode::FORBIDDEN).await;
    post(&dst, false, origin, receive.clone(), StatusCode::FORBIDDEN).await;
    allow(&b, true);
    post(&src, true, remote, request.clone(), StatusCode::FORBIDDEN).await;
    allow(&a, true);
    post(&src, false, origin, prepare, StatusCode::OK).await;
    post(
        &src,
        true,
        "https://example.org",
        request.clone(),
        StatusCode::FORBIDDEN,
    )
    .await;
    assert_eq!(
        post(&dst, false, origin, receive.clone(), StatusCode::OK).await["kind"],
        "relay"
    );
    let mut count = 0;
    let copy = loop {
        let chunk = post(&src, true, remote, request.clone(), StatusCode::OK).await;
        assert!(chunk["data"].as_str().unwrap().len() < 1024 * 1024);
        count += 1;
        post(&src, true, remote, request.clone(), StatusCode::CONFLICT).await;
        let result = post(
            &dst,
            false,
            origin,
            json!({"kind":"append","request":request,"chunk":chunk}),
            StatusCode::OK,
        )
        .await;
        if result["kind"] == "copied" {
            break result;
        }
        assert_eq!(result["kind"], "progress");
        assert_eq!(
            b.runtime
                .library
                .management_score_page(false, 10, 0)
                .unwrap()
                .total,
            1
        );
        request["offset"] = result["offset"].clone();
    };
    assert_eq!(count, 3);
    assert_eq!(copy["title"], "synthetic (2)");
    let id: DocumentId = serde_json::from_value(copy["documentId"].clone()).unwrap();
    let context = b.runtime.context(id).unwrap();
    assert_eq!(context.selection.unwrap().annotations, vec![annotation]);
    assert_eq!(context.annotation_regions.len(), 1);
    assert_eq!(
        std::fs::read(
            std::path::Path::new(&context.document.source_path)
                .parent()
                .unwrap()
                .join("original/input.ly")
        )
        .unwrap(),
        bytes
    );
    assert_eq!(
        post(&dst, false, origin, receive, StatusCode::OK).await,
        copy
    );
    assert_eq!(
        b.runtime
            .library
            .management_score_page(false, 10, 0)
            .unwrap()
            .total,
        2
    );
    sa.abort();
    sb.abort();
    a.finish().await;
    b.finish().await;
}

#[tokio::test]
async fn disabling_copy_mid_transfer_or_cancelling_prevents_publication() {
    let a = Fixture::new(false).await;
    let b = Fixture::new(false).await;
    let (src, sa) = serve(&a).await;
    let (dst, sb) = serve(&b).await;
    let origin = "http://127.0.0.1:3211";
    for action in ["cancel", "disable", "source-disable"] {
        allow(&a, true);
        allow(&b, true);
        let ticket = Uuid::new_v4();
        let offer = json!({"source":a.runtime.info().instance_id,"ticket":ticket,"origin":origin});
        let req = json!({"offer":offer,"target":b.runtime.info().instance_id,"claim":Uuid::new_v4(),"offset":0});
        post(
            &src,
            false,
            origin,
            json!({"kind":"prepare","offer":offer,"documentId":a.doc.document_id}),
            StatusCode::OK,
        )
        .await;
        post(
            &dst,
            false,
            origin,
            json!({"kind":"receive","request":req}),
            StatusCode::OK,
        )
        .await;
        if action == "source-disable" {
            allow(&a, false);
            post(&src, true, origin, req, StatusCode::FORBIDDEN).await;
            continue;
        }
        let chunk = post(&src, true, origin, req.clone(), StatusCode::OK).await;
        let status = if action == "cancel" {
            post(
                &dst,
                false,
                origin,
                json!({"kind":"cancel","ticket":ticket}),
                StatusCode::OK,
            )
            .await;
            StatusCode::CONFLICT
        } else {
            allow(&b, false);
            StatusCode::FORBIDDEN
        };
        post(
            &dst,
            false,
            origin,
            json!({"kind":"append","request":req,"chunk":chunk}),
            status,
        )
        .await;
    }
    assert_eq!(
        b.runtime
            .library
            .management_score_page(false, 10, 0)
            .unwrap()
            .total,
        1
    );
    sa.abort();
    sb.abort();
    a.finish().await;
    b.finish().await;
}
