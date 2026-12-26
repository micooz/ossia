//! Conservative rebinding of saved practice state across render revisions.
use ossia_types::{
    ContentHash, GeometryBounds, GeometryPage, ScorePlayback, SelectionAnnotation, SelectionTarget,
};
use std::collections::HashMap;

/// Hash only ordered engraved coordinates, not source offsets, labels or document IDs.
/// Keep the wire representation identical to geometryFingerprint in the viewer.
pub fn geometry_fingerprint(pages: &[GeometryPage]) -> ContentHash {
    fn bounds(b: &GeometryBounds) -> [i64; 4] {
        [b.x0, b.y0, b.x1, b.y1].map(|n| (n * 1000.0 + 0.5).floor() as i64)
    }
    let coordinates = pages
        .iter()
        .map(|page| {
            (
                page.page,
                page.view_box.as_ref().map(bounds),
                page.regions
                    .iter()
                    .map(|r| {
                        (
                            r.locator.staff_index,
                            r.locator.measure_start,
                            r.locator.measure_end,
                            bounds(&r.bounds),
                        )
                    })
                    .collect::<Vec<_>>(),
                page.elements
                    .iter()
                    .map(|e| (&e.region.element_kind, bounds(&e.bounds)))
                    .collect::<Vec<_>>(),
            )
        })
        .collect::<Vec<_>>();
    ContentHash::of(&serde_json::to_vec(&coordinates).expect("integer geometry"))
}

fn range(map: &HashMap<u32, u32>, first: u32, last: u32) -> Option<(u32, u32)> {
    let start = *map.get(&first)?;
    let len = last.checked_sub(first)?;
    if len as usize >= map.len() {
        return None;
    }
    for i in 0..=len {
        if map.get(&(first + i)) != Some(&start.checked_add(i)?) {
            return None;
        }
    }
    Some((start, start + len))
}

/// Match a full repeated visit by its ordinal index, or a single unique shifted visit.
/// Never bind one repeat pass to another merely because the measure numbers agree.
pub fn rebind_loop(
    value: &serde_json::Value,
    old: &ScorePlayback,
    new: &ScorePlayback,
    measures: &HashMap<u32, u32>,
) -> Option<serde_json::Value> {
    if value["sourceHash"].as_str()? != old.source_hash.as_str() {
        return None;
    }
    let mut result = value.clone();
    let mut endpoints = Vec::new();
    for key in ["first", "last"] {
        let [index, start, end]: [u32; 3] = serde_json::from_value(value[key].clone()).ok()?;
        let span = old.systems.get(index as usize)?;
        if (start, end) != (span.measure_start, span.measure_end) {
            return None;
        }
        let (a, b) = range(measures, start, end)?;
        let candidates = |playback: &ScorePlayback, from, to| {
            playback
                .systems
                .iter()
                .enumerate()
                .filter(|(_, s)| {
                    s.measure_start == from
                        && s.measure_end == to
                        && s.end_seconds > s.start_seconds
                })
                .map(|(i, _)| i)
                .collect::<Vec<_>>()
        };
        let before = candidates(old, start, end);
        let after = candidates(new, a, b);
        if before.len() != after.len() {
            return None;
        }
        let target = after[before.iter().position(|i| *i == index as usize)?];
        // A bar inserted before a repeat shifts the section's start as well as both endpoints.
        // Every nested pass must still refer to the same mapped section and visit.
        let old_passes = span.repeat_passes.as_deref().unwrap_or_default();
        let new_passes = new.systems[target]
            .repeat_passes
            .as_deref()
            .unwrap_or_default();
        if old_passes.len() != new_passes.len()
            || old_passes.iter().zip(new_passes).any(|(a, b)| {
                a.pass != b.pass
                    || a.count != b.count
                    || measures.get(&a.start_measure) != Some(&b.start_measure)
            })
        {
            return None;
        }
        result[key] = serde_json::json!([target, a, b]);
        endpoints.push((start, end, target));
    }
    range(measures, endpoints[0].0, endpoints[1].1)?;
    if endpoints[0].2 > endpoints[1].2 {
        return None;
    }
    result["sourceHash"] = serde_json::json!(new.source_hash);
    Some(result)
}

/// Keep marquee coordinates only on identical layouts. Pins may move to a new
/// engraved occurrence if the same source token is unique at the matching printed bar.
pub fn rebind_annotation(
    input: &SelectionAnnotation,
    old: (&[GeometryPage], &str),
    new: (&[GeometryPage], &str),
    measures: &HashMap<u32, u32>,
    compatible: bool,
) -> Option<SelectionAnnotation> {
    let mut annotation = input.clone();
    if !compatible {
        annotation.boxes.clear();
    }
    for target in &mut annotation.targets {
        match target {
            SelectionTarget::Measure { locator } => {
                (locator.measure_start, locator.measure_end) =
                    range(measures, locator.measure_start, locator.measure_end)?;
            }
            SelectionTarget::Element { .. } => {
                let (page, element) = old.0.iter().find_map(|p| {
                    p.elements
                        .iter()
                        .find(|e| e.region.target == *target)
                        .map(|e| (p, e))
                })?;
                let staff = element.region.staff_index?;
                let find_bar = |page: &GeometryPage, bounds: &GeometryBounds| {
                    let x = (bounds.x0 + bounds.x1) * 0.5;
                    let y = (bounds.y0 + bounds.y1) * 0.5;
                    let mut matches = page.regions.iter().filter(|r| {
                        r.locator.staff_index == staff
                            && r.bounds.x0 <= x
                            && x < r.bounds.x1
                            && r.bounds.y0 <= y
                            && y < r.bounds.y1
                    });
                    let m = matches.next()?;
                    matches
                        .next()
                        .is_none()
                        .then_some((m.locator.measure_start, m.locator.measure_end))
                };
                let (start, end) = find_bar(page, &element.bounds)?;
                let expected = range(measures, start, end)?;
                let span = element.region.spans.first()?;
                let token = old.1.get(span.byte_start..span.byte_end)?;
                if token.is_empty() {
                    return None;
                }
                let mut candidates = new
                    .0
                    .iter()
                    .flat_map(|p| p.elements.iter().map(move |e| (p, e)))
                    .filter(|(p, e)| {
                        e.region.staff_index == Some(staff)
                            && e.region.voice == element.region.voice
                            && e.region.element_kind == element.region.element_kind
                            && e.region
                                .spans
                                .first()
                                .and_then(|s| new.1.get(s.byte_start..s.byte_end))
                                == Some(token)
                            && find_bar(p, &e.bounds) == Some(expected)
                    });
                let (_, matched) = candidates.next()?;
                if candidates.next().is_some() {
                    return None;
                }
                *target = matched.region.target.clone();
            }
        }
    }
    Some(annotation)
}

#[cfg(test)]
#[path = "../tests/memory.rs"]
mod tests;
