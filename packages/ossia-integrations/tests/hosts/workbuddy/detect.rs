use super::*;

#[test]
fn data_folder_must_be_one_component() {
    assert!(valid_data_folder(".workbuddy"));
    assert!(valid_data_folder(".workbuddy-ai"));
    assert!(!valid_data_folder("../escape"));
    assert!(!valid_data_folder("a/b"));
    assert!(!valid_data_folder(""));
}

#[test]
fn version_key_orders_numeric_segments() {
    assert!(version_key("22.22.2") > version_key("22.9.9"));
    assert!(version_key("22.22.2-6") > version_key("22.22.1"));
}

#[test]
fn node_executable_uses_the_newest_staged_runtime() {
    let root = tempfile::tempdir().unwrap();
    let older = root.path().join("binaries/node/versions/22.9.0/bin");
    let newer = root.path().join("binaries/node/versions/22.10.0/bin");
    fs::create_dir_all(&older).unwrap();
    fs::create_dir_all(&newer).unwrap();
    fs::write(older.join("node"), b"older").unwrap();
    fs::write(newer.join("node"), b"newer").unwrap();
    assert_eq!(node_executable(root.path()).unwrap(), newer.join("node"));
}

#[cfg(windows)]
#[test]
fn node_executable_accepts_the_windows_flat_layout() {
    let root = tempfile::tempdir().unwrap();
    let version = root.path().join("binaries/node/versions/22.22.2-6");
    fs::create_dir_all(&version).unwrap();
    fs::write(version.join("node.exe"), b"node").unwrap();
    assert_eq!(
        node_executable(root.path()).unwrap(),
        version.join("node.exe")
    );
}

#[cfg(windows)]
#[test]
fn windows_discovers_versioned_installations_and_skips_incomplete_updates() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("AppData/Local/Programs/WorkBuddy");
    fs::create_dir_all(root.join("versions/5.13.0")).unwrap();
    fs::write(root.join("WorkBuddy.exe"), []).unwrap();
    for version in ["5.9.0", "5.12.3"] {
        let app = root.join("versions").join(version);
        let cli = app.join("resources/app.asar.unpacked/cli");
        fs::create_dir_all(cli.join("bin")).unwrap();
        fs::write(app.join("WorkBuddy-app.exe"), []).unwrap();
        fs::write(cli.join("bin/codebuddy"), []).unwrap();
        fs::write(
            cli.join("product.json"),
            json!({"dataFolderName": ".workbuddy", "genieVersion": version}).to_string(),
        )
        .unwrap();
    }
    let paths = HostPaths {
        workbuddy_home: home.path().to_owned(),
        workbuddy_apps: app_candidates(home.path())
            .into_iter()
            .filter(|path| path.starts_with(&root))
            .collect(),
        ..HostPaths::detected()
    };
    let found = instances(&paths);
    assert_eq!(found.len(), 1);
    assert_eq!(
        found[0].app_executable,
        root.join("versions/5.12.3/WorkBuddy-app.exe")
    );
}

#[cfg(windows)]
#[test]
fn windows_instances_keep_independent_roots_and_prefer_the_newest_shared_app() {
    let root = tempfile::tempdir().unwrap();
    let app = |name: &str, folder: &str, version: &str| {
        let dir = root.path().join(name);
        let cli = dir.join("resources/app.asar.unpacked/cli");
        fs::create_dir_all(cli.join("bin")).unwrap();
        fs::write(dir.join(format!("{name}.exe")), []).unwrap();
        fs::write(cli.join("bin/codebuddy"), []).unwrap();
        fs::write(
            cli.join("product.json"),
            json!({
                "dataFolderName": folder, "genieVersion": version
            })
            .to_string(),
        )
        .unwrap();
        dir
    };
    let paths = HostPaths {
        workbuddy_home: root.path().join("My Home"),
        workbuddy_apps: vec![
            app("WorkBuddy", ".workbuddy", "5.9"),
            app("WorkBuddy AI", ".workbuddy", "5.10"),
            app("WorkBuddyAI", ".workbuddy-ai", "5.11"),
        ],
        ..HostPaths::detected()
    };
    let found = instances(&paths);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].app_version, "5.10");
    assert_ne!(found[0].id, found[1].id);
    let (launcher, args, env) = launcher(&found[0]).unwrap();
    assert_eq!(launcher, root.path().join("WorkBuddy AI/WorkBuddy AI.exe"));
    assert_eq!(args, [path_text(&found[0].cli)]);
    assert_eq!(env["ELECTRON_RUN_AS_NODE"], "1");
}
