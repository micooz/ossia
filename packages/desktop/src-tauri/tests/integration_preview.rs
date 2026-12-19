use std::process::Command;

#[test]
fn failed_preview_never_creates_a_launcher_logs_or_ownership_records() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("empty library");
    let result = Command::new(env!("CARGO_BIN_EXE_ossia-desktop"))
        .arg("--home")
        .arg(&home)
        .args(["integrate", "install", "unknown", "--dry-run"])
        .output()
        .unwrap();
    assert!(!result.status.success());
    let json: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(json["error"]["code"], "invalid-request");
    assert!(!home.exists());
}
