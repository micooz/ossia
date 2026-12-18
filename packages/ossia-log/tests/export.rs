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

#[test]
fn recent_files_can_contain_out_of_window_events_and_mistyped_fields() {
    let home = tempfile::tempdir().unwrap();
    let dir = ensure_directory(home.path()).unwrap();
    let now = chrono::Utc::now();
    let today = now.date_naive();
    let lines = [-7, -6, 0, 1].map(|days| {
        json!({
            "event":"job.finished",
            "timestamp":(now + chrono::Duration::days(days)).to_rfc3339(),
            "sessionId":uuid::Uuid::new_v4(),
            "durationMs":"private-data",
            "success":"private-data",
            "count":7,
            "documentId":42,
            "day":days
        })
        .to_string()
    });
    fs::write(
        dir.join(format!("ossia-{today}.0000.jsonl")),
        lines.join("\n"),
    )
    .unwrap();
    let data = recent_records(home.path()).unwrap();
    let records: Vec<Value> = serde_json::Deserializer::from_slice(&data)
        .into_iter()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(records.len(), 2);
    for record in records {
        assert_eq!(record["count"], 7);
        for name in ["documentId", "durationMs", "success", "day"] {
            assert!(record.get(name).is_none(), "{name}");
        }
    }
}
