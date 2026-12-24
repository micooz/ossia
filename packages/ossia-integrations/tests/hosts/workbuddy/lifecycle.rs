use super::*;

#[cfg(unix)]
fn unix_script(root: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let script = root.join("fake-workbuddy");
    fs::write(
        &script,
        r#"#!/bin/sh
printf '%s\n' "$*" >> "$OSSIA_TEST_WORKBUDDY_LOG"
root="$WORKBUDDY_CONFIG_DIR"
case "$1 $2" in
  "plugin list")
    if [ -f "$root/plugin-list.json" ]; then cat "$root/plugin-list.json"; else printf '[]'; fi
    ;;
  "plugin marketplace")
    case "$3" in
      add)
        mkdir -p "$root/plugins"
        printf '{"ossia-workbuddy":{"installLocation":"%s","source":{"source":"directory","path":"%s"}}}' "$4" "$4" > "$root/plugins/known_marketplaces.json"
        ;;
      remove)
        rm -f "$root/plugins/known_marketplaces.json" "$root/plugin-list.json" "$root/plugins/installed_plugins.json"
        ;;
    esac
    ;;
  "plugin install")
    version="$OSSIA_TEST_WORKBUDDY_VERSION"
    cache="$root/plugins/cache/ossia-workbuddy/ossia/$version"
    mkdir -p "$cache" "$root/plugins"
    printf '{"version":2,"plugins":{"ossia@ossia-workbuddy":[{"scope":"user","installPath":"%s","version":"%s"}]}}' "$cache" "$version" > "$root/plugins/installed_plugins.json"
    printf '[{"id":"ossia@ossia-workbuddy","version":"%s","scope":"user","enabled":true,"installPath":"%s"}]' "$version" "$cache" > "$root/plugin-list.json"
    ;;
  "plugin uninstall")
    rm -f "$root/plugin-list.json" "$root/plugins/installed_plugins.json"
    ;;
esac
"#,
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    script
}

#[test]
fn install_status_sync_and_remove_round_trip() {
    let (root, integrator, mut detected) = fixture();
    let log = root.path().join("workbuddy.log");
    #[cfg(windows)]
    let script = {
        let path = detected.config_root.join("Test Plugin.cmd");
        let script = include_str!("../marketplace.cmd");
        fs::write(
            &path,
            script.lines().collect::<Vec<_>>().join("\r\n") + "\r\n",
        )
        .unwrap();
        path
    };
    #[cfg(unix)]
    let script = unix_script(root.path());
    detected.command = script;
    detected.command_args.clear();
    detected.env = BTreeMap::from([
        (
            "WORKBUDDY_CONFIG_DIR".into(),
            path_text(&detected.config_root),
        ),
        (
            "CODEBUDDY_CONFIG_DIR".into(),
            path_text(&detected.config_root),
        ),
        ("OSSIA_TEST_WORKBUDDY_LOG".into(), path_text(&log)),
    ]);
    let version = {
        let ctx = AgentContext::new(&integrator, &detected);
        plugin_files(&ctx).unwrap().0
    };
    detected
        .env
        .insert("OSSIA_TEST_WORKBUDDY_VERSION".into(), version.clone());
    let ctx = AgentContext::new(&integrator, &detected);
    let adapter = WorkBuddy {
        instance: detect::AppInstance {
            id: "workbuddy:test".into(),
            app_executable: detected.executable.clone(),
            cli: detected.command.clone(),
            config_root: detected.config_root.clone(),
            app_version: detected.version.clone(),
        },
    };
    let mut entries = adapter.install(&ctx, None, false).unwrap();
    assert!(entries
        .iter()
        .any(|entry| Path::new(&entry.path)
            .ends_with("marketplace/.codebuddy-plugin/marketplace.json")));
    let mut previous_record = managed_record(&ctx, entries.clone());
    let installed = adapter.status(&ctx, Some(&previous_record)).unwrap();
    assert_eq!(installed.state, AgentState::Installed);
    assert!(installed.enabled);

    let changed_integrator = Integrator::with_paths(
        integrator.home(),
        integrator.executable(),
        integrator.paths().clone(),
        DEFAULT_BACKEND_PORT + 1,
    )
    .unwrap()
    .with_shared_root(integrator.shared_root())
    .unwrap();
    let changed_version = {
        let changed_ctx = AgentContext::new(&changed_integrator, &detected);
        plugin_files(&changed_ctx).unwrap().0
    };
    assert_ne!(changed_version, version);
    detected.env.insert(
        "OSSIA_TEST_WORKBUDDY_VERSION".into(),
        changed_version.clone(),
    );
    let changed_ctx = AgentContext::new(&changed_integrator, &detected);
    let synced = adapter
        .sync(&changed_ctx, &previous_record)
        .unwrap()
        .expect("enabled WorkBuddy plugin should refresh");
    entries = synced;
    previous_record = managed_record(&changed_ctx, entries.clone());
    let installed = adapter
        .status(&changed_ctx, Some(&previous_record))
        .unwrap();
    assert_eq!(installed.state, AgentState::Installed);
    let cache_path = installed.path.clone().unwrap();

    fs::write(
        detected.config_root.join("plugin-list.json"),
        serde_json::to_vec(&json!([
            {
                "id": PLUGIN_ID,
                "version": changed_version,
                "scope": "user",
                "enabled": false,
                "installPath": cache_path.clone()
            }
        ]))
        .unwrap(),
    )
    .unwrap();
    let disabled = adapter
        .status(&changed_ctx, Some(&previous_record))
        .unwrap();
    assert_eq!(disabled.state, AgentState::Disabled);
    assert_eq!(disabled.message, Some(AgentNotice::WorkbuddyPluginDisabled));

    fs::remove_file(detected.config_root.join("plugin-list.json")).unwrap();
    let missing = adapter
        .status(&changed_ctx, Some(&previous_record))
        .unwrap();
    assert_eq!(missing.state, AgentState::Broken);
    fs::write(
        detected.config_root.join("plugin-list.json"),
        serde_json::to_vec(&json!([
            {
                "id": PLUGIN_ID,
                "version": changed_version,
                "scope": "user",
                "enabled": true,
                "installPath": cache_path
            }
        ]))
        .unwrap(),
    )
    .unwrap();

    let removed = entries
        .iter()
        .map(|entry| entry.path.clone())
        .collect::<Vec<_>>();
    adapter.remove(&changed_ctx, &previous_record).unwrap();
    assert!(removed.iter().all(|path| !Path::new(path).exists()));
    let log = fs::read_to_string(log).unwrap().replace('"', "");
    let add = log
        .lines()
        .find(|line| line.starts_with("plugin marketplace add "))
        .unwrap();
    assert!(add.ends_with(" --name ossia-workbuddy"));
    assert!(log.contains("plugin install ossia@ossia-workbuddy --scope user"));
    assert!(log.contains("plugin uninstall ossia@ossia-workbuddy --scope user -y"));
}

fn managed_record(ctx: &AgentContext, entries: Vec<ManagedEntry>) -> ManagedRecord {
    ManagedRecord {
        management_id: format!("ossia:{}:desktop", ctx.detected.config_root.display()),
        agent_id: format!("workbuddy:{}", storage_key(&ctx.detected.config_root)),
        method: InstallMethod::Plugin,
        profile: "desktop".into(),
        template_version: TEMPLATE_VERSION,
        home: path_text(ctx.integrator.home()),
        executable: path_text(ctx.integrator.executable()),
        shared_root: path_text(ctx.integrator.shared_root()),
        updated_at: String::new(),
        entries,
    }
}
