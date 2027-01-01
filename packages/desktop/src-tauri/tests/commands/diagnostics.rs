use super::*;
use std::io::Read;

#[test]
fn stopped_backend_exports_only_selected_fields_and_structured_events() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("report.zip");
    let info = environment(&ManagementSnapshot {
        home: "/private/home".into(),
        engine_root: "/private/engine".into(),
        runtime: None,
        error: Some(storage("secret")),
    });
    let records = b"{\"event\":\"desktop.start\"}\n";
    save(&path, &info, records).unwrap();
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    assert_eq!(archive.len(), 2);
    let mut data = String::new();
    archive
        .by_name("environment.json")
        .unwrap()
        .read_to_string(&mut data)
        .unwrap();
    assert!(!data.contains("private") && !data.contains("secret"));
    let parsed: Value = serde_json::from_str(&data).unwrap();
    assert_eq!(parsed["backend"]["running"], false);
    assert_eq!(parsed["backend"]["errorCode"], "storage-error");
    let mut bytes = Vec::new();
    archive
        .by_name("diagnostics.jsonl")
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    assert_eq!(bytes, records);
}

#[test]
fn inventories_list_installed_state_without_settings_or_sources() {
    let dir = tempfile::tempdir().unwrap();
    let config = Config {
        home: dir.path().into(),
        port: 0,
        engine_root: dir.path().join("engine"),
        static_dir: Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../resources")),
        docs_root: dir.path().join("docs"),
        dev_origin: None,
        listen: None,
        public_url: None,
    };
    let prefs = ossia_backend::UiPreferences {
        github_token: Some("secret-token".into()),
        ..Default::default()
    };
    preferences::save(dir.path(), &prefs).unwrap();
    let models = inventory(&config, &Installers::default()).unwrap();
    assert!(
        models
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["tool"] == "dettato" && m["installed"] == false)
    );
    let sounds = sound_inventory(&config, &crate::sounds::Manager::default()).unwrap();
    assert!(
        sounds
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["instrument"] == "piano" && s["installed"] == true)
    );
    for report in [models, sounds] {
        let text = report.to_string();
        for private in [
            "secret-token",
            "https://",
            "installedSource",
            "targetSource",
            "githubToken",
            "error",
        ] {
            assert!(!text.contains(private));
        }
    }
}
