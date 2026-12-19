use crate::{
    cli::{run, Args},
    path_text,
};
use clap::Parser;
use serde_json::json;
use std::fs;

#[tokio::test]
async fn manual_exports_a_working_skill_and_explicit_resource_overrides() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("library with spaces");
    let engine = root.path().join("custom engine");
    let args = Args::try_parse_from([
        "ossia",
        "--home",
        home.to_str().unwrap(),
        "--port",
        "4242",
        "--engine-root",
        engine.to_str().unwrap(),
        "integrate",
        "manual",
    ])
    .unwrap();
    let config = args.config().unwrap();
    let manual = run(args).await.unwrap().unwrap();
    assert_eq!(
        manual["args"],
        json!([
            "mcp",
            "--home",
            path_text(&config.home),
            "--port",
            "4242",
            "--engine-root",
            path_text(&engine)
        ])
    );
    assert_eq!(manual["env"], json!({}));
    assert!(ossia_integrations::launcher::cli_path(&home).is_file());
    let skill = std::path::Path::new(manual["skillPath"].as_str().unwrap());
    assert!(skill
        .parent()
        .unwrap()
        .join("references/piano.ly")
        .is_file());
    assert!(!fs::read_to_string(skill)
        .unwrap()
        .contains("{{OSSIA_CLI_GUIDE}}"));
    assert!(!home.join("integrations/managed.json").exists());
}
