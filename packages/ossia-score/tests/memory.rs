use super::*;
use ossia_types::{PlaybackRepeatPass, PlaybackSystemSpan};
use serde_json::json;

fn performance(order: &[u32]) -> ScorePlayback {
    let hash = ContentHash::of(format!("{order:?}").as_bytes());
    ScorePlayback {
        render_key: hash.clone(),
        source_hash: hash,
        duration_seconds: order.len() as f64,
        parts: vec![],
        notes: vec![],
        groups: vec![],
        columns: None,
        beats: None,
        systems: order
            .iter()
            .enumerate()
            .map(|(i, &bar)| PlaybackSystemSpan {
                repeat_passes: None,
                page: 1,
                system_index: 0,
                measure_start: bar,
                measure_end: bar,
                start_seconds: i as f64,
                end_seconds: (i + 1) as f64,
                x0: 0.,
                x1: 1.,
                y0: 0.,
                y1: 1.,
            })
            .collect(),
    }
}

#[test]
fn shift_keeps_repeated_visit_only_when_the_same_pass_survives() {
    let mut old = performance(&[1, 2, 1, 2]);
    let mut new = performance(&[1, 2, 3, 2, 3]);
    for (start, offset, score) in [(1, 0, &mut old), (2, 1, &mut new)] {
        for (index, span) in score.systems.iter_mut().skip(offset).enumerate() {
            span.repeat_passes = Some(vec![PlaybackRepeatPass {
                start_measure: start,
                pass: index / 2 + 1,
                count: 2,
            }]);
        }
    }
    let saved = json!({"active":true,"sourceHash":old.source_hash,"first":[2,1,1],"last":[3,2,2]});
    let map = HashMap::from([(1, 2), (2, 3)]);
    let rebound = rebind_loop(&saved, &old, &new, &map).unwrap();
    assert_eq!(rebound["first"], json!([3, 2, 2]));
    assert_eq!(rebound["last"], json!([4, 3, 3]));
    assert_eq!(rebound["sourceHash"], json!(new.source_hash));
    new.systems[4].repeat_passes.as_mut().unwrap()[0].pass = 1;
    assert!(rebind_loop(&saved, &old, &new, &map).is_none());
    new.systems.pop();
    assert!(rebind_loop(&saved, &old, &new, &map).is_none());
}

#[test]
fn reject_holes_and_invalid_endpoints_even_if_outer_bars_still_match() {
    let old = performance(&[1, 2, 3]);
    let new = performance(&[2, 3, 4]);
    let mut saved = json!({"sourceHash":old.source_hash,"first":[0,1,1],"last":[2,3,3]});
    let mut map = HashMap::from([(1, 2), (3, 4)]);
    assert!(rebind_loop(&saved, &old, &new, &map).is_none());
    map.insert(2, 3);
    assert!(rebind_loop(&saved, &old, &new, &map).is_some());
    saved["first"] = json!([999, 1, 1]);
    assert!(rebind_loop(&saved, &old, &new, &map).is_none());
}

#[test]
fn shifted_measure_pin_drops_marquee_after_reflow() {
    let annotation:SelectionAnnotation=serde_json::from_value(json!({
        "id":"test","text":"Practice here",
        "targets":[{"kind":"measure","locator":{"staffIndex":1,"measureStart":2,"measureEnd":3,"voice":null}}],
        "boxes":[{"page":1,"bounds":{"x0":2,"x1":3,"y0":2,"y1":3},"pin":true}]
    })).unwrap();
    let mut map = HashMap::from([(2, 5), (3, 6)]);
    let pin = rebind_annotation(&annotation, (&[], ""), (&[], ""), &map, false).unwrap();
    assert!(pin.boxes.is_empty());
    let SelectionTarget::Measure { locator } = &pin.targets[0] else {
        panic!()
    };
    assert_eq!(
        (
            locator.measure_start,
            locator.measure_end,
            locator.staff_index
        ),
        (5, 6, 1)
    );
    map.remove(&2);
    assert!(rebind_annotation(&annotation, (&[], ""), (&[], ""), &map, true).is_none());
}
