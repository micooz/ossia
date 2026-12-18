use super::*;
use std::fs;

#[test]
fn prefers_existing_location_and_preserves_comments_and_unrelated_entries() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let json = root.join("opencode.json");
    fs::write(
        &json,
        r#"{"mcp":{"ossia":{"type":"local","command":["a"]}}}"#,
    )
    .unwrap();
    fs::write(root.join("opencode.jsonc"), "// other\n{}").unwrap();
    let config = Config::read(root, true).unwrap();
    assert_eq!(config.server.index, 0);
    assert_eq!(config.server.key, V1);
    let hash = config.docs[0].hash(V1).unwrap();
    fs::write(
        &json,
        r#"{
  // user settings
  "theme": "light",
  "mcp": {
    "other": { "type": "local", "command": ["b"], }, // keep
    "ossia": {"command":["a"],"type":"local"},
  },
}"#,
    )
    .unwrap();
    let [mut doc, _] = Config::read(root, true).unwrap().docs;
    assert_eq!(doc.hash(V1).unwrap(), hash);
    doc.edit(V1, None).unwrap();
    let after = String::from_utf8(doc.finish().unwrap().after.unwrap()).unwrap();
    assert!(
        after.contains("// user settings") && after.contains("// keep"),
        "{after}"
    );
    assert!(after.contains(r#""other": { "type": "local", "command": ["b"], }"#));
    assert!(!after.contains("ossia"));
}

#[test]
fn rejects_malformed_or_duplicate_targets_even_across_files() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for input in [
        "[1]",
        "{",
        "{bad: true}",
        r#"{"mcp":1}"#,
        r#"{"mcp":{"servers":false}}"#,
        r#"{"command":[]}"#,
        r#"{"mcp":{},"mcp":{}}"#,
        r#"{"mcp":{"ossia":{},"ossia":{}}}"#,
        r#"{"mcp":{"ossia":{},"servers":{"ossia":{}}}}"#,
    ] {
        fs::write(root.join("opencode.json"), input).unwrap();
        assert!(Config::read(root, false).is_err(), "{input}");
    }
    for ext in ["json", "jsonc"] {
        fs::write(
            root.join(format!("opencode.{ext}")),
            r#"{"mcp":{"ossia":{}}}"#,
        )
        .unwrap();
    }
    assert!(Config::read(root, false).is_err());
}
