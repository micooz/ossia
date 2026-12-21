#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
#[test]
fn audio_worker_reaches_muscriptor_before_cli_parsing() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_ossia-desktop"))
        .args(["__audio_worker", "muscriptor"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("usage: audio worker muscriptor"),
        "{stderr}"
    );
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
#[test]
fn audio_worker_reaches_dettato_before_cli_parsing() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_ossia-desktop"))
        .args(["__audio_worker", "dettato"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("usage: dettato"), "{stderr}");
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
#[test]
fn audio_worker_reaches_scnet_before_cli_parsing() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_ossia-desktop"))
        .args(["__audio_worker", "scnet"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("usage: audio worker scnet"), "{stderr}");
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
#[test]
fn audio_worker_reaches_transkun_before_cli_parsing() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_ossia-desktop"))
        .args(["__audio_worker", "transkun"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("usage: audio worker transkun"), "{stderr}");
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
#[test]
fn audio_worker_reaches_basic_pitch_before_cli_parsing() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_ossia-desktop"))
        .args(["__audio_worker", "basic-pitch"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("usage: audio worker basic-pitch"),
        "{stderr}"
    );
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
#[test]
fn audio_worker_reaches_rosvot_before_cli_parsing() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_ossia-desktop"))
        .args(["__audio_worker", "rosvot"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("usage: audio worker rosvot"), "{stderr}");
}
