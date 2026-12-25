//! Project printed rhythm onto the performance clock without matching pitches.
use super::{engraved, timing::tempo_cursor, PerformanceTiming};
use crate::{MidiFile, ScoreLayout, SvgObject};
use ossia_types::{GeometryPage, PlaybackColumn, SelectionTarget};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy)]
struct Anchor<'a> {
    id: &'a str,
    graphic_id: Option<&'a str>,
    half_width: f64,
    x: f64,
    rest_length: Option<f64>,
    system: Option<(u32, usize)>,
    projectable: bool,
}

fn onset(object: &SvgObject, ppqn: u64, origin: u64) -> Option<u64> {
    if let Some(note) = &object.note {
        return engraved::tick(note, ppqn, origin);
    }
    let timing = object.timing?;
    engraved::onset_tick(timing.numerator, timing.denominator, ppqn, origin)
}

fn representative<'a>(anchors: &mut [Anchor<'a>], next: Option<Anchor<'a>>) -> Anchor<'a> {
    // Prefer a known system when a voice is missing layout metadata.
    // Prefer noteheads to rests and subdivisions to centered whole-bar rests.
    // The median selects actual ink even when seconds displace chord heads.
    anchors.sort_by(|a, b| {
        b.system
            .is_some()
            .cmp(&a.system.is_some())
            .then_with(|| a.rest_length.partial_cmp(&b.rest_length).unwrap())
            .then_with(|| a.x.total_cmp(&b.x))
            .then_with(|| a.id.cmp(b.id))
    });
    let count = anchors.partition_point(|a| {
        a.system.is_some() == anchors[0].system.is_some() && a.rest_length == anchors[0].rest_length
    });
    let median = anchors[(count - 1) / 2];
    // In a displaced chord the median can already overlap the next
    // attack. Prefer an equally ranked head to its left in that case.
    if let Some(next) =
        next.filter(|n| n.system.is_some() && n.system == median.system && n.x <= median.x)
    {
        if let Some(head) = anchors[..count]
            .iter()
            .rev()
            .find(|a| a.system == next.system && a.x < next.x)
        {
            return *head;
        }
    }
    median
}

