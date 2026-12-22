use super::*;
use uuid::Uuid;

#[path = "../../common/mod.rs"]
mod common;

#[tokio::test]
async fn different_local_backends_exchange_scores_with_lan_off() {
    let a = common::Fixture::new(false).await;
    let b = common::Fixture::new(false).await;
    let source = a.runtime.info().instance_id.parse().unwrap();
    let listener = score_copy_listener(&a.runtime).unwrap();
    let task = tokio::spawn(serve_score_copies(a.runtime.clone(), listener));
    let endpoint = copy_endpoint(source).unwrap();
    assert!(
        call(&endpoint.to_string_lossy(), "management-scores", json!({}))
            .await
            .is_err()
    );

    let offer = ScoreOffer {
        source,
        ticket: Uuid::new_v4(),
        origin: String::new(),
    };
    let request = ScoreClaim {
        offer: offer.clone(),
        target: b.runtime.info().instance_id.parse().unwrap(),
        claim: Uuid::new_v4(),
        offset: 0,
    };
    assert!(read_score_copy(&request).await.unwrap().is_none());
    a.runtime
        .score_copy(ScoreCopyRequest::Prepare {
            offer,
            document_id: a.doc.document_id,
        })
        .unwrap();
    assert!(a.runtime.read_copy(request.clone(), true).is_err());
    let receiver = b.runtime.clone();
    let result = tokio::task::spawn_blocking(move || {
        receiver.score_copy(ScoreCopyRequest::Receive { request })
    })
    .await
    .unwrap()
    .unwrap();
    let ScoreCopyResult::Copied { document_id, title } = result else {
        panic!("copy did not finish")
    };
    assert_ne!(document_id, a.doc.document_id);
    assert_eq!(title, "synthetic (2)");
    assert_eq!(
        b.runtime
            .library
            .get_document(document_id)
            .unwrap()
            .source_hash,
        a.doc.source_hash
    );
    task.abort();
    a.finish().await;
    b.finish().await;
}
