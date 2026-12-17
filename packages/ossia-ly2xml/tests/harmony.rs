use super::common::*;

fn chord(pitches: Value) -> Vec<Value> {
    vec![
        note(3, [0, 1], 0, [1, 1], 0),
        json!(["context", 4, 1, "ChordNames", ""]),
        event("harmony", 4, [0, 1], json!([pitches, [], true])),
    ]
}

#[test]
fn retain_root_spelling_and_distinguish_sevenths() {
    for (third, seventh, kind) in [
        (0, 0, "major-seventh"),
        (0, -1, "dominant"),
        (-1, -1, "minor-seventh"),
        (-1, 0, "major-minor"),
    ] {
        let data = xml(
            chord(json!([
                [0, 4, [0, 1]],
                [2, 4, [third, 1]],
                [4, 4, [0, 1]],
                [6, 4, [seventh, 1]]
            ])),
            [1, 1],
        );
        let doc = Document::parse(&data).unwrap();
        assert_eq!(texts(doc.root(), "kind"), [kind]);
        assert_eq!(texts(doc.root(), "root-step"), ["C"]);
    }
}

#[test]
fn simultaneous_tracks_keep_hidden_slash_chord_and_no_chord() {
    let data = xml(
        [
            note(3, [0, 1], 0, [1, 1], 0),
            json!(["context", 4, 1, "ChordNames", ""]),
            json!(["context", 5, 1, "ChordNames", ""]),
            event(
                "harmony",
                4,
                [1, 2],
                json!([
                    [[1, 4, [-1, 1]], [3, 4, [0, 1]], [5, 4, [-1, 1]]],
                    [[5, 3, [-1, 1]]],
                    false
                ]),
            ),
            event("no-chord", 5, [1, 2], json!([true])),
        ],
        [1, 1],
    );
    let doc = Document::parse(&data).unwrap();
    assert_eq!(texts(doc.root(), "kind"), ["major", "none"]);
    assert_eq!(texts(doc.root(), "bass-step"), ["A"]);
    assert_eq!(texts(doc.root(), "bass-alter"), ["-1"]);
    assert_eq!(texts(doc.root(), "root-alter"), ["-1"]);
    assert_eq!(texts(doc.root(), "offset"), ["2", "2"]);
    assert_eq!(
        nodes(doc.root(), "harmony")[0].attribute("print-object"),
        Some("no")
    );
}

#[test]
fn unsupported_chord_and_duplicate_track_position_fail_explicitly() {
    rejected(chord(json!([[0, 4, [0, 1]]])), "chord symbol");
    let mut rows = chord(json!([[0, 4, [0, 1]], [4, 4, [0, 1]]]));
    rows.push(event("no-chord", 4, [0, 1], json!([true])));
    rejected(rows, "unique score position");
}

#[test]
fn extensions_and_omissions_keep_their_spelled_degree() {
    for (tones, kind, expected) in [
        (
            json!([
                [0, 4, [0, 1]],
                [2, 4, [0, 1]],
                [4, 4, [0, 1]],
                [1, 5, [0, 1]]
            ]),
            "major",
            vec![("9", "0", "add")],
        ),
        (
            json!([
                [0, 4, [0, 1]],
                [2, 4, [0, 1]],
                [4, 4, [0, 1]],
                [6, 4, [-1, 1]],
                [1, 5, [-1, 1]]
            ]),
            "dominant",
            vec![("9", "-1", "add")],
        ),
        (
            json!([
                [0, 4, [0, 1]],
                [2, 4, [0, 1]],
                [6, 4, [0, 1]],
                [3, 5, [1, 1]]
            ]),
            "major-seventh",
            vec![("5", "0", "subtract"), ("11", "1", "add")],
        ),
        (
            json!([
                [0, 4, [0, 1]],
                [2, 4, [0, 1]],
                [4, 4, [-1, 1]],
                [6, 4, [-1, 1]]
            ]),
            "dominant",
            vec![("5", "-1", "alter")],
        ),
        (
            json!([
                [0, 4, [0, 1]],
                [3, 4, [0, 1]],
                [4, 4, [0, 1]],
                [6, 4, [-1, 1]]
            ]),
            "suspended-fourth",
            vec![("7", "0", "add")],
        ),
    ] {
        let data = xml(chord(tones), [1, 1]);
        let doc = Document::parse(&data).unwrap();
        assert_eq!(texts(doc.root(), "kind"), [kind]);
        assert_eq!(
            nodes(doc.root(), "degree")
                .iter()
                .map(|&n| (
                    texts(n, "degree-value")[0],
                    texts(n, "degree-alter")[0],
                    texts(n, "degree-type")[0]
                ))
                .collect::<Vec<_>>(),
            expected
        );
    }
}