// A centered rest can sit beyond its onset. An anticipated grace can
// sound before an intervening voice printed to its left. Interpolate
// only conflicting runs between fixed attacks, before unfolding repeats.
fn projected_positions(printed: &[(u64, Anchor<'_>)]) -> Vec<Option<f64>> {
    let mut xs = vec![None; printed.len()];
    let mut start = 0;
    while start < printed.len() {
        let first = printed[start].1;
        if !first.projectable || first.system.is_none() {
            start += 1;
            continue;
        }
        let mut end = start + 1;
        while end < printed.len()
            && printed[end].1.projectable
            && printed[end].1.system == first.system
        {
            end += 1;
        }
        let left = start
            .checked_sub(1)
            .map(|i| printed[i])
            .filter(|(_, a)| a.system == first.system);
        let right = printed
            .get(end)
            .copied()
            .filter(|(_, a)| a.system == first.system);
        // Redistribute the whole run if its centers are out of order.
        let ordered = left
            .iter()
            .chain(&printed[start..end])
            .chain(right.iter())
            .map(|(_, a)| a.x)
            .is_sorted();
        if !ordered {
            for i in start..end {
                xs[i] = match (left, right) {
                    (Some((lo, a)), Some((hi, b))) if a.x < b.x => {
                        let weight = (printed[i].0 - lo) as f64 / (hi - lo) as f64;
                        Some(a.x + weight * (b.x - a.x))
                    }
                    (None, Some((_, b))) => Some(printed[i].1.x.min(b.x)),
                    (Some((_, a)), None) => Some(printed[i].1.x.max(a.x)),
                    _ => None,
                };
            }
        }
        start = end;
    }
    // Staggered chord heads and different glyph widths can reverse the
    // centers of adjacent columns. Order the centers within overlapping
    // ink only. Never pull a column across a break or a disjoint glyph.
    for i in 1..printed.len() {
        let prev = printed[i - 1].1;
        let curr = printed[i].1;
        if curr.system.is_none() || curr.system != prev.system {
            continue;
        }
        let left = xs[i - 1].unwrap_or(prev.x);
        let right = xs[i].unwrap_or(curr.x);
        if right < left && left <= curr.x + curr.half_width {
            xs[i] = Some(left);
        }
    }
    xs
}

pub(super) fn build(
    layout: &ScoreLayout,
    pages: &[GeometryPage],
    midi: &MidiFile,
    ppqn: u64,
    origin: u64,
    timeline: &PerformanceTiming,
    grace_times: &HashMap<u64, f64>,
) -> Vec<PlaybackColumn> {
    let objects = layout
        .pages
        .iter()
        .flat_map(|page| &page.objects)
        .filter(|object| !object.hit_only)
        .filter_map(|object| Some((object.graphic_id.as_deref()?, object)))
        .collect::<HashMap<_, _>>();
    let mut counts = HashMap::new();
    for element in pages.iter().flat_map(|page| &page.elements) {
        if let SelectionTarget::Element { element_id } = &element.region.target {
            *counts.entry(element_id).or_insert(0usize) += 1;
        }
    }
    let mut printed = BTreeMap::<u64, Vec<Anchor<'_>>>::new();
    for (page, element) in pages
        .iter()
        .flat_map(|page| page.elements.iter().map(move |el| (page.page, el)))
    {
        let SelectionTarget::Element { element_id } = &element.region.target else {
            continue;
        };
        let Some(kind @ ("NoteHead" | "TabNoteHead" | "Rest" | "MultiMeasureRest")) =
            element.region.element_kind.as_deref()
        else {
            continue;
        };
        // Shared stems, beams and scripts do not determine the head's time.
        for object in element
            .graphic_ids
            .iter()
            .filter_map(|id| objects.get(id.as_str()))
            .filter(|o| o.kind == kind)
        {
            let Some(tick) = onset(object, ppqn, origin) else {
                continue;
            };
            let rest_length = object
                .timing
                .filter(|t| {
                    t.duration_denominator != 0 && matches!(kind, "Rest" | "MultiMeasureRest")
                })
                .map(|t| t.duration_numerator as f64 / t.duration_denominator as f64);
            printed.entry(tick).or_default().push(Anchor {
                id: element_id,
                graphic_id: object
                    .graphic_id
                    .as_deref()
                    .filter(|_| counts[element_id] > 1),
                half_width: (element.bounds.x1 - element.bounds.x0) / 2.,
                system: element.system_index.map(|index| (page, index)),
                projectable: kind == "MultiMeasureRest"
                    || object
                        .note
                        .as_ref()
                        .is_some_and(|note| note.grace_numerator < 0),
                x: (element.bounds.x0 + element.bounds.x1) / 2.,
                rest_length,
            });
        }
    }
    let mut visits = Vec::new();
    let mut chosen = Vec::with_capacity(printed.len());
    let mut next = None;
    for (tick, mut anchors) in printed.into_iter().rev() {
        let anchor = representative(&mut anchors, next);
        chosen.push((tick, anchor));
        next = Some(anchor);
    }
    chosen.reverse();
    let printed = chosen;
    let xs = projected_positions(&printed);
    for ((written, anchor), x) in printed.into_iter().zip(xs) {
        let offsets = timeline
            .visits
            .as_ref()
            .map_or(&[0][..], |v| v.offsets.at(written));
        for offset in offsets {
            let Some(tick) = written.checked_add(*offset) else {
                continue;
            };
            visits.push((tick, anchor, x));
        }
    }
    visits.sort_by_key(|&(tick, ..)| tick);
    let mut time_at = tempo_cursor(ppqn, midi);
    let mut columns = visits
        .into_iter()
        .map(|(tick, anchor, x)| {
            let time = grace_times
                .get(&tick)
                .copied()
                .unwrap_or_else(|| time_at(tick).0);
            PlaybackColumn {
                start_seconds: timeline.fermatas.time(time),
                element_id: anchor.id.to_owned(),
                graphic_id: anchor.graphic_id.map(str::to_owned),
                x,
            }
        })
        .collect::<Vec<_>>();
    columns.sort_by(|a, b| a.start_seconds.total_cmp(&b.start_seconds));
    // Parallel grace notes with different written durations can land on
    // the same beat. Keep the first printed column for that visit.
    columns.dedup_by(|a, b| a.start_seconds == b.start_seconds);
    columns
}

#[cfg(test)]
#[path = "../../tests/playback/columns.rs"]
mod tests;
