use super::{engraved, order, Plan};
use crate::{index::Syntax, ScoreIndex, ScoreLayout};
use std::{collections::BTreeMap, ops::Range};

/// Resolve explicit repeat bodies and endings independently of measure numbers.
pub(super) fn plan(
    index: &ScoreIndex,
    layout: &ScoreLayout,
    ppqn: u64,
    end: u64,
    mode: order::MidiOrder,
) -> Option<Plan> {
    let syntax = Syntax::new(index.source());
    if syntax.malformed {
        return None;
    }
    let origin = engraved::midi_origin(index, layout, ppqn);
    let mut events = BTreeMap::new();
    for object in layout.pages.iter().flat_map(|page| &page.objects) {
        if object.hit_only
            || !matches!(
                object.kind.as_str(),
                "NoteHead" | "TabNoteHead" | "Rest" | "MultiMeasureRest"
            )
            || object
                .note
                .as_ref()
                .is_some_and(|note| note.grace_numerator != 0)
        {
            continue;
        }
        let (Some(span), Some(time)) = (&object.span, object.timing) else {
            continue;
        };
        let Some(start) = engraved::moment_ticks(time.numerator.into(), time.denominator, ppqn)
            .and_then(|tick| tick.checked_add(origin))
        else {
            continue;
        };
        let Some(len) = engraved::moment_ticks(
            time.duration_numerator.into(),
            time.duration_denominator,
            ppqn,
        ) else {
            continue;
        };
        let ticks = start..start.checked_add(len)?;
        if events
            .insert(span.byte_start, ticks.clone())
            .is_some_and(|old| old != ticks)
        {
            return None;
        }
    }
    let bounds = |bytes: Range<usize>| {
        let mut ticks = events.range(bytes).map(|(_, range)| range);
        let mut result = ticks.next()?.clone();
        for tick in ticks {
            result.start = result.start.min(tick.start);
            result.end = result.end.max(tick.end);
        }
        Some(result)
    };
    let mut repeats = BTreeMap::new();
    for (i, token) in syntax.tokens.iter().enumerate() {
        if token.command() != Some("repeat") {
            continue;
        }
        let (sections, order) = order::sections(&syntax, i)?;
        let ranges = sections
            .into_iter()
            .map(bounds)
            .collect::<Option<Vec<_>>>()?;
        let start = ranges.first()?.start;
        let entry = (ranges, order);
        if let Some(previous) = repeats.get(&start) {
            if previous == &entry || shares_first_pass(&entry, previous) {
                continue;
            }
            if !shares_first_pass(previous, &entry) {
                return None;
            }
        }
        repeats.insert(start, entry);
    }
    if repeats.is_empty() {
        return None;
    }
    let mut plan = Plan::default();
    let mut cursor = 0;
    for (start, (ranges, order)) in repeats {
        if start > cursor {
            plan.once(cursor..start);
            cursor = start;
        }
        let base = plan.printed.len();
        for range in ranges {
            if range.start != cursor || range.end <= range.start {
                return None;
            }
            cursor = range.end;
            plan.printed.push(range);
        }
        for mut visit in order {
            visit.bar += base;
            for pass in &mut visit.passes {
                pass.start_measure = pass.start_measure.checked_add(u32::try_from(base).ok()?)?;
            }
            plan.order.push(visit);
        }
        if plan.order.len() > 65_536 {
            return None;
        }
    }
    let performed = plan.order.iter().try_fold(0u64, |sum, visit| {
        let range = &plan.printed[visit.bar];
        sum.checked_add(range.end - range.start)
    })?;
    let tail = end.checked_sub(match mode {
        order::MidiOrder::Folded => cursor,
        order::MidiOrder::Unfolded => performed,
    })?;
    let printed_end = cursor.checked_add(tail)?;
    // Matching attacks may simply be two consecutive identical written phrases.
    if events.values().any(|event| event.end > printed_end) {
        return None;
    }
    if tail > 0 {
        plan.once(cursor..printed_end);
    }
    Some(plan)
}

type Repeat = (Vec<Range<u64>>, Vec<order::Visit>);

/// MusicXML may put ending brackets on only one staff. A plain repeat
/// on another staff must span exactly the body and the first ending.
fn shares_first_pass(plain: &Repeat, bracketed: &Repeat) -> bool {
    let ([whole], [body, first, second]) = (plain.0.as_slice(), bracketed.0.as_slice()) else {
        return false;
    };
    plain.1.len() == 2
        && bracketed.1.iter().map(|visit| visit.bar).eq([0, 1, 0, 2])
        && whole.start == body.start
        && body.end == first.start
        && whole.end == first.end
        && first.end == second.start
}

#[cfg(test)]
#[path = "../../../tests/playback/repeats/sections.rs"]
mod tests;
