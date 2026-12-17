use ossia_ly2xml::{convert, convert_with_check, ExportOptions};
use ossia_types::{AppError, ErrorCode};
use roxmltree::Document;
use std::cell::Cell;

const SOURCE: &str = "{ c'1 }";
const EVENTS: &str = r#"["metadata","Study","",""]
["context",1,0,"Score",""]
["context",2,1,"Staff",""]
["context",3,2,"Voice",""]
["grid",1,[[0,1],[0,1]],[],[[0,1],[1,1],4,4]]
["note",3,[[0,1],[0,1]],[1,2],[[0,4,[0,1]],[[1,1],0,0],false,false,false,[],false]]
["end",1,[[1,1],[0,1]],[],[]]
"#;

#[test]
fn encode_in_memory_with_and_without_cancellation_checks() {
    let result = convert(SOURCE, EVENTS, ExportOptions::default()).unwrap();
    assert!(result.warnings.is_empty());
    let xml = Document::parse(std::str::from_utf8(&result.musicxml).unwrap()).unwrap();
    assert_eq!(xml.root_element().attribute("version"), Some("4.0"));
    for (tag, expected) in [
        ("step", "C"),
        ("octave", "4"),
        ("type", "whole"),
        ("duration", "4"),
    ] {
        assert_eq!(
            xml.descendants()
                .find(|n| n.has_tag_name(tag))
                .unwrap()
                .text(),
            Some(expected)
        );
    }
    let checked = convert_with_check(SOURCE, EVENTS, ExportOptions::default(), || Ok(())).unwrap();
    assert_eq!(result.musicxml, checked.musicxml);
}

#[test]
fn recovery_returns_the_same_warning_as_the_document() {
    let stream = format!(
        "{EVENTS}{}\n",
        r#"["slur-event",3,[[0,1],[0,1]],[1,5],[-1,""]]"#
    );
    let source = "{ c'1( }";
    let error = convert(source, &stream, ExportOptions::default()).unwrap_err();
    assert_eq!(error.code, ErrorCode::UnsupportedSource);
    assert_eq!(error.detail.unwrap()["position"]["line"], 1);
    let result = convert(
        source,
        &stream,
        ExportOptions {
            omit_unpaired_slurs: true,
        },
    )
    .unwrap();
    assert_eq!(result.warnings.len(), 1);
    assert_eq!(
        result.diagnostics[0].kind,
        ossia_types::MusicXmlWarningKind::Slur
    );
    let doc = Document::parse(std::str::from_utf8(&result.musicxml).unwrap()).unwrap();
    let warning = doc
        .descendants()
        .find(|n| n.attribute("name") == Some("ossia:export-warning"))
        .unwrap();
    assert_eq!(warning.text(), Some(result.warnings[0].as_str()));
    assert!(!doc.descendants().any(|n| n.has_tag_name("slur")));
}

#[test]
fn malformed_input_and_cancellation_are_distinct() {
    let err = convert(SOURCE, "[", ExportOptions::default()).unwrap_err();
    assert_eq!(err.detail.unwrap()["reason"], "musicxml-events");
    let started = Cell::new(false);
    let err = convert_with_check(SOURCE, EVENTS, ExportOptions::default(), || {
        if !started.replace(true) {
            return Ok(());
        }
        Err(AppError::new(ErrorCode::Cancelled, "cancel conversion"))
    })
    .unwrap_err();
    assert_eq!(err.code, ErrorCode::Cancelled);
    assert_eq!(err.message, "cancel conversion");
}

mod common;
mod directions;
mod events;
mod graces;
mod harmony;
mod marks;
mod measures;
mod note_xml;
mod notes;
mod score;
mod slurs;
mod tablature;
mod tuplets;
mod write;
