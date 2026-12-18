use super::*;
use crate::ErrorCode;
use std::io::Write;
use zip::{write::SimpleFileOptions, ZipWriter};

const MUSICXML: &[u8] = include_bytes!("../../../tests/fixtures/inputs/xml-clean.musicxml");

#[test]
fn extracts_the_declared_rootfile() {
    assert_eq!(
        extract(include_bytes!(
            "../../../tests/fixtures/inputs/xml-clean.mxl"
        ))
        .unwrap(),
        MUSICXML
    );
}

#[test]
fn rejects_damaged_missing_and_ambiguous_archives() {
    assert_eq!(
        extract(b"not a zip").unwrap_err().code,
        ErrorCode::InvalidInput
    );

    let missing = archive(&[("score.musicxml", MUSICXML)]);
    assert_eq!(extract(&missing).unwrap_err().code, ErrorCode::InvalidInput);

    let ambiguous = archive(&[
        (
            CONTAINER_PATH,
            br#"<container><rootfiles>
                <rootfile full-path="one.musicxml"/>
                <rootfile full-path="two.musicxml"/>
            </rootfiles></container>"#,
        ),
        ("one.musicxml", MUSICXML),
        ("two.musicxml", MUSICXML),
    ]);
    let error = extract(&ambiguous).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidInput);
    assert!(error.message.contains("multiple root files"));
}

fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in files {
        writer
            .start_file(*name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn utf16_rootfile_preserves_the_preflight_timeline_and_strips_source_paths() {
    let score = r#"<?xml version="1.0" encoding="UTF-16"?>
        <score-partwise><work><work-title>练习</work-title></work>
        <identification><source>/private/score.pdf</source></identification>
        <part id="P1"><measure number="3"><attributes><divisions>1</divisions>
        <time><beats>2</beats><beat-type>4</beat-type></time></attributes>
        <note><rest/><duration>3</duration></note></measure></part></score-partwise>"#;
    for encode in [u16::to_le_bytes, u16::to_be_bytes] {
        let bytes: Vec<_> = std::iter::once(0xfeff)
            .chain(score.encode_utf16())
            .flat_map(encode)
            .collect();
        let input = archive(&[
            (CONTAINER_PATH, br#"<container><rootfiles><rootfile full-path="root.xml"/></rootfiles></container>"#),
            ("root.xml", &bytes),
        ]);
        let extracted = extract(&input).unwrap();
        let xml = crate::musicxml_direct::decode_input(&extracted).unwrap();
        let input = crate::source::strip_musicxml_source_paths(xml.as_bytes());
        let text = std::str::from_utf8(&input).unwrap();
        assert!(text.contains("练习"));
        assert!(!text.contains("/private/"));
        assert_eq!(
            crate::musicxml_direct::preflight(&input, &crate::RunContext::default())
                .unwrap()
                .overfull,
            ["3"]
        );
    }
}
