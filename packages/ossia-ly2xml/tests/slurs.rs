use super::common::*;

fn slur(beat: i32, direction: i8, id: &str) -> Value {
    event("slur-event", 3, [beat, 4], json!([direction, id]))
}

#[test]
fn crossing_spans_and_phrasing_slurs_keep_distinct_numbers() {
    let mut rows = quarters();
    rows.extend([
        slur(0, -1, "a"),
        event("phrasing-slur-event", 3, [1, 4], json!([-1, "a"])),
        slur(2, 1, "a"),
        event("phrasing-slur-event", 3, [3, 4], json!([1, "a"])),
    ]);
    let data = xml(rows, [1, 1]);
    let doc = Document::parse(&data).unwrap();
    assert_eq!(attrs(doc.root(), "slur", "number"), ["1", "2", "1", "2"]);
    assert_eq!(
        attrs(doc.root(), "slur", "type"),
        ["start", "start", "stop", "stop"]
    );
}

#[test]
fn duplicate_start_preserves_original_anchor_and_reports_each_omission() {
    let mut rows = quarters();
    rows.extend([
        slur(0, -1, "a"),
        slur(1, -1, "a"),
        slur(2, 1, "b"),
        slur(3, 1, "a"),
        slur(3, -1, "c"),
    ]);
    let data = stream(rows, [1, 1]);
    let strict = convert("", &data, ExportOptions::default()).unwrap_err();
    assert!(strict.message.contains("duplicate slur start"));
    let result = convert(
        "",
        &data,
        ExportOptions {
            omit_unpaired_slurs: true,
        },
    )
    .unwrap();
    assert_eq!(result.warnings.len(), 3);
    for reason in ["duplicate", "unmatched", "unclosed"] {
        assert!(result.warnings.iter().any(|w| w.contains(reason)));
    }
    let doc = Document::parse(std::str::from_utf8(&result.musicxml).unwrap()).unwrap();
    assert_eq!(
        nodes(doc.root(), "note")
            .iter()
            .map(|&note| attrs(note, "slur", "type"))
            .collect::<Vec<_>>(),
        [vec!["start"], vec![], vec![], vec!["stop"]]
    );
}

#[test]
fn orphan_grace_start_preserves_the_main_note_slur() {
    let mut rows = quarters();
    let mut grace = note(3, [1, 4], 6, [1, 16], 4);
    grace[2][1] = json!([-1, 16]);
    let mut start = slur(1, -1, "orphan");
    start[2][1] = json!([-1, 16]);
    rows.extend([grace, start, slur(0, -1, "ok"), slur(1, 1, "ok")]);
    let result = convert(
        "",
        &stream(rows, [1, 1]),
        ExportOptions {
            omit_unpaired_slurs: true,
        },
    )
    .unwrap();
    assert_eq!(result.warnings.len(), 1);
    let doc = Document::parse(std::str::from_utf8(&result.musicxml).unwrap()).unwrap();
    assert_eq!(attrs(doc.root(), "slur", "type"), ["start", "stop"]);
    assert_eq!(nodes(doc.root(), "grace").len(), 1);
}

#[test]
fn sixteen_concurrent_slurs_are_supported_but_seventeen_are_not() {
    let mut rows = quarters();
    for n in 0..16 {
        rows.extend([slur(0, -1, &n.to_string()), slur(3, 1, &n.to_string())]);
    }
    let data = xml(rows.clone(), [1, 1]);
    assert_eq!(
        nodes(Document::parse(&data).unwrap().root(), "slur").len(),
        32
    );
    rows.push(slur(0, -1, "extra"));
    rejected(rows, "sixteen concurrent");
}

#[test]
fn missing_note_anchor_can_be_skipped_only_for_slurs() {
    for kind in ["slur-event", "phrasing-slur-event", "tie-event"] {
        let data = stream(
            [
                note(3, [0, 1], 0, [1, 1], 0),
                event(kind, 3, [1, 4], json!([1, ""])),
            ],
            [1, 1],
        );
        let err = convert("", &data, ExportOptions::default()).unwrap_err();
        assert!(err.message.contains("without a note anchor"));
        let result = convert(
            "",
            &data,
            ExportOptions {
                omit_unpaired_slurs: true,
            },
        );
        if kind == "tie-event" {
            assert_eq!(result.unwrap_err().message, err.message);
        } else {
            let recovered = result.unwrap();
            assert_eq!(recovered.warnings.len(), 1);
            assert!(recovered.warnings[0].contains("without a note anchor"));
            let doc = Document::parse(std::str::from_utf8(&recovered.musicxml).unwrap()).unwrap();
            assert_eq!(texts(doc.root(), "duration"), ["4"]);
            assert!(nodes(doc.root(), "slur").is_empty());
        }
    }
}

#[test]
fn recovery_is_byte_identical_on_well_formed_input() {
    let mut rows = quarters();
    rows.extend([
        slur(0, -1, "one"),
        slur(1, 1, "one"),
        slur(2, -1, "two"),
        slur(3, 1, "two"),
    ]);
    let input = stream(rows, [1, 1]);
    let strict = convert("", &input, ExportOptions::default()).unwrap();
    let recovered = convert(
        "",
        &input,
        ExportOptions {
            omit_unpaired_slurs: true,
        },
    )
    .unwrap();
    assert_eq!(strict.musicxml, recovered.musicxml);
    assert!(recovered.warnings.is_empty());
}
