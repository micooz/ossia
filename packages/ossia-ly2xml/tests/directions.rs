use super::common::*;

#[test]
fn octave_lines_switch_at_the_barline_without_transposing_pitch() {
    let data = xml(
        [
            event("ottava", 2, [0, 1], json!([2])),
            note(3, [0, 1], 0, [1, 1], 0),
            event("ottava", 2, [1, 1], json!([-1])),
            note(3, [1, 1], 0, [1, 1], 0),
        ],
        [2, 1],
    );
    let doc = Document::parse(&data).unwrap();
    let bars = nodes(doc.root(), "measure");
    assert_eq!(attrs(bars[0], "octave-shift", "type"), ["down", "stop"]);
    assert_eq!(attrs(bars[1], "octave-shift", "type"), ["up", "stop"]);
    assert_eq!(
        attrs(doc.root(), "octave-shift", "size"),
        ["15", "15", "8", "8"]
    );
    assert_eq!(texts(doc.root(), "octave"), ["4", "4"]);
}

#[test]
fn page_break_wins_over_system_break_and_mid_bar_break_is_reported() {
    let input = stream(
        [
            note(3, [0, 1], 0, [2, 1], -1),
            event("system-break", 1, [1, 2], json!([])),
            event("page-break", 1, [1, 1], json!([])),
            event("system-break", 1, [1, 1], json!([])),
        ],
        [2, 1],
    );
    let result = convert("", &input, ExportOptions::default()).unwrap();
    let doc = Document::parse(std::str::from_utf8(&result.musicxml).unwrap()).unwrap();
    assert_eq!(attrs(doc.root(), "print", "new-page"), ["yes"]);
    assert_eq!(result.warnings.len(), 1);
}
