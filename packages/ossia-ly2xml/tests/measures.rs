use super::common::*;

#[test]
fn split_chords_conserve_duration_and_attack_marks_across_bar_offsets() {
    // Every sixteenth-note offset in simple, compound and asymmetric meters.
    for (beats, unit) in [(2, 4), (3, 4), (4, 4), (5, 8), (6, 8), (7, 8)] {
        let bar = beats * 16 / unit;
        for start in 1..bar {
            let time = [start, 16];
            let data = xml(
                [
                    event(
                        "grid",
                        1,
                        [0, 1],
                        json!([[0, 1], [beats, unit], beats, unit]),
                    ),
                    note(3, time, 0, [bar, 16], 0),
                    note(3, time, 2, [bar, 16], 0),
                    event("articulation-event", 3, time, json!(["accent"])),
                    event("arpeggio", 3, time, json!([1])),
                ],
                [start + bar, 16],
            );
            let doc = Document::parse(&data).unwrap();
            let root = doc.root();
            let measures = nodes(root, "measure");
            assert_eq!(measures.len(), 2);
            for (i, measure) in measures.into_iter().enumerate() {
                assert_eq!(texts(measure, "step"), ["C", "E"]);
                let ties = if i == 0 { ["start"; 2] } else { ["stop"; 2] };
                assert_eq!(attrs(measure, "tie", "type"), ties);
                assert_eq!(attrs(measure, "tied", "type"), ties);
                assert_eq!(
                    nodes(measure, "arpeggiate").len(),
                    if i == 0 { 2 } else { 0 }
                );
                assert_eq!(nodes(measure, "accent").len(), usize::from(i == 0));
                for n in nodes(measure, "note") {
                    assert_eq!(
                        texts(n, "duration")[0].parse::<i32>().unwrap(),
                        if i == 0 { bar - start } else { start }
                    );
                }
            }
        }
    }
}

#[test]
fn triple_fragment_carries_incoming_and_outgoing_ties() {
    let data = xml([note(3, [3, 4], 0, [3, 2], 0)], [9, 4]);
    let doc = Document::parse(&data).unwrap();
    let bars = nodes(doc.root(), "measure");
    assert_eq!(bars.len(), 3);
    assert_eq!(texts(bars[1], "duration"), ["4"]);
    assert_eq!(attrs(bars[1], "tie", "type"), ["stop", "start"]);
    assert_eq!(attrs(bars[1], "tied", "type"), ["stop", "start"]);
}

#[test]
fn preserve_pickup_and_trailing_partial_measure_numbers() {
    let data = xml(
        [
            event("grid", 1, [0, 1], json!([[-1, 4], [1, 1], 4, 4])),
            note(3, [0, 1], 0, [3, 2], 0),
        ],
        [3, 2],
    );
    let doc = Document::parse(&data).unwrap();
    assert_eq!(attrs(doc.root(), "measure", "number"), ["0", "1", "2"]);
    assert_eq!(texts(doc.root(), "duration"), ["1", "4", "1"]);
    assert_eq!(
        nodes(doc.root(), "measure")
            .iter()
            .map(|m| m.attribute("implicit"))
            .collect::<Vec<_>>(),
        [Some("yes"), None, Some("yes")]
    );
}

#[test]
fn inline_signatures_preserve_offsets_and_cursor() {
    let data = xml(
        [
            note(3, [0, 1], 0, [3, 4], 1),
            event("grid", 1, [1, 4], json!([[1, 4], [3, 4], 3, 4])),
            event("key", 2, [1, 2], json!([[4, 4, [0, 1]], [[3, [1, 1]]]])),
            note(3, [3, 4], 1, [3, 4], 1),
        ],
        [3, 2],
    );
    let doc = Document::parse(&data).unwrap();
    assert_eq!(texts(doc.root(), "beats"), ["4", "3"]);
    assert_eq!(texts(doc.root(), "fifths"), ["1"]);
    let bars = nodes(doc.root(), "measure");
    assert_eq!(bars.len(), 2);
    assert_eq!(texts(bars[0], "duration"), ["1", "1", "2", "3"]);
    assert_eq!(texts(bars[1], "duration"), ["3"]);
}

#[test]
fn repeat_fragments_preserve_bar_numbers_and_counts() {
    let mut rows = quarters();
    rows.extend([
        event("volta-repeat-start-event", 1, [1, 4], json!([3, [], -1])),
        event("volta-repeat-end-event", 1, [3, 4], json!([3, [], 1])),
    ]);
    let data = xml(rows, [1, 1]);
    let doc = Document::parse(&data).unwrap();
    assert_eq!(attrs(doc.root(), "measure", "number"), ["1", "1.1", "1.2"]);
    assert_eq!(
        attrs(doc.root(), "repeat", "direction"),
        ["forward", "backward"]
    );
    assert_eq!(nodes(doc.root(), "repeat")[1].attribute("times"), Some("3"));
}

