use super::common::*;
fn ornament(kind: &str, time: [i32; 2], offset: i32) -> Value {
    let mut row = if kind == "note" {
        note(3, time, 1, [1, 16], 4)
    } else {
        event(kind, 3, time, json!([]))
    };
    row[2][1] = json!([offset, 16]);
    row
}

#[test]
fn an_explicit_skip_anchors_graces_without_inventing_an_attack() {
    let data = xml(
        [
            ornament("note", [0, 1], -1),
            event("skip", 3, [0, 1], json!([[[1, 4], 2, 0]])),
            note(3, [1, 4], 2, [3, 4], 1),
        ],
        [1, 1],
    );
    let doc = Document::parse(&data).unwrap();
    let notes = nodes(doc.root(), "note");
    assert_eq!(notes.len(), 3);
    assert_eq!(nodes(notes[0], "grace").len(), 1);
    assert_eq!(notes[1].attribute("print-object"), Some("no"));
    assert_eq!(nodes(notes[1], "rest").len(), 1);
    assert_eq!(texts(notes[1], "duration"), texts(doc.root(), "divisions"));
    assert_eq!(texts(doc.root(), "step"), ["D", "E"]);
}

#[test]
fn never_guess_an_anchor_across_a_gap() {
    rejected(
        [ornament("note", [0, 1], -1), note(3, [1, 4], 2, [3, 4], 1)],
        "grace group without",
    );
    rejected(
        [
            ornament("note", [0, 1], -1),
            ornament("after-grace", [0, 1], -1),
            note(3, [0, 1], 2, [1, 1], 0),
        ],
        "after-grace without",
    );
}

#[test]
fn after_grace_and_before_grace_keep_distinct_sides_of_barline() {
    let data = xml(
        [
            note(3, [0, 1], 0, [1, 1], 0),
            ornament("note", [1, 1], -2),
            ornament("after-grace", [1, 1], -2),
            ornament("note", [1, 1], -1),
            note(3, [1, 1], 1, [1, 1], 0),
        ],
        [2, 1],
    );
    let doc = Document::parse(&data).unwrap();
    let bars = nodes(doc.root(), "measure");
    assert_eq!(attrs(bars[0], "grace", "steal-time-previous"), ["0"]);
    assert_eq!(
        nodes(bars[1], "grace")[0].attribute("steal-time-previous"),
        None
    );
}

#[test]
fn metered_tie_can_end_on_the_first_grace_head_at_its_release() {
    let mut stop = event("tied-stop", 3, [1, 4], json!([[1, 4, [0, 1]]]));
    stop[2][1] = json!([-1, 16]);
    let data = xml(
        [
            note(3, [0, 1], 1, [1, 4], 2),
            event("tied-head", 3, [0, 1], json!([[1, 4, [0, 1]]])),
            ornament("note", [1, 4], -1),
            stop,
            note(3, [1, 4], 2, [3, 4], 1),
        ],
        [1, 1],
    );
    let doc = Document::parse(&data).unwrap();
    let notes = nodes(doc.root(), "note");
    assert_eq!(attrs(notes[0], "tie", "type"), ["start"]);
    assert_eq!(attrs(notes[1], "tie", "type"), ["stop"]);
    assert_eq!(nodes(notes[1], "grace").len(), 1);
    assert!(nodes(notes[2], "tie").is_empty());
}

#[test]
fn trailing_graces_keep_order_without_stealing_a_guessed_duration() {
    let rows = [
        note(3, [0, 1], 0, [1, 2], 1),
        ornament("note", [1, 2], -2),
        ornament("note", [1, 2], -1),
    ];
    let input = stream(rows, [1, 1]);
    let result = convert("", &input, ExportOptions::default()).unwrap();
    let doc = Document::parse(std::str::from_utf8(&result.musicxml).unwrap()).unwrap();
    assert_eq!(texts(doc.root(), "step"), ["C", "D", "D"]);
    assert_eq!(nodes(doc.root(), "grace").len(), 2);
    assert!(nodes(doc.root(), "grace")
        .iter()
        .all(|n| n.attribute("steal-time-previous").is_none()));
    assert_eq!(nodes(doc.root(), "forward").len(), 1);
    assert_eq!(result.warnings.len(), 1);
    assert_eq!(
        result.diagnostics[0].kind,
        ossia_types::MusicXmlWarningKind::TerminalGrace
    );
}
