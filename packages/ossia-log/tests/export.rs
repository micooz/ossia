use super::*;
use serde_json::json;
use std::fs;

#[test]
fn export_ignores_old_raw_malformed_and_linked_files() {
    let home = tempfile::tempdir().unwrap();
    let directory = ensure_directory(home.path()).unwrap();
    let now = chrono::Utc::now();
    let today = now.date_naive();
    let old = today - chrono::Duration::days(7);
    let mut record = json!({"timestamp":now.to_rfc3339(),"sessionId":uuid::Uuid::new_v4(),
        "event":"job.finished","jobId":uuid::Uuid::new_v4(),"status":200,
        "message":"secret","operation":"/private/score.ly","model":{"secret":"secret"},
        "warningKinds":{"slur":2}});
    fs::write(
        directory.join(format!("ossia-{today}.0000.jsonl")),
        format!("raw secret\n{record}\n{{"),
    )
    .unwrap();
    record["event"] = json!("not.for.export");
    let path = directory.join("relaunch.log");
    fs::write(&path, record.to_string()).unwrap();
    fs::write(
        directory.join(format!("ossia-{old}.0000.jsonl")),
        record.to_string(),
    )
    .unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(path, directory.join(format!("ossia-{today}.0001.jsonl"))).unwrap();
    let result = recent_records(home.path()).unwrap();
    let event: Value = serde_json::from_slice(&result).unwrap();
    assert_eq!(event["event"], "job.finished");
    assert_eq!(event["status"], 200);
    assert_eq!(event["jobId"], record["jobId"]);
    assert_eq!(event["warningKinds"]["slur"], 2);
    for field in ["message", "operation", "model"] {
        assert!(event.get(field).is_none());
    }
}
