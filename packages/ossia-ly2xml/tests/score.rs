use super::common::*;

#[test]
fn piano_staff_changes_keep_voice_identity_and_backup_duration() {
    let mut rows = quarters();
    rows.extend([
        note(5, [0, 1], 0, [1, 1], 0),
        event("voice-staff", 3, [1, 4], json!([4])),
        event("voice-staff", 3, [3, 4], json!([2])),
        event("clef", 4, [1, 2], json!(["clefs.F_change", 2, 0])),
    ]);
    let stream = with_contexts(
        [
            json!(["context", 6, 1, "PianoStaff", ""]),
            json!(["context", 2, 6, "Staff", "RH"]),
            json!(["context", 3, 2, "Voice", "melody"]),
            json!(["context", 4, 6, "Staff", "LH"]),
            json!(["context", 5, 4, "Voice", "bass"]),
        ],
        rows,
        [1, 1],
    );
    let result = convert("", &stream, ExportOptions::default()).unwrap();
    let doc = Document::parse(std::str::from_utf8(&result.musicxml).unwrap()).unwrap();
    let root = doc.root();
    assert_eq!(texts(root, "staves"), ["2"]);
    assert_eq!(texts(root, "part-name"), ["Piano"]);
    assert_eq!(texts(root, "voice"), ["1", "1", "1", "1", "2"]);
    assert_eq!(texts(root, "staff"), ["1", "2", "2", "1", "2"]);
    assert_eq!(attrs(root, "clef", "number"), ["2"]);
    assert_eq!(texts(root, "sign"), ["F"]);
    assert_eq!(
        nodes(root, "backup")
            .iter()
            .map(|&n| texts(n, "duration")[0])
            .collect::<Vec<_>>(),
        ["2", "4"]
    );
}

#[test]
fn moving_a_voice_between_independent_parts_is_rejected() {
    rejected(
        [
            json!(["context", 4, 1, "Staff", "other"]),
            note(3, [0, 1], 0, [1, 1], 0),
            event("voice-staff", 3, [0, 1], json!([4])),
        ],
        "between parts",
    );
}

#[test]
fn key_modes_and_transposition_preserve_the_written_pitch() {
    for (step, mode) in [
        "major",
        "dorian",
        "phrygian",
        "lydian",
        "mixolydian",
        "minor",
        "locrian",
    ]
    .into_iter()
    .enumerate()
    {
        let data = xml(
            [
                event("key", 2, [0, 1], json!([[step, 4, [0, 1]], []])),
                event("transpose", 2, [0, 1], json!([-1, [-2, 1]])),
                note(3, [0, 1], 0, [1, 1], 0),
            ],
            [1, 1],
        );
        let doc = Document::parse(&data).unwrap();
        assert_eq!(texts(doc.root(), "mode"), [mode]);
        assert_eq!(texts(doc.root(), "chromatic"), ["-2"]);
        assert_eq!(texts(doc.root(), "step"), ["C"]);
    }
}

#[test]
fn invalid_signatures_and_fractional_transposition_are_not_rounded() {
    rejected(
        [event(
            "key",
            2,
            [0, 1],
            json!([[0, 4, [0, 1]], [[0, [1, 1]]]]),
        )],
        "nonstandard key",
    );
    rejected(
        [event("transpose", 2, [0, 1], json!([0, [1, 2]]))],
        "microtonal",
    );
    rejected(
        [event("grid", 1, [0, 1], json!([[0, 1], [1, 1], 0, 4]))],
        "invalid meter",
    );
}

#[test]
fn dynamics_end_wedges_and_close_trailing_hairpins() {
    let data = xml(
        [
            note(3, [0, 1], 0, [1, 1], 0),
            event("crescendo-event", 3, [0, 1], json!([-1])),
            event("dynamic", 3, [1, 4], json!(["ff"])),
            event("decrescendo-event", 3, [1, 2], json!([-1])),
        ],
        [1, 1],
    );
    let doc = Document::parse(&data).unwrap();
    assert_eq!(
        attrs(doc.root(), "wedge", "type"),
        ["crescendo", "stop", "diminuendo", "stop"]
    );
    assert_eq!(nodes(doc.root(), "ff").len(), 1);
    assert_eq!(texts(doc.root(), "offset"), ["1", "1", "2", "4"]);
}
