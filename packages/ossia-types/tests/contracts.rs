use ossia_types::*;
use serde_json::{json, Value};

#[test]
fn musicxml_converter_names_match_current_contract() {
    for (name, converter) in [
        ("ossia", MusicXmlConverter::Ossia),
        ("lilypond", MusicXmlConverter::LilyPond),
    ] {
        assert_eq!(
            serde_json::from_value::<MusicXmlConverter>(json!(name)).unwrap(),
            converter
        );
        assert_eq!(serde_json::to_value(converter).unwrap(), json!(name));
    }
    assert_eq!(MusicXmlConverter::default(), MusicXmlConverter::Ossia);
}

#[test]
fn snapshots_validate_encoding_hash_and_contract_wire_shape() {
    let examples: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/contracts/examples.json"
    ))
    .unwrap();
    let snapshot: SourceSnapshot =
        serde_json::from_value(examples["sourceSnapshot"].clone()).unwrap();
    assert_eq!(
        snapshot.bytes(),
        include_bytes!("../../../tests/fixtures/inputs/compressed-rest.ly")
    );
    assert_eq!(
        serde_json::to_value(&snapshot).unwrap(),
        examples["sourceSnapshot"]
    );
    let mut bad = examples["sourceSnapshot"].clone();
    bad["bytes"] = json!([255]);
    assert!(serde_json::from_value::<SourceSnapshot>(bad)
        .unwrap_err()
        .to_string()
        .contains("UTF-8"));
    let mut bad = examples["sourceSnapshot"].clone();
    bad["sourceHash"] = json!("0".repeat(64));
    assert!(serde_json::from_value::<SourceSnapshot>(bad).is_err());
    assert!(serde_json::from_value::<ContentHash>(json!("F".repeat(64))).is_err());
    assert!(serde_json::from_value::<DocumentId>(json!("not-a-uuid")).is_err());
    assert_eq!(
        serde_json::to_value(AppError::new(ErrorCode::StaleSelection, "reread selection")).unwrap(),
        json!({"code":"stale-selection","message":"reread selection"})
    );
}

#[test]
fn library_contract_examples_keep_ids_metadata_and_error_codes() {
    let examples: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/contracts/examples.json"
    ))
    .unwrap();
    let version: Version = serde_json::from_value(examples["version"].clone()).unwrap();
    let edit: EditSession = serde_json::from_value(examples["editSession"].clone()).unwrap();
    assert_eq!(version.document_id, edit.document_id);
    assert_eq!(serde_json::to_value(version).unwrap(), examples["version"]);
    assert_eq!(serde_json::to_value(edit).unwrap(), examples["editSession"]);
    for (code, wire) in [
        (ErrorCode::StorageError, "storage-error"),
        (ErrorCode::LibraryBusy, "library-busy"),
    ] {
        assert_eq!(serde_json::to_value(code).unwrap(), json!(wire));
    }
}

#[test]
fn runtime_examples_and_omitted_credentials_match_current_protocol() {
    let examples: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/contracts/examples.json"
    ))
    .unwrap();
    let runtime: RuntimeInfo = serde_json::from_value(examples["runtimeInfo"].clone()).unwrap();
    assert_eq!(runtime.protocol_version, PROTOCOL_VERSION);
    let _: RenderManifest = serde_json::from_value(examples["renderManifest"].clone()).unwrap();
    let _: Selection = serde_json::from_value(examples["selection"].clone()).unwrap();
    let _: DocumentContext = serde_json::from_value(examples["documentContext"].clone()).unwrap();
    for (code, wire) in [
        (ErrorCode::Unauthorized, "unauthorized"),
        (ErrorCode::Forbidden, "forbidden"),
        (ErrorCode::RuntimeUnavailable, "runtime-unavailable"),
    ] {
        assert_eq!(serde_json::to_value(code).unwrap(), json!(wire));
    }
    let response = RpcResponse {
        result: Some(json!({})),
        error: None,
    };
    assert_eq!(
        serde_json::to_value(response).unwrap(),
        json!({"result":{}})
    );
}

#[test]
fn omitted_edit_author_defaults_to_ossia() {
    let edit: EditArgs = serde_json::from_value(json!({
        "action": "begin",
        "documentId": "10000000-0000-4000-8000-000000000001",
        "baseVersionId": null,
        "expectedSourceHash": "7182e8457ad62ba44f2fa762b486525056fd0e73ff862f1fcc73dae207e84727",
        "editId": null,
        "adoptWorkspace": false
    }))
    .unwrap();
    assert_eq!(edit.author, DEFAULT_AUTHOR);
}

