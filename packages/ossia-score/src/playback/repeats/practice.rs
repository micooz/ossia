use super::{engraved, order, seconds_at, MeasureTime, Plan, Visits};
use crate::{MidiFile, ScoreIndex, ScoreLayout};
use ossia_types::{GeometryPage, PlaybackSystemSpan};
use std::collections::{HashMap, HashSet};

/// A folded MIDI can follow the page once even when parallel staves disagree
/// on volta endings. Verify that clock without inferring any repeat jumps.
fn follows_printed_time(layout: &ScoreLayout, midi: &MidiFile, ppqn: u64, origin: u64) -> bool {
    let mut attacks = HashSet::new();
    let mut end = 0;
    for object in layout.pages.iter().flat_map(|page| &page.objects) {
        if object.hit_only {
            continue;
        }
        if let Some(note) = &object.note {
            if let Some(tick) = engraved::tick(note, ppqn, origin) {
                if note.pitch.fract() == 0. && (0. ..=127.).contains(&note.pitch) {
                    attacks.insert((tick, note.pitch as u8));
                }
            }
            if note.grace_numerator != 0 {
                continue;
            }
        } else if !matches!(object.kind.as_str(), "Rest" | "MultiMeasureRest") {
            continue;
        }
        let Some(time) = object.timing else { continue };
        let start = engraved::moment_ticks(time.numerator.into(), time.denominator, ppqn);
        let duration = engraved::moment_ticks(
            time.duration_numerator.into(),
            time.duration_denominator,
            ppqn,
        );
        if let Some((start, duration)) = start.zip(duration) {
            end = end.max(start.saturating_add(duration));
        }
    }
    let mut notes = midi.tracks.iter().flat_map(|track| &track.notes).peekable();
    end.checked_add(origin) == Some(midi.end_tick)
        && notes.peek().is_some()
        && notes.all(|note| attacks.contains(&(note.time, note.note)))
}

/// Anchor barlines to rhythmic objects in the same printed column. A change of
/// clef or key can occupy an empty column without advancing musical time.
fn printed_bars(
    index: &ScoreIndex,
    layout: &ScoreLayout,
    pages: &[GeometryPage],
    ppqn: u64,
    origin: u64,
) -> Option<Vec<(u64, PlaybackSystemSpan)>> {
    let mut bars = Vec::new();
    let jianpu = crate::is_jianpu_source(index.source());
    for page in &layout.pages {
        let geometry = pages.iter().find(|p| p.page == page.page)?;
        let systems: HashMap<_, _> = geometry
            .elements
            .iter()
            .filter(|e| {
                matches!(
                    e.region.element_kind.as_deref(),
                    Some("NoteHead" | "TabNoteHead" | "Rest" | "MultiMeasureRest")
                )
            })
            .flat_map(|e| e.graphic_ids.iter().map(move |id| (id, e.system_index)))
            .collect();
        let events = page
            .objects
            .iter()
            .filter_map(|object| {
                if object.hit_only || object.note.as_ref().is_some_and(|n| n.grace_numerator != 0) {
                    return None;
                }
                let system = (*systems.get(object.graphic_id.as_ref()?)?)?;
                let time = object.timing?;
                let tick = engraved::moment_ticks(time.numerator.into(), time.denominator, ppqn)?
                    .checked_add(origin)?;
                Some((system, object.bbox.center().0, tick))
            })
            .collect::<Vec<_>>();
        let padding = if jianpu { 0. } else { 1.2 * page.staff_space };
        for col in layout.columns.iter().filter(|c| c.page == page.page) {
            let Some(&(_, x, tick)) = events
                .iter()
                .filter(|(system, x, _)| *system == col.system_index && *x >= col.x0 && *x < col.x1)
                .min_by(|a, b| a.2.cmp(&b.2).then_with(|| a.1.total_cmp(&b.1)))
            else {
                continue;
            };
            if bars.last().is_some_and(|(prev, _)| *prev >= tick) {
                return None;
            }
            let system = page.systems.get(col.system_index)?;
            let measure = u32::try_from(bars.len() + 1).ok()?;
            bars.push((
                tick,
                PlaybackSystemSpan {
                    page: page.page,
                    system_index: col.system_index,
                    measure_start: measure,
                    measure_end: measure,
                    repeat_passes: None,
                    start_seconds: 0.,
                    end_seconds: 0.,
                    x0: x,
                    x1: col.x1,
                    y0: system.top - padding,
                    y1: system.bot + padding,
                },
            ));
        }
    }
    if bars.first()?.0 != origin {
        return None;
    }
    bars[0].0 = 0;
    Some(bars)
}

