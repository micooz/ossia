use super::*;

#[test]
fn duplicate_config_roots_select_the_newer_app() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("home");
    let older = fake_app(root.path(), "WorkBuddy.app", "5.10.0", ".workbuddy");
    let newer = fake_app(root.path(), "WorkBuddyAI.app", "5.11.3", ".workbuddy");
    let paths = HostPaths {
        codex_home: root.path().join("codex"),
        dsh_home: root.path().join("dsh"),
        workbuddy_home: home.clone(),
        workbuddy_apps: vec![older, newer],
        claude_bin: None,
        codex_bin: None,
        dsh_bin: None,
        launch_env: BTreeMap::new(),
    };
    let instances = instances(&paths);
    assert_eq!(instances.len(), 1);
    assert_eq!(instances[0].instance.app_version, "5.11.3");
    assert_eq!(instances[0].instance.config_root, home.join(".workbuddy"));
}

fn fake_app(root: &Path, name: &str, version: &str, data_folder: &str) -> PathBuf {
    let app = root.join(name);
    let cli = app.join("Contents/Resources/app.asar.unpacked/cli");
    fs::create_dir_all(cli.join("bin")).unwrap();
    fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    fs::write(app.join("Contents/MacOS/Electron"), b"app").unwrap();
    fs::write(cli.join("bin/codebuddy"), b"cli").unwrap();
    fs::write(
        cli.join("product.json"),
        serde_json::to_vec(&json!({
            "applicationName": "WorkBuddy",
            "dataFolderName": data_folder,
            "genieVersion": version
        }))
        .unwrap(),
    )
    .unwrap();
    app
}
