use crate::common::Fixture;
use ossia_backend::*;
use reqwest::{Client, StatusCode};
use serde_json::{Value, json};
use uuid::Uuid;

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

#[tokio::test]
async fn local_copy_does_not_accept_legacy_relay_or_cross_origin_reads() {
    let a = Fixture::new(false).await;
    let (src, task) = serve(&a).await;
    let origin = "http://127.0.0.1:3211";
    let remote = "http://192.168.0.18:3212";
    let source = a.runtime.info().instance_id;
    let offer = json!({"source":source,"ticket":Uuid::new_v4(),"origin":origin});
    let prepare = json!({"kind":"prepare","offer":offer,"documentId":a.doc.document_id});
    let request = json!({"offer":offer,"target":source,"claim":Uuid::new_v4(),"offset":0});
    let refusal = post(
        &src,
        false,
        origin,
        json!({"kind":"receive","request":request}),
        StatusCode::BAD_REQUEST,
    )
    .await;
    assert_eq!(refusal["error"]["message"], "score-copy-self");
    post(&src, false, remote, prepare.clone(), StatusCode::FORBIDDEN).await;
    post(&src, false, origin, prepare, StatusCode::OK).await;
    post(&src, true, remote, request.clone(), StatusCode::FORBIDDEN).await;
    post(&src, true, origin, request.clone(), StatusCode::NOT_FOUND).await;
    post(
        &src,
        false,
        origin,
        json!({"kind":"append","request":request,"chunk":{"data":"","total":0}}),
        StatusCode::BAD_REQUEST,
    )
    .await;
    task.abort();
    a.finish().await;
}