impl Plan {
    /// Lift section visits to printed bars. Reject any jump inside a bar.
    pub(super) fn bar_order(&self, starts: &[u64]) -> Option<Vec<order::Visit>> {
        let mut boundaries = self
            .printed
            .iter()
            .map(|section| starts.binary_search(&section.start).ok())
            .collect::<Option<Vec<_>>>()?;
        boundaries.push(starts.len());
        let mut result = Vec::new();
        for visit in &self.order {
            let mut passes = visit.passes.clone();
            for pass in &mut passes {
                let first = *boundaries.get(pass.start_measure.checked_sub(1)? as usize)?;
                pass.start_measure = u32::try_from(first + 1).ok()?;
            }
            let bars = boundaries[visit.bar]..boundaries[visit.bar + 1];
            if result.len().checked_add(bars.len())? > 65_536 {
                return None;
            }
            result.extend(bars.map(|bar| order::Visit {
                bar,
                passes: passes.clone(),
            }));
        }
        Some(result)
    }
}

/// Project printed bars through verified repeat visits, including separate endings.
/// Never split a loop at an unverified mid-bar jump.
pub(in crate::playback) fn practice_grid(
    index: &ScoreIndex,
    layout: &ScoreLayout,
    pages: &[GeometryPage],
    midi: &MidiFile,
    ppqn: u64,
    visits: Option<&Visits>,
) -> Option<(Vec<PlaybackSystemSpan>, Vec<MeasureTime>)> {
    let origin = engraved::midi_origin(index, layout, ppqn);
    if visits.is_none()
        && index.source().contains(r"\repeat")
        && !follows_printed_time(layout, midi, ppqn, origin)
    {
        return None;
    }
    let bars = printed_bars(index, layout, pages, ppqn, origin)?;
    let performed = if let Some(visits) = visits {
        let starts = bars.iter().map(|b| b.0).collect::<Vec<_>>();
        let order = visits.plan.bar_order(&starts)?;
        let mut result = Vec::with_capacity(order.len());
        let mut tick = 0u64;
        for visit in order {
            let (start, span) = &bars[visit.bar];
            let end = starts
                .get(visit.bar + 1)
                .copied()
                .unwrap_or(visits.midi.end_tick);
            let mut span = span.clone();
            span.repeat_passes = (!visit.passes.is_empty()).then_some(visit.passes);
            result.push((tick, span));
            tick = tick.checked_add(end.checked_sub(*start)?)?;
        }
        result
    } else {
        bars
    };
    let mut spans = Vec::new();
    let mut times = Vec::new();
    for (i, (start, span)) in performed.iter().enumerate() {
        let end = performed.get(i + 1).map_or(midi.end_tick, |b| b.0);
        if end <= *start {
            return None;
        }
        let mut span = span.clone();
        span.start_seconds = seconds_at(*start, ppqn, midi);
        span.end_seconds = seconds_at(end, ppqn, midi);
        // An invisible barline can change the meter inside one selectable column.
        let mut tick = *start;
        while tick < end {
            let next = midi.time_signatures.partition_point(|s| s.tick <= tick);
            let signature = next.checked_sub(1)?;
            let stop = midi
                .time_signatures
                .get(next)
                .map_or(end, |s| end.min(s.tick));
            times.push(MeasureTime {
                start_tick: tick,
                end_tick: stop,
                signature,
                measure: span.measure_start,
                start_seconds: seconds_at(tick, ppqn, midi),
                end_seconds: seconds_at(stop, ppqn, midi),
            });
            tick = stop;
        }
        spans.push(span);
    }
    Some((spans, times))
}
