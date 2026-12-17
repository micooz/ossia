use super::common::*;

#[test]
fn reject_unknown_parents_duplicate_ids_and_malformed_moments() {
    for row in [
        json!(["context", 4, 99, "Voice", ""]),
        json!(["context", 2, 1, "Staff", ""]),
        json!(["context", 0, 0, "Score", ""]),
        note(99, [0, 1], 0, [1, 4], 2),
        note(3, [0, 0], 0, [1, 4], 2),
        note(3, [0, 1], 0, [1, -2], 2),
        json!(["metadata", "", "", ""]),
    ] {
        let err = convert("", &stream([row], [1, 1]), ExportOptions::default()).unwrap_err();
        assert_eq!(err.detail.unwrap()["reason"], "musicxml-events");
    }
}

#[test]
fn reject_overflowing_subdivision_scale_without_rounding() {
    rejected(
        [note(3, [1, 65537], 0, [1, 65539], 2)],
        "rhythmic subdivisions",
    );
}

#[test]
fn extraction_rejections_keep_their_source_position() {
    let err = convert(
        "abc\ndef",
        r#"["reject","unsupported symbol",[2,1]]"#,
        ExportOptions::default(),
    )
    .unwrap_err();
    assert_eq!(err.message, "unsupported symbol");
    assert_eq!(
        err.detail.unwrap()["position"],
        json!({"line":2,"column":2,"byte":5})
    );
}

#[test]
fn one_complete_layout_is_required() {
    rejected([event("end", 1, [1, 1], json!([]))], "one complete layout");
    rejected(
        [json!(["context", 4, 1, "UnknownStaff", ""])],
        "UnknownStaff",
    );
}
