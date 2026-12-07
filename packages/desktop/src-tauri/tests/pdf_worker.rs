use std::{fs, process::Command};

#[test]
fn worker_renders_a_page_and_reports_invalid_pages() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("input.pdf"),
        include_bytes!("fixtures/staff.pdf"),
    )
    .unwrap();
    let run = |page: &str| {
        Command::new(env!("CARGO_BIN_EXE_ossia-desktop"))
            .args(["__pdf_worker", page, "144"])
            .current_dir(dir.path())
            .output()
            .unwrap()
    };
    let result = run("1");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let png = fs::read(dir.path().join("output.png")).unwrap();
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    let result: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.path().join("result.json")).unwrap()).unwrap();
    assert_eq!(
        (result["width"].as_u64(), result["height"].as_u64()),
        (Some(400), Some(600))
    );
    let result = run("2");
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("out of range"));
}
