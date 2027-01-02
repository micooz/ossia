use super::*;
use crate::common;
use uuid::Uuid;

#[tokio::test]
async fn different_local_backends_exchange_scores_with_lan_off() {
    let a = common::Fixture::new(false).await;
    let b = common::Fixture::new(false).await;
    // A long, low-redundancy source comment spans multiple compressed blocks.
    let mut draft = common::SOURCE.to_vec();
    draft.extend_from_slice(b"% ");
    for i in 0..24_000u32 {
        draft.extend_from_slice(ContentHash::of(&i.to_be_bytes()).as_str().as_bytes());
    }
    let expected = a.save(&draft);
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
        ca: None,
    };
    let mut request = ScoreClaim {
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
    let mut remote = request.clone();
    remote.offer.ca = Some("unexpected".into());
    assert!(read_score_copy(&remote).await.is_err());
    let mut blocks = 0;
    let result = loop {
        let receiver = b.runtime.clone();
        let next = request.clone();
        let result = tokio::task::spawn_blocking(move || {
            receiver.score_copy(ScoreCopyRequest::Receive { request: next })
        })
        .await
        .unwrap()
        .unwrap();
        blocks += 1;
        match result {
            ScoreCopyResult::Progress { offset, .. } => request.offset = offset,
            _ => break result,
        }
    };
    assert!(blocks > 1);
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
        expected
    );
    task.abort();
    a.finish().await;
    b.finish().await;
}
