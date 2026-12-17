pub use ossia_ly2xml::{convert, ExportOptions};
pub use ossia_types::ErrorCode;
pub use roxmltree::Document;
use roxmltree::Node;
pub use serde_json::{json, Value};

pub fn event(kind: &str, id: u32, time: [i32; 2], fields: Value) -> Value {
    json!([kind, id, [time, [0, 1]], [1, 0], fields])
}

pub fn note(voice: u32, time: [i32; 2], step: u8, duration: [i32; 2], log: i8) -> Value {
    event(
        "note",
        voice,
        time,
        json!([
            [step, 4, [0, 1]],
            [duration, log, 0],
            false,
            false,
            false,
            [],
            false
        ]),
    )
}

pub fn quarters() -> Vec<Value> {
    (0..4)
        .map(|i| note(3, [i, 4], i as u8, [1, 4], 2))
        .collect()
}

pub fn stream(rows: impl IntoIterator<Item = Value>, end: [i32; 2]) -> String {
    with_contexts(
        [
            json!(["context", 2, 1, "Staff", ""]),
            json!(["context", 3, 2, "Voice", ""]),
        ],
        rows,
        end,
    )
}

pub fn with_contexts(
    contexts: impl IntoIterator<Item = Value>,
    rows: impl IntoIterator<Item = Value>,
    end: [i32; 2],
) -> String {
    let mut events = vec![
        json!(["metadata", "Study", "", ""]),
        json!(["context", 1, 0, "Score", ""]),
    ];
    events.extend(contexts);
    let mut rows: Vec<_> = rows.into_iter().collect();
    if !rows.iter().any(|row| row[0] == "grid" && row[2][0][0] == 0) {
        events.push(event("grid", 1, [0, 1], json!([[0, 1], [1, 1], 4, 4])));
    }
    events.append(&mut rows);
    events.push(event("end", 1, end, json!([])));
    events
        .into_iter()
        .map(|row| row.to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn xml(rows: impl IntoIterator<Item = Value>, end: [i32; 2]) -> String {
    let result = convert("", &stream(rows, end), ExportOptions::default()).unwrap();
    assert!(result.warnings.is_empty());
    String::from_utf8(result.musicxml).unwrap()
}

pub fn rejected(rows: impl IntoIterator<Item = Value>, reason: &str) {
    let error = convert("", &stream(rows, [1, 1]), ExportOptions::default()).unwrap_err();
    assert_eq!(error.code, ErrorCode::UnsupportedSource);
    assert!(error.message.contains(reason), "{error:?}");
}

pub fn nodes<'a>(root: Node<'a, 'a>, tag: &str) -> Vec<Node<'a, 'a>> {
    root.descendants().filter(|n| n.has_tag_name(tag)).collect()
}
pub fn texts<'a>(root: Node<'a, 'a>, tag: &str) -> Vec<&'a str> {
    nodes(root, tag).iter().map(|n| n.text().unwrap()).collect()
}
pub fn attrs<'a>(root: Node<'a, 'a>, tag: &str, key: &str) -> Vec<&'a str> {
    nodes(root, tag)
        .iter()
        .map(|n| n.attribute(key).unwrap())
        .collect()
}
