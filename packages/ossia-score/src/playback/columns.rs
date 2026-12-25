//! Project printed rhythm onto the performance clock without matching pitches.
use super::{engraved, timing::tempo_cursor, PerformanceTiming};
use crate::{MidiFile, ScoreLayout, SvgObject};
use ossia_types::{GeometryPage, PlaybackColumn, SelectionTarget};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy)]
struct Anchor<'a> {
    id: &'a str,
    x: f64,
    rest_length: Option<f64>,
    system: Option<(u32, usize)>,
    centered: bool,
}

fn onset(object: &SvgObject, ppqn: u64, origin: u64) -> Option<u64> {
    if let Some(note) = &object.note {
        return engraved::tick(note, ppqn, origin);
    }
    let timing = object.timing?;
    engraved::onset_tick(timing.numerator, timing.denominator, ppqn, origin)
}

fn representative<'a>(anchors: &mut [Anchor<'a>]) -> Anchor<'a> {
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
    anchors[(count - 1) / 2]
}

// Multi-measure rests are centered between barlines, not aligned to the
// onset in other voices. Project only conflicting centers in written order,
// before expansion can put different repeat passes next to one another.
fn projected_positions(printed: &[(u64, Anchor<'_>)]) -> Vec<Option<f64>> {
    let mut xs = vec![None; printed.len()];
    for (end, &(right_tick, right)) in printed.iter().enumerate() {
        if right.centered || right.system.is_none() {
            continue;
        }
        // Include the whole conflicting suffix, so moving one rest cannot
        // introduce a backwards step from an earlier centered rest.
        let mut start = end;
        while start > 0 {
            let prev = printed[start - 1].1;
            if !prev.centered || prev.system != right.system || prev.x < right.x {
                break;
            }
            start -= 1;
        }
        if start == end {
            continue;
        }
        let left = start
            .checked_sub(1)
            .map(|i| printed[i])
            .filter(|(_, a)| a.system == right.system && a.x < right.x);
        for i in start..end {
            // With no left bound on this system, the next onset is the
            // only known position that does not anticipate later music.
            xs[i] = Some(left.map_or(right.x, |(left_tick, anchor)| {
                let fraction = (printed[i].0 - left_tick) as f64 / (right_tick - left_tick) as f64;
                anchor.x + fraction * (right.x - anchor.x)
            }));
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
                system: element.system_index.map(|index| (page, index)),
                centered: kind == "MultiMeasureRest",
                x: (element.bounds.x0 + element.bounds.x1) / 2.,
                rest_length,
            });
        }
    }
    let mut visits = Vec::new();
    let printed: Vec<_> = printed
        .into_iter()
        .map(|(tick, mut anchors)| (tick, representative(&mut anchors)))
        .collect();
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
            visits.push((tick, anchor.id, x));
        }
    }
    visits.sort_by_key(|&(tick, ..)| tick);
    let mut time_at = tempo_cursor(ppqn, midi);
    let mut columns = visits
        .into_iter()
        .map(|(tick, id, x)| {
            let time = grace_times
                .get(&tick)
                .copied()
                .unwrap_or_else(|| time_at(tick).0);
            PlaybackColumn {
                start_seconds: timeline.fermatas.time(time),
                element_id: id.to_owned(),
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
