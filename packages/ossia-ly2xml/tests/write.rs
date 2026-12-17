use super::common::*;

#[test]
fn pedal_and_dotted_metronome_offsets_apply_to_playback() {
    let data = xml(
        [
            note(3, [0, 1], 0, [1, 1], 0),
            event(
                "tempo",
                1,
                [1, 4],
                json!(["Swing & sway", [[2, 1, "80", [120, 1]]]]),
            ),
            event("sustain-event", 3, [1, 8], json!([-1])),
            event("sustain-event", 3, [7, 8], json!([1])),
        ],
        [1, 1],
    );
    let doc = Document::parse(&data).unwrap();
    let root = doc.root();
    assert_eq!(texts(root, "per-minute"), ["80"]);
    assert_eq!(nodes(root, "sound")[0].attribute("tempo"), Some("120"));
    assert_eq!(nodes(root, "beat-unit-dot").len(), 1);
    assert_eq!(texts(root, "words"), ["Swing & sway"]);
    assert_eq!(attrs(root, "pedal", "type"), ["start", "stop"]);
    assert_eq!(texts(root, "offset"), ["2", "1", "7"]);
    assert_eq!(attrs(root, "offset", "sound"), ["yes"; 3]);
    assert_eq!(
        nodes(root, "sound")
            .iter()
            .filter_map(|n| n.attribute("damper-pedal"))
            .collect::<Vec<_>>(),
        ["yes", "no"]
    );
}

#[test]
fn multimeasure_rests_break_at_key_changes() {
    let data = xml(
        [
            event("measure-rest", 3, [0, 1], json!([[[5, 1], 0, 0]])),
            event("key", 2, [2, 1], json!([[4, 4, [0, 1]], [[3, [1, 1]]]])),
        ],
        [5, 1],
    );
    let doc = Document::parse(&data).unwrap();
    assert_eq!(texts(doc.root(), "multiple-rest"), ["2", "3"]);
    assert_eq!(attrs(doc.root(), "rest", "measure"), ["yes"; 5]);
}

#[test]
fn forbid_xml_control_characters_in_part_names() {
    let data = stream(
        [
            event("name", 2, [0, 1], json!(["bad\u{1}name"])),
            note(3, [0, 1], 0, [1, 1], 0),
        ],
        [1, 1],
    );
    let err = convert("", &data, ExportOptions::default()).unwrap_err();
    assert_eq!(err.detail.unwrap()["reason"], "musicxml-text");
}

#[test]
fn two_voices_keep_separate_slur_numbers_and_silent_gaps() {
    let data = xml(
        [
            json!(["context", 4, 2, "Voice", "counterpoint"]),
            note(3, [0, 1], 0, [1, 2], 1),
            note(3, [1, 2], 1, [1, 2], 1),
            note(4, [1, 4], 4, [1, 4], 2),
            note(4, [1, 2], 5, [1, 4], 2),
            event("slur-event", 3, [0, 1], json!([-1, ""])),
            event("slur-event", 3, [1, 2], json!([1, ""])),
            event("slur-event", 4, [1, 4], json!([-1, ""])),
            event("slur-event", 4, [1, 2], json!([1, ""])),
        ],
        [1, 1],
    );
    let doc = Document::parse(&data).unwrap();
    assert_eq!(attrs(doc.root(), "slur", "number"), ["1", "1", "2", "2"]);
    assert_eq!(
        texts(doc.root(), "duration"),
        ["2", "2", "4", "1", "1", "1", "1"]
    );
    for forward in nodes(doc.root(), "forward") {
        assert_eq!(texts(forward, "voice"), ["2"]);
    }
}

#[test]
fn a_marked_measure_rest_stays_visible_between_rest_groups() {
    let data = xml(
        [
            event("measure-rest", 3, [0, 1], json!([[[2, 1], 0, 0]])),
            event("measure-rest", 3, [2, 1], json!([[[3, 1], 0, 0]])),
            event("articulation-event", 3, [2, 1], json!(["fermata"])),
        ],
        [5, 1],
    );
    let doc = Document::parse(&data).unwrap();
    assert_eq!(texts(doc.root(), "multiple-rest"), ["2", "2"]);
    assert_eq!(texts(doc.root(), "fermata"), ["normal"]);
    assert_eq!(
        texts(nodes(doc.root(), "measure")[2], "fermata"),
        ["normal"]
    );
}