#[test]
fn legacy_realesrgan_preferences_keep_x2_and_drop_retired_fp16() {
    let mut input = serde_json::to_value(ossia_types::UiPreferences::default()).unwrap();
    input["realesrganEnabled"] = serde_json::json!(true);
    input["realesrganModels"] = serde_json::json!(["fp32", "fp16"]);
    let preferences: ossia_types::UiPreferences = serde_json::from_value(input).unwrap();
    assert!(preferences.realesrgan_enabled);
    assert_eq!(
        preferences.realesrgan_models,
        vec![ossia_types::RealEsrganVariant::Fp32]
    );
    let encoded = serde_json::to_value(preferences).unwrap();
    assert_eq!(encoded["realesrganModels"], serde_json::json!(["fp32"]));
}

#[test]
fn part_filters_combine_gm_identity_with_track_and_channel() {
    let filter = json!({
        "include":{"tracks":[1, 3], "channels":[0, 2], "families":["bass","reed"]},
        "exclude":{"programs":[33, 67]}
    });
    let selection: PartSelection = serde_json::from_value(filter.clone()).unwrap();
    selection.validate().unwrap();
    assert_eq!(serde_json::to_value(&selection).unwrap(), filter);
    let selection = selection.into_filter();
    assert!(selection.includes(1, 0, Some(32)));
    assert!(selection.includes(3, 2, Some(65)));
    assert!(!selection.includes(1, 0, Some(33)));
    assert!(!selection.includes(3, 2, Some(67)));
    assert!(!selection.includes(2, 0, Some(32)));
    assert!(!selection.includes(1, 1, Some(32)));
    assert!(!selection.includes(3, 2, Some(40)));
    let tonal: PartSelection = serde_json::from_value(json!({"include":{"programs":[0]}})).unwrap();
    let tonal = tonal.into_filter();
    assert!(tonal.includes(0, 0, None));
    assert!(!tonal.includes(0, 9, Some(0)));
    let percussion: PartSelection =
        serde_json::from_value(json!({"include":{"families":["percussion"]}})).unwrap();
    let shortcut: PartSelection = serde_json::from_value(json!("drums")).unwrap();
    assert_eq!(shortcut.into_filter(), percussion.into_filter());
    let exclude: PartSelection =
        serde_json::from_value(json!({"exclude":{"families":["percussion"]}})).unwrap();
    let exclude = exclude.into_filter();
    assert!(exclude.includes(0, 0, Some(114)));
    assert!(!exclude.includes(0, 9, Some(114)));
}

#[test]
fn invalid_or_unsupported_part_filters_are_rejected() {
    for selection in [
        json!({}),
        json!({"include":{}}),
        json!({"exclude":{"tracks":[]}}),
        json!({"include":{"channels":[16]}}),
        json!({"exclude":{"programs":[128]}}),
        json!({"include":{"families":["unknown"]}}),
        json!({"include":{"program":[0]}}),
    ] {
        let options = serde_json::from_value::<MidiNotation>(
            json!({"engine":"ossia","partSelection":selection}),
        );
        assert!(
            options.is_err() || options.unwrap().validate().is_err(),
            "{selection}"
        );
    }
    let options: MidiNotation = serde_json::from_value(
        json!({"engine":"duet","partSelection":{"include":{"families":["piano"]}}}),
    )
    .unwrap();
    assert!(options.validate().is_err());
}

#[test]
fn unpitched_identity_and_sample_compatibility_are_independent_of_kit_names() {
    let sound: UnpitchedSound =
        serde_json::from_value(json!({"id":"triangle-open","name":"Open Triangle"})).unwrap();
    assert_eq!(sound.name_zh, None);
    for bank in SampleInstrument::ALL {
        assert_eq!(json!(bank), bank.catalog_key());
        assert!(bank.compatible_with(*bank));
        for other in SampleInstrument::ALL {
            assert_eq!(bank.compatible_with(*other), other.compatible_with(*bank));
            if bank.is_keyed() != other.is_keyed() {
                assert!(!bank.compatible_with(*other));
            }
        }
    }
}

#[test]
fn ipc_preserves_a_successful_null_edit_result() {
    let ended: RpcResponse = serde_json::from_value(json!({"result": null})).unwrap();
    assert_eq!(ended.result, Some(Value::Null));
    let missing: RpcResponse = serde_json::from_value(json!({})).unwrap();
    assert!(missing.result.is_none());
}
