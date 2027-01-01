use super::*;
use crate::test_support::Fixture;

#[test]
fn saved_marks_keep_explicit_clears_even_when_two_versions_share_a_render() {
    let f = Fixture::new();
    let lib = &f.library;
    let id = f.doc.document_id;
    let first = f.doc.head_version_id.unwrap();
    let other = f.change("other source");
    let head = f.restore(first).unwrap().version_id;
    let key = lib
        .render_version(&f.engine, id, head, &RunContext::default())
        .unwrap()
        .render_key;
    let blank = lib.drawing(id).unwrap();
    assert!(
        lib.activate_score_memory(id, None, key.as_str(), 0, blank.clone(), &json!({}))
            .unwrap()
    );
    let mut current = blank;
    current.strokes.push(DrawingStroke {
        page: 1,
        width: 0.01,
        color: DrawingColor::Green,
        points: vec![DrawingPoint { x: 0.2, y: 0.3 }],
    });
    let saved = lib.save_drawing(id, current).unwrap();
    lib.save_score_memory(
        id,
        key.as_str(),
        &json!({"annotations":[{
            "id":"a","text":"current","targets":[{"kind":"element","elementId":"target"}],"boxes":[]
        }]}),
        false,
    )
    .unwrap();
    let client = Uuid::new_v4();
    let old = lib.version_marks(id, &key, first, client).unwrap();
    assert_eq!(old.marks, ScoreMarks::default());
    let active = lib.version_marks(id, &key, head, client).unwrap();
    assert_eq!(active.marks.strokes, saved.strokes);
    assert_eq!(active.marks.annotations[0].text, "current");
    assert_eq!(
        lib.version_marks(id, &key, other.version_id, client)
            .unwrap_err()
            .code,
        ErrorCode::Conflict
    );
    assert_eq!(lib.drawing(id).unwrap(), saved);
}
