#![cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]

use std::{path::PathBuf, process::Command};

#[test]
fn interrupted_pdf_worker_keeps_raster_pages_in_the_parent_job() {
    use std::{
        fs,
        time::{Duration, Instant},
    };
    let parent = tempfile::tempdir().unwrap();
    let job = tempfile::tempdir_in(parent.path()).unwrap();
    let job_path = job.path().to_owned();
    let pdf = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/staff.pdf");
    let mut child = Command::new(env!("CARGO_BIN_EXE_ossia-desktop"))
        .arg("__copisteria_worker")
        .arg(parent.path().join("missing-models"))
        .arg(job.path().join("result.xml"))
        .arg(pdf)
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let found = fs::read_dir(job.path()).unwrap().any(|entry| {
            entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("ossia-copisteria-")
        });
        if found {
            break;
        }
        assert!(
            child.try_wait().unwrap().is_none(),
            "worker exited before creating its scratch directory"
        );
        assert!(
            Instant::now() < deadline,
            "worker did not create its scratch directory"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    child.kill().unwrap();
    child.wait().unwrap();
    drop(job);
    assert!(!job_path.exists());
}

#[test]
fn worker_rejects_incomplete_arguments() {
    let output = Command::new(env!("CARGO_BIN_EXE_ossia-desktop"))
        .arg("__copisteria_worker")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("invalid Copisteria worker arguments"));
}

#[test]
#[ignore = "requires the pinned ONNX models and a generated score image"]
fn worker_writes_a_score_from_a_raster_page() {
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").unwrap());
    let page = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_INK_PNG").unwrap());
    let directory = tempfile::tempdir().unwrap();
    let xml = directory.path().join("score.musicxml");
    let output = Command::new(env!("CARGO_BIN_EXE_ossia-desktop"))
        .arg("__copisteria_worker")
        .arg(models)
        .arg(&xml)
        .arg(page)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let score = std::fs::read_to_string(xml).unwrap();
    assert!(score.contains("<score-partwise version=\"4.0\">"));
    assert!(score.matches("<note>").count() >= 70);
}

#[test]
#[ignore = "requires the pinned ONNX models and a two-page score PDF"]
fn worker_recognizes_every_pdf_page() {
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").unwrap());
    let pdf = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_INK_PDF").unwrap());
    let directory = tempfile::tempdir().unwrap();
    let xml = directory.path().join("score.musicxml");
    let output = Command::new(env!("CARGO_BIN_EXE_ossia-desktop"))
        .arg("__copisteria_worker")
        .arg(models)
        .arg(&xml)
        .arg(pdf)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let score = std::fs::read_to_string(xml).unwrap();
    assert!(score.matches("<note>").count() >= 140);
}
