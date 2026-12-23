use super::common::*;

#[test]
fn distinguish_ornaments_from_performance_marks_and_techniques() {
    for (name, group, tag) in [
        ("prall", "ornaments", "inverted-mordent"),
        ("mordent", "ornaments", "mordent"),
        ("reverseturn", "ornaments", "inverted-turn"),
        ("prallprall", "ornaments", "shake"),
        ("stopped", "technical", "stopped"),
        ("thumb", "technical", "thumb-position"),
        ("snappizzicato", "technical", "snap-pizzicato"),
        ("longfermata", "notations", "fermata"),
    ] {
        let data = xml(
            [
                note(3, [0, 1], 0, [1, 1], 0),
                event("articulation-event", 3, [0, 1], json!([name])),
            ],
            [1, 1],
        );
        let doc = Document::parse(&data).unwrap();
        assert_eq!(nodes(nodes(doc.root(), group)[0], tag).len(), 1);
    }
}

#[test]
fn chord_fingering_follows_its_head_and_is_not_repeated_on_the_tie() {
    let mut head = note(3, [3, 4], 2, [1, 2], 1);
    head[4][5] = json!([["fingering-event", 0, "3", ""]]);
    let data = xml([note(3, [3, 4], 0, [1, 2], 1), head], [5, 4]);
    let doc = Document::parse(&data).unwrap();
    assert_eq!(texts(doc.root(), "fingering"), ["3"]);
    assert_eq!(texts(nodes(doc.root(), "note")[1], "fingering"), ["3"]);
}

#[test]
fn unresolved_spanners_report_source_positions_instead_of_dangling_xml() {
    let input = stream(
        [
            note(3, [0, 1], 0, [1, 1], 0),
            event("glissando", 3, [0, 1], json!([])),
            event("trill-span-event", 3, [0, 1], json!([1])),
        ],
        [1, 1],
    );
    let result = convert("c'1", &input, ExportOptions::default()).unwrap();
    assert_eq!(result.diagnostics.len(), 2);
    for d in &result.diagnostics {
        assert_eq!(d.diagnostic.position.as_ref().unwrap().line, 1);
    }
    let root = Document::parse(std::str::from_utf8(&result.musicxml).unwrap()).unwrap();
    assert!(nodes(root.root(), "glissando").is_empty());
    assert!(nodes(root.root(), "wavy-line").is_empty());
}

#[test]
fn restarting_a_trill_closes_the_previous_line_before_the_last_single_note_trill() {
    let data = xml(
        [
            note(3, [0, 1], 0, [1, 2], 1),
            event("trill-span-event", 3, [0, 1], json!([-1])),
            note(3, [1, 2], 1, [1, 2], 1),
            event("trill-span-event", 3, [1, 2], json!([-1])),
        ],
        [1, 1],
    );
    let doc = Document::parse(&data).unwrap();
    let notes = nodes(doc.root(), "note");
    assert_eq!(attrs(notes[0], "wavy-line", "type"), ["start"]);
    assert_eq!(
        attrs(notes[1], "wavy-line", "type"),
        ["stop", "start", "stop"]
    );
}

#[test]
fn ornament_on_a_spacer_follows_the_only_simultaneous_head_on_its_staff() {
    let rows = [
        json!(["context", 4, 2, "Voice", ""]),
        json!(["context", 5, 1, "Staff", ""]),
        json!(["context", 6, 5, "Voice", ""]),
        event("skip", 4, [0, 1], json!([[[1, 1], 0, 0]])),
        event("articulation-event", 4, [0, 1], json!(["trill", 1])),
        note(3, [0, 1], 6, [1, 1], 0),
        note(6, [0, 1], 0, [1, 1], 0),
    ];
    let data = xml(rows.clone(), [1, 1]);
    let doc = Document::parse(&data).unwrap();
    let notes = nodes(doc.root(), "note");
    assert_eq!(nodes(notes[0], "trill-mark").len(), 1);
    assert!(nodes(notes[1], "trill-mark").is_empty());

    let mut chord = rows.to_vec();
    chord.push(note(3, [0, 1], 4, [1, 1], 0));
    let report = convert("", &stream(chord, [1, 1]), ExportOptions::default()).unwrap();
    assert_eq!(report.warnings.len(), 1);
    assert!(!String::from_utf8(report.musicxml)
        .unwrap()
        .contains("trill-mark"));
}
