use super::*;

#[test]
fn model_details_describe_distinct_capabilities_and_licenses() {
    let home = tempfile::tempdir().unwrap();
    let detail = |id: &str| details(home.path(), id, None);
    let small = detail("muscriptor-small-fp32");
    assert_eq!(
        small["licenseUrl"],
        "https://huggingface.co/MuScriptor/muscriptor-small"
    );
    assert!(small["limitations"]
        .as_str()
        .unwrap()
        .contains("fixed velocity"));
    assert!(small["limitations"].as_str().unwrap().contains("128 MiB"));
    let piano = detail("mobimml-piano");
    assert!(piano["purpose"].as_str().unwrap().contains("sustain pedal"));
    assert!(piano["licenseNotes"].as_str().unwrap().contains("MAESTRO"));
    let dettato = detail("dettato");
    assert_eq!(dettato["availableVersion"], crate::dettato::REVISION);
    assert_eq!(
        dettato["downloadBytes"],
        crate::dettato::FILES.iter().map(|f| f.1).sum::<u64>()
    );
    assert!(dettato["limitations"].as_str().unwrap().contains("40 kHz"));
    assert!(dettato["licenseNotes"]
        .as_str()
        .unwrap()
        .contains("non-commercial"));
    let duet = detail("duet");
    assert!(duet["purpose"]
        .as_str()
        .unwrap()
        .contains("Audio can first"));
    assert!(duet["limitations"].as_str().unwrap().contains("pickup"));
    let x2 = detail("realesrgan-x2-fp32");
    let x4 = detail("realesrgan-x4-fp32");
    assert!(x2["purpose"].as_str().unwrap().contains("2x"));
    assert!(x4["purpose"].as_str().unwrap().contains("4x"));
    assert!(detail("beat-this")["licenseNotes"]
        .as_str()
        .unwrap()
        .contains("training"));
}

#[test]
fn catalog_includes_disabled_and_auxiliary_models() {
    let home = tempfile::tempdir().unwrap();
    assert!(catalog(home.path(), CatalogArgs::default())
        .unwrap()
        .is_empty());
    let entries = catalog(
        home.path(),
        CatalogArgs {
            all: true,
            ..Default::default()
        },
    )
    .unwrap();
    for id in [
        "copisteria",
        "homr",
        "beat-this",
        "dettato",
        "basic-pitch",
        "rosvot",
        "duet",
        "ossia",
        "custom",
    ] {
        let entry = entries.iter().find(|entry| entry["id"] == id).unwrap();
        assert_eq!(entry["enabled"], false, "{id}");
        assert_eq!(entry["ready"], false, "{id}");
    }
    assert!(entries
        .iter()
        .any(|entry| entry["id"] == "muscriptor-small-fp32"));
}

#[test]
fn compact_purposes_match_individual_model_details() {
    let home = tempfile::tempdir().unwrap();
    let entries = catalog(
        home.path(),
        CatalogArgs {
            all: true,
            id: None,
        },
    )
    .unwrap();
    for entry in &entries {
        let id = entry["id"].as_str().unwrap();
        assert!(entry.get("detail").is_none(), "{id}");
        let purpose = entry["purpose"].as_str().expect(id);
        assert!(!purpose.trim().is_empty(), "{id}");
        let selected = catalog(
            home.path(),
            CatalogArgs {
                id: Some(id.into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(selected[0]["detail"]["purpose"], purpose, "{id}");
        assert!(selected[0].get("purpose").is_none(), "{id}");
    }
    for (id, term) in [("basic-pitch", "polyphonic"), ("rosvot", "singing voice")] {
        let entry = entries.iter().find(|entry| entry["id"] == id).unwrap();
        assert!(entry["purpose"].as_str().unwrap().contains(term), "{id}");
    }
}

#[test]
fn default_catalog_returns_only_ready_enabled_services() {
    let home = tempfile::tempdir().unwrap();
    let mut prefs = UiPreferences {
        ossia_omr_enabled: Some(true),
        ossia_omr_provider: OssiaOmrProvider::Custom,
        ossia_omr_url: Some("https://example.com".into()),
        ossia_omr_custom_token: Some("example-token".into()),
        copisteria_enabled: true,
        ..Default::default()
    };
    crate::preferences::save(home.path(), &prefs).unwrap();
    let entries = catalog(home.path(), CatalogArgs::default()).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["id"], "custom");
    assert_eq!(entries[0]["ready"], true);
    assert_eq!(entries[0]["status"], "configured");
    assert!(entries[0]["purpose"].as_str().unwrap().contains("remote"));
    assert!(entries[0].get("detail").is_none());
    prefs.ossia_omr_custom_token = None;
    crate::preferences::save(home.path(), &prefs).unwrap();
    assert!(catalog(home.path(), CatalogArgs::default())
        .unwrap()
        .is_empty());
    let detail = catalog(
        home.path(),
        CatalogArgs {
            id: Some("custom".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(detail[0]["reason"], "configuration-invalid");
}

#[test]
fn detail_preserves_unknowns_and_reports_noncommercial_license() {
    let home = tempfile::tempdir().unwrap();
    let entries = catalog(
        home.path(),
        CatalogArgs {
            id: Some("duet".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(entries.len(), 1);
    let detail = &entries[0]["detail"];
    assert!(detail["license"].as_str().unwrap().contains("CC BY-NC"));
    assert_eq!(detail["installedVersion"], Value::Null);
    assert_eq!(detail["updateAvailable"], Value::Null);
    assert_eq!(
        detail["downloadBytes"],
        json!(crate::duet::FILES.iter().map(|f| f.1).sum::<u64>())
    );
    assert!(catalog(
        home.path(),
        CatalogArgs {
            id: Some("unknown".into()),
            ..Default::default()
        }
    )
    .is_err());
}

#[test]
fn enabled_remote_configuration_is_not_a_connectivity_test() {
    let home = tempfile::tempdir().unwrap();
    let prefs = UiPreferences {
        ossia_omr_enabled: Some(true),
        ossia_omr_provider: OssiaOmrProvider::Custom,
        ..Default::default()
    };
    crate::preferences::save(home.path(), &prefs).unwrap();
    let entries = catalog(
        home.path(),
        CatalogArgs {
            id: Some("custom".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(entries[0]["enabled"], true);
    assert_eq!(entries[0]["reason"], "configuration-invalid");
    assert_eq!(entries[0]["installed"], Value::Null);
}

#[test]
fn incomplete_installation_is_not_reported_as_ready() {
    if !crate::copisteria::supported() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let prefs = UiPreferences {
        copisteria_enabled: true,
        ..Default::default()
    };
    crate::preferences::save(home.path(), &prefs).unwrap();
    std::fs::create_dir_all(crate::copisteria::model_root(home.path())).unwrap();
    let entries = catalog(
        home.path(),
        CatalogArgs {
            id: Some("copisteria".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(entries[0]["status"], "installation-incomplete");
    assert_eq!(entries[0]["ready"], false);
    assert_eq!(entries[0]["detail"]["installedVersion"], Value::Null);
}
