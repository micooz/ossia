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

#[test]
fn hidden_time_signatures_emit_print_object_no_and_omit_transient_single_bar_overrides() {
    // Persistent hidden meter change (M2-M3 stay in 5/4) emits print-object="no".
    let persistent = xml(
        [
            event("time-signature-visible", 2, [0, 1], json!([true])),
            note(3, [0, 1], 0, [1, 1], 0),
            event("grid", 1, [1, 1], json!([[0, 1], [5, 4], 5, 4])),
            event("time-signature-visible", 2, [1, 1], json!([false])),
            note(3, [1, 1], 1, [1, 1], 0),
            note(3, [9, 4], 2, [1, 1], 0),
        ],
        [7, 2],
    );
    let doc = Document::parse(&persistent).unwrap();
    let times = nodes(doc.root(), "time");
    assert_eq!(times.len(), 2);
    assert_eq!(times[0].attribute("print-object"), None);
    assert_eq!(times[1].attribute("print-object"), Some("no"));

    // Transient 1-bar hidden override (4/4 -> hidden 5/4 -> hidden 4/4) omits both
    // hidden <time> elements so MusicXML readers keep prevailing 4/4 without
    // drawing a courtesy 5/4 or overlapping invisible time signatures.
    let transient = xml(
        [
            event("time-signature-visible", 2, [0, 1], json!([true])),
            note(3, [0, 1], 0, [1, 1], 0),
            event("grid", 1, [1, 1], json!([[0, 1], [5, 4], 5, 4])),
            event("time-signature-visible", 2, [1, 1], json!([false])),
            note(3, [1, 1], 1, [1, 1], 0),
            event("grid", 1, [9, 4], json!([[0, 1], [1, 1], 4, 4])),
            event("time-signature-visible", 2, [9, 4], json!([false])),
            note(3, [9, 4], 2, [1, 1], 0),
        ],
        [13, 4],
    );
    let doc = Document::parse(&transient).unwrap();
    let times = nodes(doc.root(), "time");
    assert_eq!(times.len(), 1);
    assert_eq!(times[0].attribute("print-object"), None);
}

#[test]
fn transient_hidden_meter_suppression_requires_all_parts_hidden() {
    let stream = with_contexts(
        [
            json!(["context", 2, 1, "Staff", "part-a"]),
            json!(["context", 3, 2, "Voice", "va"]),
            json!(["context", 4, 1, "Staff", "part-b"]),
            json!(["context", 5, 4, "Voice", "vb"]),
        ],
        [
            event("time-signature-visible", 2, [0, 1], json!([true])),
            event("time-signature-visible", 4, [0, 1], json!([true])),
            note(3, [0, 1], 0, [1, 1], 0),
            note(5, [0, 1], 0, [1, 1], 0),
            event("grid", 1, [1, 1], json!([[0, 1], [5, 4], 5, 4])),
            event("time-signature-visible", 2, [1, 1], json!([false])),
            event("time-signature-visible", 4, [1, 1], json!([true])),
            note(3, [1, 1], 1, [1, 1], 0),
            note(5, [1, 1], 1, [1, 1], 0),
            event("grid", 1, [9, 4], json!([[0, 1], [1, 1], 4, 4])),
            event("time-signature-visible", 2, [9, 4], json!([false])),
            event("time-signature-visible", 4, [9, 4], json!([false])),
            note(3, [9, 4], 2, [1, 1], 0),
            note(5, [9, 4], 2, [1, 1], 0),
        ],
        [13, 4],
    );
    let result = convert("", &stream, ExportOptions::default()).unwrap();
    let doc = Document::parse(std::str::from_utf8(&result.musicxml).unwrap()).unwrap();
    let parts = nodes(doc.root(), "part");
    assert_eq!(parts.len(), 2);
    // Because part-b shows M2's 5/4, neither part suppresses the M2/M3 meter changes.
    assert_eq!(nodes(parts[0], "time").len(), 3);
    assert_eq!(nodes(parts[1], "time").len(), 3);
}

#[test]
fn time_signature_symbols_and_disjoint_voice_slots_compact_cleanly() {
    let stream = with_contexts(
        [
            json!(["context", 2, 1, "Staff", ""]),
            json!(["context", 3, 2, "Voice", "v1"]),
            json!(["context", 4, 2, "Voice", "v2"]),
        ],
        [
            event("time-signature-visible", 2, [0, 1], json!([true, "common"])),
            note(3, [0, 1], 0, [1, 1], 0),
            event("grid", 1, [1, 1], json!([[0, 1], [1, 1], 2, 2])),
            event("time-signature-visible", 2, [1, 1], json!([true, "cut"])),
            note(4, [1, 1], 2, [1, 1], 0),
        ],
        [2, 1],
    );
    let result = convert("", &stream, ExportOptions::default()).unwrap();
    let doc = Document::parse(std::str::from_utf8(&result.musicxml).unwrap()).unwrap();
    let root = doc.root();
    assert_eq!(attrs(root, "time", "symbol"), ["common", "cut"]);
    // Disjoint voices on the same staff reuse voice slot "1".
    assert_eq!(texts(root, "voice"), ["1", "1"]);
}

#[test]
fn skip_only_and_inactive_voices_are_omitted_while_reattaching_directions() {
    let stream = with_contexts(
        [
            json!(["context", 2, 1, "Staff", ""]),
            json!(["context", 3, 2, "Voice", "first"]),
            json!(["context", 4, 2, "Voice", "second"]),
            json!(["context", 5, 2, "Voice", "carrier"]),
            json!(["context", 6, 2, "Voice", "empty"]),
        ],
        [
            note(3, [0, 1], 0, [1, 1], 0),
            note(4, [1, 1], 2, [1, 1], 0),
            event("skip", 5, [0, 1], json!([[[2, 1], 0, 0]])),
            event("skip", 6, [0, 1], json!([[[2, 1], 0, 0]])),
            event("crescendo-event", 5, [0, 1], json!([-1])),
            event("crescendo-event", 5, [3, 2], json!([1])),
            event("dynamic", 5, [1, 1], json!(["f", true])),
            event("dynamic", 6, [0, 1], json!(["f", false])),
        ],
        [2, 1],
    );
    let result = convert("", &stream, ExportOptions::default()).unwrap();
    let doc = Document::parse(std::str::from_utf8(&result.musicxml).unwrap()).unwrap();
    let root = doc.root();
    assert!(nodes(root, "backup").is_empty());
    assert!(nodes(root, "forward").is_empty());
    let bars = nodes(root, "measure");
    assert_eq!(texts(bars[0], "voice"), ["1", "1"]);
    assert_eq!(texts(bars[1], "voice"), ["1", "2", "2"]);
    assert_eq!(attrs(root, "wedge", "number"), ["1", "1"]);
}
