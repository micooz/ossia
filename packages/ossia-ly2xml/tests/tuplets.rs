use super::common::*;

#[test]
fn shared_boundaries_open_outside_in_and_close_inside_out() {
    let mut rows = vec![
        event("tuplet", 3, [0, 1], json!([2, 3, [1, 2]])),
        event("tuplet", 3, [0, 1], json!([3, 5, [1, 2]])),
    ];
    for i in 0..5 {
        rows.push(note(3, [i, 10], i as u8, [1, 10], 2));
    }
    rows.extend([
        event("tuplet-end", 3, [1, 2], json!([])),
        event("tuplet-end", 3, [1, 2], json!([])),
    ]);
    let data = xml(rows, [1, 2]);
    let doc = Document::parse(&data).unwrap();
    assert_eq!(attrs(doc.root(), "tuplet", "number"), ["1", "2", "2", "1"]);
    assert_eq!(texts(doc.root(), "tuplet-number"), ["3", "2", "5", "3"]);
    assert_eq!(texts(doc.root(), "actual-notes"), ["15"; 5]);
    assert_eq!(texts(doc.root(), "normal-notes"), ["6"; 5]);
}

#[test]
fn partial_overlap_and_missing_ends_are_rejected() {
    let outer = event("tuplet", 3, [0, 1], json!([2, 3, [1, 2]]));
    rejected(
        [outer.clone(), note(3, [0, 1], 0, [1, 6], 2)],
        "inconsistent tuplet end",
    );
    rejected(
        [
            outer,
            event("tuplet", 3, [1, 4], json!([2, 3, [1, 2]])),
            event("tuplet-end", 3, [1, 2], json!([])),
            event("tuplet-end", 3, [3, 4], json!([])),
            note(3, [0, 1], 0, [1, 6], 2),
        ],
        "overlapping tuplets",
    );
}

#[test]
fn nested_tuplets_at_same_onset_match_bracket_visibility_by_length() {
    let data = xml(
        [
            event("tuplet", 3, [0, 1], json!([2, 3, [1, 2]])),
            event("tuplet", 3, [0, 1], json!([2, 3, [1, 6]])),
            // LilyPond acknowledges inner TupletBracket before outer at shared onset.
            event("tuplet-bracket", 3, [0, 1], json!([false, [1, 6]])),
            event("tuplet-bracket", 3, [0, 1], json!([true, [1, 2]])),
            note(3, [0, 1], 0, [1, 18], 3),
            note(3, [1, 18], 1, [1, 18], 3),
            note(3, [1, 9], 2, [1, 18], 3),
            event("tuplet-end", 3, [1, 6], json!([])),
            note(3, [1, 6], 3, [1, 6], 2),
            note(3, [1, 3], 4, [1, 6], 2),
            event("tuplet-end", 3, [1, 2], json!([])),
        ],
        [1, 2],
    );
    let doc = Document::parse(&data).unwrap();
    let starts: Vec<_> = nodes(doc.root(), "tuplet")
        .into_iter()
        .filter(|n| n.attribute("type") == Some("start"))
        .map(|n| (n.attribute("number"), n.attribute("bracket")))
        .collect();
    assert_eq!(starts, [(Some("1"), Some("yes")), (Some("2"), Some("no"))]);
}
