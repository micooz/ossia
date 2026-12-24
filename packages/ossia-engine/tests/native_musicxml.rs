use ossia_engine::{DocumentId, Engine, ErrorCode, InputFormat, RunContext, SourceSnapshot};
use roxmltree::{Document, Node};
use std::{path::PathBuf, time::Duration};

#[path = "native_musicxml/checks.rs"]
mod checks;
#[path = "native_musicxml/community.rs"]
mod community;
#[path = "native_musicxml/drums.rs"]
mod drums;
#[path = "native_musicxml/exports.rs"]
mod exports;
#[path = "native_musicxml/expressions.rs"]
mod expressions;
#[path = "native_musicxml/graces.rs"]
mod graces;
#[path = "native_musicxml/import.rs"]
mod import;
#[path = "native_musicxml/notation.rs"]
mod notation;
#[path = "native_musicxml/playback.rs"]
mod playback;
#[path = "native_musicxml/repeats.rs"]
mod repeats;
#[path = "native_musicxml/tablature.rs"]
mod tablature;
#[path = "native_musicxml/unsupported.rs"]
mod unsupported;

use checks::{named, validate_measure_timing, validate_schema, value};

const LEAD_SHEET: &str = include_str!("../../../tests/fixtures/musicxml/chinese-lead-sheet.ly");

fn export(engine: &Engine, source: &str, run: &RunContext) -> Vec<u8> {
    let snapshot = SourceSnapshot::new(DocumentId::new(), source.as_bytes().to_vec()).unwrap();
    engine
        .export_musicxml(&snapshot, run)
        .unwrap_or_else(|error| panic!("{error:?}"))
}

fn check_export(name: &str, source: &str, inspect: impl FnOnce(Node<'_, '_>, Vec<Node<'_, '_>>)) {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let mut run = RunContext::new(Duration::from_secs(120));
    run.musicxml_converter = Some(ossia_types::MusicXmlConverter::LilyPond);
    let engine = Engine::verify(&root, &work.path().join("scratch"), &run).unwrap();
    let bytes = export(&engine, source, &run);
    validate_schema(&bytes, work.path(), name);
    let doc = Document::parse(std::str::from_utf8(&bytes).unwrap()).unwrap();
    let root = doc.root_element();
    assert!(root.has_tag_name("score-partwise"));
    assert_eq!(root.attribute("version"), Some("4.0"));
    validate_measure_timing(root, name);
    let parts = named(root, "part");
    assert!(!parts.is_empty(), "{name}");
    let measures = named(parts[0], "measure");
    assert!(!measures.is_empty(), "{name}");
    inspect(root, measures);
}
