use super::common::*;

fn tab_stream(extra: Vec<Value>) -> String {
    let mut rows = vec![
        note(3, [0, 1], 2, [1, 1], 0),
        event("clef", 2, [0, 1], json!(["clefs.tab", 0, 0])),
    ];
    rows.extend(extra);
    with_contexts(
        [
            json!(["context", 2, 1, "TabStaff", ""]),
            json!(["context", 3, 2, "TabVoice", ""]),
        ],
        rows,
        [1, 1],
    )
}

fn open_e() -> Value {
    event("tab-note", 3, [0, 1], json!([[2, 4, [0, 1]], 1, 0]))
}

#[test]
fn tab_preserves_string_fret_and_reverses_tuning_for_staff_lines() {
    let tuning = event(
        "tab-tuning",
        2,
        [0, 1],
        json!([[
            [2, 4, [0, 1]],
            [6, 3, [0, 1]],
            [4, 3, [0, 1]],
            [1, 3, [0, 1]],
            [5, 2, [0, 1]],
            [2, 2, [0, 1]]
        ]]),
    );
    let result = convert(
        "",
        &tab_stream(vec![tuning, open_e()]),
        ExportOptions::default(),
    )
    .unwrap();
    let doc = Document::parse(std::str::from_utf8(&result.musicxml).unwrap()).unwrap();
    assert_eq!(texts(doc.root(), "sign"), ["TAB"]);
    assert_eq!(
        texts(doc.root(), "tuning-step"),
        ["E", "A", "D", "G", "B", "E"]
    );
    assert_eq!(
        texts(doc.root(), "tuning-octave"),
        ["2", "2", "3", "3", "3", "4"]
    );
    assert_eq!(texts(doc.root(), "string"), ["1"]);
    assert_eq!(texts(doc.root(), "fret"), ["0"]);
}

#[test]
fn reject_missing_tuning_missing_fret_and_duplicate_string_assignments() {
    for (events, reason) in [
        (vec![open_e()], "initial tuning"),
        (vec![], "string and fret"),
        (vec![open_e(), open_e()], "ambiguous tablature"),
    ] {
        let err = convert("", &tab_stream(events), ExportOptions::default()).unwrap_err();
        assert!(err.message.contains(reason), "{err:?}");
    }
}

#[test]
fn fretboard_barre_tracks_the_matching_symbol_and_first_fret() {
    let harmony = json!([[[0, 4, [0, 1]], [2, 4, [0, 1]], [4, 4, [0, 1]]], [], true]);
    let mut rows = vec![
        note(3, [0, 1], 0, [1, 1], 0),
        json!(["context", 4, 1, "ChordNames", ""]),
        json!(["context", 5, 1, "FretBoards", ""]),
        event("harmony", 4, [0, 1], harmony.clone()),
        event("harmony", 5, [0, 1], harmony),
        event(
            "fretboard",
            5,
            [0, 1],
            json!([6, 4, [["barre", 6, 1, 8], ["place-fret", 5, 10, 3]]]),
        ),
    ];
    let data = xml(rows.clone(), [1, 1]);
    let doc = Document::parse(&data).unwrap();
    assert_eq!(texts(doc.root(), "first-fret"), ["8"]);
    assert_eq!(attrs(doc.root(), "barre", "type"), ["start", "stop"]);
    assert_eq!(texts(doc.root(), "fingering"), ["3"]);
    rows.push(event("fretboard", 5, [0, 1], json!([6, 4, [["open", 1]]])));
    rejected(rows, "one matching chord symbol");
}
