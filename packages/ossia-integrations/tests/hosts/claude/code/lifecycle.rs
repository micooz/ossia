use super::*;

#[cfg(unix)]
fn unix_script(root: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let script = root.join("fake-claude");
    fs::write(
        &script,
        r#"#!/bin/sh
printf '%s\n' "$*" >> "$OSSIA_TEST_CLAUDE_LOG"
root="$CLAUDE_CONFIG_DIR"
case "$1 $2" in
  "plugin list")
    if [ -f "$root/plugin-list.json" ]; then cat "$root/plugin-list.json"; else printf '[]'; fi
    ;;
  "plugin marketplace")
    case "$3" in
      add)
        mkdir -p "$root/plugins"
        printf '{"ossia-claude":{"installLocation":"%s","source":{"source":"directory","path":"%s"}}}' "$4" "$4" > "$root/plugins/known_marketplaces.json"
        ;;
      remove)
        rm -f "$root/plugins/known_marketplaces.json" "$root/plugin-list.json" "$root/plugins/installed_plugins.json"
        ;;
    esac
    ;;
  "plugin install")
    if [ -f "$root/fail-once" ]; then
      rm "$root/fail-once"
      exit 1
    fi
    version="$OSSIA_TEST_CLAUDE_VERSION"
    cache="$root/plugins/cache/ossia-claude/ossia/$version"
    mkdir -p "$cache" "$root/plugins"
    printf '{"version":2,"plugins":{"ossia@ossia-claude":[{"scope":"user","installPath":"%s","version":"%s"}]}}' "$cache" "$version" > "$root/plugins/installed_plugins.json"
    printf '[{"id":"ossia@ossia-claude","version":"%s","scope":"user","enabled":true,"installPath":"%s"}]' "$version" "$cache" > "$root/plugin-list.json"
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
    let log = root.path().join("claude.log");
    #[cfg(windows)]
    let script = {
        let path = detected.config_root.join("Test Plugin.cmd");
        let script = include_str!("../../marketplace.cmd");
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
        ("CLAUDE_CONFIG_DIR".into(), path_text(&detected.config_root)),
        ("OSSIA_TEST_CLAUDE_LOG".into(), path_text(&log)),
    ]);
    let version = {
        let ctx = AgentContext::new(&integrator, &detected);
        plugin_files(&ctx).unwrap().0
    };
    detected
        .env
        .insert("OSSIA_TEST_CLAUDE_VERSION".into(), version.clone());
    let ctx = AgentContext::new(&integrator, &detected);
    let mut entries = ClaudeCode.install(&ctx, None, false).unwrap();
    assert!(entries.iter().any(
        |entry| Path::new(&entry.path).ends_with("marketplace/.claude-plugin/marketplace.json")
    ));
    let mut previous_record = managed_record(&ctx, entries.clone());
    let installed = ClaudeCode.status(&ctx, Some(&previous_record)).unwrap();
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
    // Fail the first activation. Compensation must restore the previous files
    // before reinstalling the previous plugin version.
    fs::write(detected.config_root.join("fail-once"), b"").unwrap();
    let retry = AgentContext::new(&changed_integrator, &detected);
    assert!(ClaudeCode.sync(&retry, &previous_record).is_err());
    let restored = ClaudeCode.status(&retry, Some(&previous_record)).unwrap();
    assert_eq!(restored.state, AgentState::Installed);
    assert_eq!(restored.path, installed.path);
    verify_owned_files(&previous_record.entries).unwrap();
    detected
        .env
        .insert("OSSIA_TEST_CLAUDE_VERSION".into(), changed_version.clone());
    let changed_ctx = AgentContext::new(&changed_integrator, &detected);
    let synced = ClaudeCode
        .sync(&changed_ctx, &previous_record)
        .unwrap()
        .expect("enabled Claude Code plugin should refresh");
    entries = synced;
    previous_record = managed_record(&changed_ctx, entries.clone());
    let installed = ClaudeCode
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
    let disabled = ClaudeCode
        .status(&changed_ctx, Some(&previous_record))
        .unwrap();
    assert_eq!(disabled.state, AgentState::Disabled);
    assert_eq!(
        disabled.message,
        Some(AgentNotice::RestartSession {
            agent: "Claude Code".into()
        })
    );

    fs::remove_file(detected.config_root.join("plugin-list.json")).unwrap();
    let missing = ClaudeCode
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
    ClaudeCode.remove(&changed_ctx, &previous_record).unwrap();
    assert!(removed.iter().all(|path| !Path::new(path).exists()));
    let log = fs::read_to_string(log).unwrap().replace('"', "");
    let add = log
        .lines()
        .find(|line| line.starts_with("plugin marketplace add "))
        .unwrap();
    assert!(!add.contains(" --name "));
    assert!(log.contains("plugin install ossia@ossia-claude --scope user"));
    assert!(log.contains("plugin uninstall ossia@ossia-claude --scope user -y"));
}

fn managed_record(ctx: &AgentContext, entries: Vec<ManagedEntry>) -> ManagedRecord {
    ManagedRecord {
        management_id: format!("ossia:{}:desktop", ctx.detected.config_root.display()),
        agent_id: format!("claude:{}", storage_key(&ctx.detected.config_root)),
        method: InstallMethod::Plugin,
        profile: "code".into(),
        template_version: TEMPLATE_VERSION,
        home: path_text(ctx.integrator.home()),
        executable: path_text(ctx.integrator.executable()),
        shared_root: path_text(ctx.integrator.shared_root()),
        updated_at: String::new(),
        entries,
    }
}

#[cfg(unix)]
#[test]
fn malformed_plugin_list_identifies_claude_code() {
    let (_tmp, integrator, mut detected) = fixture();
    detected.command = "/bin/echo".into();
    detected.command_args.clear();
    let ctx = AgentContext::new(&integrator, &detected);
    let error = ClaudeCode.status(&ctx, None).unwrap_err();
    assert!(error.message.contains("Claude Code plugin list"));
}
