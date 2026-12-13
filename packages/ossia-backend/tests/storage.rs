mod common;

use common::Fixture;
use ossia_backend::*;
use serde_json::json;
use std::time::Duration;

#[tokio::test(start_paused = true)]
async fn first_automatic_cleanup_waits_for_startup_and_runs_before_periodic_maintenance() {
    let f = Fixture::new(false).await;
    let staging = f.root.path().join("imports/import-abandoned");
    std::fs::create_dir_all(&staging).unwrap();
    let maintenance = tokio::spawn(f.runtime.clone().maintain_storage());
    tokio::time::sleep(Duration::from_secs(20)).await;
    assert!(staging.exists());
    tokio::time::timeout(Duration::from_secs(45), async {
        while staging.exists() {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    })
    .await
    .expect("first cleanup skipped");
    f.runtime.stop().unwrap();
    maintenance.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn startup_cleanup_retries_after_queued_work_clears() {
    let f = Fixture::new(false).await;
    let staging = f.root.path().join("imports/import-abandoned");
    std::fs::create_dir_all(&staging).unwrap();
    let job = f.check(f.doc.source_hash.clone());
    let maintenance = tokio::spawn(f.runtime.clone().maintain_storage());
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert!(staging.exists());
    f.runtime.cancel(job.job_id).unwrap();
    tokio::time::sleep(Duration::from_secs(5 * 60)).await;
    assert!(!staging.exists());
    f.runtime.stop().unwrap();
    maintenance.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn disabling_cleanup_during_startup_skips_scan_and_stop_wakes_maintenance() {
    let f = Fixture::new(false).await;
    let staging = f.root.path().join("imports/import-abandoned");
    std::fs::create_dir_all(&staging).unwrap();
    let maintenance = tokio::spawn(f.runtime.clone().maintain_storage());
    tokio::time::sleep(Duration::from_secs(5)).await;
    let mut prefs = preferences::load(f.root.path()).unwrap();
    prefs.storage_auto_cleanup = false;
    preferences::save(f.root.path(), &prefs).unwrap();
    tokio::time::sleep(Duration::from_millis(40_500)).await;
    assert!(staging.exists());
    f.runtime.stop().unwrap();
    tokio::time::timeout(Duration::from_millis(100), maintenance)
        .await
        .expect("stop must interrupt the maintenance timer")
        .unwrap();
}

#[tokio::test]
async fn storage_status_and_cleanup_are_exposed_over_ipc() {
    let f = Fixture::new(false).await;
    let status = ipc::dispatch(&f.runtime, "storage-status", json!({})).unwrap();
    assert_eq!(
        status["cacheLimitBytes"],
        json!(StorageCacheLimit::Gib1.bytes())
    );
    assert_eq!(status["jobCount"], json!(1));
    assert_eq!(status["renderCount"], json!(1));
    assert_eq!(status["idle"], json!(true));
    let report = ipc::dispatch(&f.runtime, "storage-cleanup", json!({})).unwrap();
    assert!(report["freedBytes"].is_number());
    assert_eq!(report["overLimit"], json!(false));
    f.finish().await;
}

#[tokio::test]
async fn cleanup_refuses_while_queued_work_exists() {
    let f = Fixture::new(false).await;
    f.runtime
        .check(
            CheckArgs {
                expect: None,
                reference: None,
                document_id: Some(f.doc.document_id),
                edit_id: None,
                expected_source_hash: f.doc.source_hash.clone(),
                wait_ms: Some(0),
            },
            false,
        )
        .unwrap();
    assert_eq!(
        f.runtime.storage_cleanup().unwrap_err().code,
        ErrorCode::Conflict
    );
    assert!(!f.runtime.storage_status().unwrap().idle);
    f.finish().await;
}
