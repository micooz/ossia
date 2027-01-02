use super::*;
use serde_json::json;

fn score(notes: &[(&str, &str)], strokes: &[(u32, u8)]) -> ScoreMarks {
    serde_json::from_value(json!({
        "annotations":notes.iter().map(|(id,text)|json!({"id":id,"text":text})).collect::<Vec<_>>(),
        "strokes":strokes.iter().map(|(page,x)|json!({"page":page,"width":0.01,"points":[{"x":f64::from(*x)/10.0,"y":0.5}]})).collect::<Vec<_>>()
    })).unwrap()
}

#[test]
fn both_delete_edit_directions_and_competing_edits_retain_both_sides() {
    let base = score(&[("x", "start")], &[]);
    for (ours, theirs) in [
        (None, Some("theirs")),
        (Some("ours"), None),
        (Some("ours"), Some("theirs")),
    ] {
        let mut local = score(&[("a", "new")], &[]);
        let mut remote = score(&[("b", "also new")], &[]);
        if let Some(text) = ours {
            local
                .annotations
                .extend(score(&[("x", text)], &[]).annotations);
        }
        if let Some(text) = theirs {
            remote
                .annotations
                .extend(score(&[("x", text)], &[]).annotations);
        }
        let mut conflicts = vec![];
        let merged = merge(&base, &local, &remote, &mut conflicts);
        assert_eq!(merged.annotations.len(), 2 + usize::from(theirs.is_some()));
        assert_eq!(conflicts.len(), 1);
        let Conflict::Annotation { local, remote, .. } = &conflicts[0] else {
            panic!()
        };
        assert_eq!(local.as_ref().map(|a| a.text.as_str()), ours);
        assert_eq!(remote.as_ref().map(|a| a.text.as_str()), theirs);
    }
}

#[test]
fn concurrent_clear_or_erase_keeps_all_unseen_additions_including_duplicates() {
    let base = score(&[], &[(1, 1), (1, 2)]);
    let appended = score(&[], &[(1, 1), (1, 2), (1, 1), (1, 1)]);
    for edit in [vec![], vec![(1, 2)], vec![(1, 3), (1, 4)]] {
        let edited = score(&[], &edit);
        for (a, b) in [(&edited, &appended), (&appended, &edited)] {
            let mut conflicts = vec![];
            let merged = merge(&base, a, b, &mut conflicts);
            let mut expected = edit.clone();
            expected.extend([(1, 1), (1, 1)]);
            assert_eq!(merged, score(&[], &expected));
            assert!(conflicts.is_empty());
        }
    }
}

#[test]
fn competing_erases_only_conflict_on_the_affected_page() {
    let mut conflicts = vec![];
    let result = merge(
        &score(&[], &[(1, 1), (2, 2)]),
        &score(&[], &[(1, 4), (2, 2), (2, 5)]),
        &score(&[], &[(1, 3), (2, 2), (2, 6)]),
        &mut conflicts,
    );
    assert_eq!(result, score(&[], &[(1, 3), (2, 2), (2, 6), (2, 5)]));
    assert!(matches!(
        conflicts.as_slice(),
        [Conflict::Drawing { page: 1, .. }]
    ));
}

#[test]
fn reviewing_an_earlier_clear_preserves_subsequent_strokes_and_other_pages() {
    let mut marks = score(&[("one", "untouched")], &[(1, 2), (1, 3), (2, 4)]);
    let decision = Conflict::Drawing {
        id: Uuid::new_v4(),
        page: 1,
        local: vec![],
        remote: score(&[], &[(1, 2)]).strokes,
    };
    let mut conflicts = vec![];
    decision.restore(&mut marks, &mut conflicts);
    assert!(conflicts.is_empty());
    assert_eq!(marks, score(&[("one", "untouched")], &[(1, 3), (2, 4)]));
}
