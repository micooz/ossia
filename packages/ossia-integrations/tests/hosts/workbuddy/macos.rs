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

#[test]
fn distinct_roots_share_only_the_display_group() {
    let (root, mut integrator, _) = fixture();
    let paths = &mut integrator.paths;
    paths.workbuddy_apps = vec![
        fake_app(root.path(), "WorkBuddy.app", "5.10.0", ".workbuddy"),
        fake_app(root.path(), "WorkBuddyAI.app", "5.11.3", ".workbuddy-ai"),
    ];
    let apps = instances(paths);
    assert_eq!(apps.len(), 2);
    let adapters: Vec<&dyn AgentAdapter> =
        apps.iter().map(|app| app as &dyn AgentAdapter).collect();
    let loaded = record::load(&integrator.home).unwrap();
    let snapshot =
        integrator.inspect_agents(&command::AgentEnvironment::new(), &loaded, &adapters, false);
    assert_eq!(snapshot.len(), 2);
    for (agent, app) in snapshot.iter().zip(&apps) {
        assert_eq!(agent.instance_group.as_deref(), Some("workbuddy"));
        assert_eq!(agent.config_root, path_text(&app.instance.config_root));
        assert!(agent.error.is_some());
        assert!(!app.client_policy().auto_connect());
    }
    assert_ne!(snapshot[0].id, snapshot[1].id);
    assert_ne!(snapshot[0].config_root, snapshot[1].config_root);
    integrator.paths.workbuddy_apps.reverse();
    assert_eq!(instances(&integrator.paths)[0].id(), snapshot[0].id);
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
