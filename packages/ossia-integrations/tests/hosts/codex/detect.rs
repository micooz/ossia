use super::*;

#[test]
fn finds_cli_in_registered_msix_package() {
    let root = tempfile::tempdir().unwrap();
    let package = root.path().join("OpenAI.Codex_26.1.0.0_x64__2p2nqsd0c76g0");
    let cli = package.join("app/resources/codex.exe");
    std::fs::create_dir_all(cli.parent().unwrap()).unwrap();
    std::fs::write(&cli, b"test").unwrap();

    let paths = msix_candidates([root.path().join("missing"), package]);
    assert_eq!(paths[1], cli);
}

#[cfg(windows)]
#[path = "detect_windows.rs"]
mod windows;