#[test]
fn reject_crossing_repeat_boundaries_and_conflicting_counts() {
    let start = event("volta-repeat-start-event", 1, [1, 4], json!([2, [], -1]));
    rejected(
        [
            start.clone(),
            event("volta-repeat-end-event", 1, [3, 4], json!([2, [], 1])),
            note(3, [0, 1], 0, [1, 1], 0),
        ],
        "repeat boundary",
    );
    rejected(
        [
            start,
            event("volta-repeat-start-event", 3, [1, 4], json!([3, [], -1])),
        ],
        "conflicting repeats",
    );
}

#[test]
fn adjacent_voltas_end_with_stop_then_discontinue() {
    let data = xml(
        [
            note(3, [0, 1], 0, [1, 1], 0),
            note(3, [1, 1], 1, [1, 1], 0),
            note(3, [2, 1], 2, [1, 1], 0),
            event("volta-repeat-start-event", 1, [0, 1], json!([2, [], -1])),
            event("volta-span-event", 1, [1, 1], json!([2, [1], -1])),
            event("volta-span-event", 1, [2, 1], json!([2, [1], 1])),
            event("volta-repeat-end-event", 1, [2, 1], json!([2, [], 1])),
            event("volta-span-event", 1, [2, 1], json!([2, [2], -1])),
            event("volta-span-event", 1, [3, 1], json!([2, [2], 1])),
        ],
        [3, 1],
    );
    let doc = Document::parse(&data).unwrap();
    assert_eq!(attrs(doc.root(), "ending", "number"), ["1", "1", "2", "2"]);
    assert_eq!(
        attrs(doc.root(), "ending", "type"),
        ["start", "stop", "start", "discontinue"]
    );
    assert_eq!(
        attrs(doc.root(), "repeat", "direction"),
        ["forward", "backward"]
    );
}

#[test]
fn shorter_meter_normalizes_at_and_beyond_the_new_bar_length() {
    for (offset, remaining) in [(2, 2), (3, 1)] {
        let data = xml(
            [
                note(3, [0, 1], 0, [offset, 4], 1),
                event("grid", 1, [offset, 4], json!([[offset, 4], [1, 2], 2, 4])),
                note(3, [offset, 4], 1, [remaining, 4], 1),
                event("grid", 1, [1, 1], json!([[0, 1], [1, 2], 2, 4])),
                note(3, [1, 1], 2, [1, 2], 1),
            ],
            [3, 2],
        );
        let doc = Document::parse(&data).unwrap();
        let bars = nodes(doc.root(), "measure");
        assert_eq!(bars.len(), 3);
        assert_eq!(texts(bars[0], "beats"), ["4"]);
        assert_eq!(texts(bars[1], "beats"), ["2"]);
        assert_eq!(texts(bars[1], "duration"), [remaining.to_string()]);
        assert_eq!(texts(bars[2], "duration"), ["2"]);
    }
}

#[test]
fn a_mid_score_partial_does_not_shift_later_full_bars() {
    let data = xml(
        [
            note(3, [0, 1], 0, [1, 1], 0),
            event("grid", 1, [1, 1], json!([[-1, 4], [1, 1], 4, 4])),
            note(3, [1, 1], 1, [1, 4], 2),
            note(3, [5, 4], 2, [1, 1], 0),
        ],
        [9, 4],
    );
    let doc = Document::parse(&data).unwrap();
    let bars = nodes(doc.root(), "measure");
    assert_eq!(bars.len(), 3);
    assert_eq!(bars[1].attribute("implicit"), Some("yes"));
    assert_eq!(texts(doc.root(), "duration"), ["4", "1", "4"]);
    assert_eq!(texts(doc.root(), "beats"), ["4"]);
}

#[test]
fn parallel_inner_repeats_must_agree_on_both_boundaries_and_depth() {
    let inner = |side: &str, beat: i32, line: i32, depth: u32| {
        let mut row = event(
            &format!("nested-volta-{side}"),
            1,
            [beat, 4],
            json!([2, [], depth]),
        );
        row[3] = json!([line, 0]);
        row
    };
    let mut rows = quarters();
    rows.extend([
        event("volta-repeat-start-event", 1, [0, 1], json!([2, [], 0])),
        inner("start", 1, 3, 1),
        inner("start", 1, 8, 1),
        inner("end", 3, 8, 1),
        inner("end", 3, 3, 1),
        event("volta-repeat-end-event", 1, [1, 1], json!([2, [], 0])),
    ]);
    let data = xml(rows.clone(), [1, 1]);
    assert_eq!(
        nodes(Document::parse(&data).unwrap().root(), "repeat").len(),
        4
    );
    let mut conflict = rows.clone();
    conflict.push(inner("start", 1, 12, 2));
    rejected(conflict, "sharing a barline");
    rows.push(inner("start", 1, 12, 1));
    rejected(rows, "nested, overlapping");
}
