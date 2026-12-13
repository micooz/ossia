use super::*;

#[test]
fn embedded_documents_are_selected_without_arbitrary_file_access() {
    let home = tempfile::tempdir().unwrap();
    let index = crate::guide::document(home.path(), None).unwrap();
    assert!(index.text.contains("# Ossia guide"));
    for name in [
        "mcp-cli",
        "skills",
        "editing",
        "import",
        "evidence",
        "library",
        "output",
        "operations",
    ] {
        let document =
            crate::guide::document(home.path(), Some(&format!("guide/{name}.md"))).unwrap();
        assert!(!document.text.is_empty());
        assert_eq!(document.bytes, document.text.len());
        assert_eq!(document.lines, document.text.lines().count());
    }
    for name in ["../secret", "/etc/passwd", "guide/unknown.md"] {
        assert!(crate::guide::document(home.path(), Some(name)).is_err());
    }
}

#[test]
fn guide_is_materialized_in_the_data_directory() {
    let home = tempfile::tempdir().unwrap();
    let path = crate::guide::path(home.path());
    assert!(!path.exists());

    let outcome = crate::guide::outcome(home.path()).unwrap();
    assert_eq!(outcome.path, path.to_string_lossy());
    assert_eq!(outcome.bytes, GUIDE.len());
    assert_eq!(outcome.lines, GUIDE.lines().count());
    assert_eq!(std::fs::read(&path).unwrap(), GUIDE.as_bytes());

    let docs = [
        ("mcp-cli.md", include_str!("../resources/guide/mcp-cli.md")),
        ("skills.md", include_str!("../resources/guide/skills.md")),
        ("editing.md", include_str!("../resources/guide/editing.md")),
        ("import.md", include_str!("../resources/guide/import.md")),
        (
            "evidence.md",
            include_str!("../resources/guide/evidence.md"),
        ),
        ("library.md", include_str!("../resources/guide/library.md")),
        ("output.md", include_str!("../resources/guide/output.md")),
        (
            "operations.md",
            include_str!("../resources/guide/operations.md"),
        ),
    ];
    for (name, content) in docs {
        let relative = format!("guide/{name}");
        assert!(GUIDE.contains(&format!("]({relative})")), "{relative}");
        let child = path.parent().unwrap().join(relative);
        assert_eq!(std::fs::read_to_string(&child).unwrap(), content);
        std::fs::write(child, b"stale").unwrap();
    }
    std::fs::write(&path, b"stale").unwrap();
    crate::guide::outcome(home.path()).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), GUIDE.as_bytes());
    for (name, content) in docs {
        let child = path.parent().unwrap().join("guide").join(name);
        assert_eq!(std::fs::read_to_string(child).unwrap(), content);
    }
    assert!(crate::guide::outcome(home.path()).is_ok());
}

#[test]
fn guide_reports_child_write_failure() {
    let home = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(home.path().join("docs")).unwrap();
    std::fs::write(home.path().join("docs/guide"), b"not a directory").unwrap();
    assert!(crate::guide::outcome(home.path()).is_err());
    assert!(!crate::guide::path(home.path()).exists());
}

fn all_guide_text() -> String {
    let home = tempfile::tempdir().unwrap();
    crate::guide::outcome(home.path()).unwrap();
    let mut text = GUIDE.to_owned();
    for name in [
        "mcp-cli.md",
        "skills.md",
        "editing.md",
        "import.md",
        "evidence.md",
        "library.md",
        "output.md",
        "operations.md",
    ] {
        text.push_str(&std::fs::read_to_string(home.path().join("docs/guide").join(name)).unwrap());
    }
    text
}

#[test]
fn guide_points_to_schema_lookup_and_skill_scaffolds() {
    assert!(all_guide_text().contains("ossia schema <command>"));
    assert!(all_guide_text().contains("write-source"));
    for scaffold in [
        "references/piano.ly",
        "references/single-staff.ly",
        "references/guitar-tab.ly",
        "references/jianpu.ly",
    ] {
        assert!(all_guide_text().contains(scaffold));
    }
}

#[test]
fn guide_documents_opt_in_convert_source() {
    assert!(all_guide_text().contains("includeSource: true"));
}

#[test]
fn guide_lists_import_inputs() {
    for required in [
        "`.musicxml`, `.xml`",
        "`.mxl`",
        "`.mid`, `.midi`",
        "`.jpg`, `.jpeg`",
        "`.tif`, `.tiff`",
    ] {
        assert!(all_guide_text().contains(required), "{required}");
    }
}

#[test]
fn guide_part_selection_example_keeps_bass_and_percussion_except_the_guide_track() {
    let home = tempfile::tempdir().unwrap();
    let document = crate::guide::document(home.path(), Some("guide/import.md")).unwrap();
    let example = document.text.split_once("```json\n").unwrap().1;
    let notation: MidiNotation =
        serde_json::from_str(example.split_once("```").unwrap().0).unwrap();
    notation.validate().unwrap();
    let selection = notation.part_selection.unwrap().into_filter();
    assert!(selection.includes(0, 0, Some(32)));
    assert!(selection.includes(1, GM_PERCUSSION_CHANNEL, None));
    assert!(!selection.includes(2, 1, None));
    assert!(!selection.includes(3, 0, Some(32)));
    assert!(!selection.includes(3, GM_PERCUSSION_CHANNEL, None));
}

#[test]
fn guide_documents_model_service_selection() {
    for required in [
        "ossia_model_services",
        "model-services",
        "modelService",
        "before uploading the original to a remote service",
        "omr-not-configured",
        "Do not probe the endpoint with a guessed key",
    ] {
        assert!(all_guide_text().contains(required), "{required}");
    }
}
