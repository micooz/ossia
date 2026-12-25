use super::{order, sections};
use crate::playback::{Fermatas, MeasureTime};
use crate::{ScoreIndex, ScoreLayout};
use ossia_types::ScorePlayback;

fn sequence(
    index: &ScoreIndex,
    layout: &ScoreLayout,
    times: &[MeasureTime],
    ppqn: u64,
    systems: &[ossia_types::PlaybackSystemSpan],
    irregular: bool,
) -> Option<Vec<order::Visit>> {
    if systems.len() != times.len()
        || systems
            .iter()
            .zip(times)
            .any(|(s, t)| s.measure_start != t.measure || s.measure_end != t.measure)
    {
        return None;
    }
    if irregular {
        let plan = sections::plan(
            index,
            layout,
            ppqn,
            times.last()?.end_tick,
            order::MidiOrder::Folded,
        )?;
        let starts = times.iter().map(|time| time.start_tick).collect::<Vec<_>>();
        return plan.bar_order(&starts);
    }
    let onsets = super::printed_onsets(index, layout, times, ppqn)?;
    order::parse(index, times.len(), order::MidiOrder::Folded, Some(&onsets))
}

/// Use MIDI ticks directly, preserving the original performance tempo map.
pub(in crate::playback) fn tick_runs(
    index: &ScoreIndex,
    layout: &ScoreLayout,
    times: &[MeasureTime],
    ppqn: u64,
    spans: &[ossia_types::PlaybackSystemSpan],
    end_tick: u64,
    irregular: bool,
) -> Option<Vec<std::ops::Range<u64>>> {
    let order = sequence(index, layout, times, ppqn, spans, irregular)?;
    let runs = order
        .chunk_by(|a, b| a.bar + 1 == b.bar)
        .map(|run| {
            let first = run[0].bar;
            let end = times
                .get(first + run.len())
                .map_or(end_tick, |bar| bar.start_tick);
            times[first].start_tick..end
        })
        .collect::<Vec<_>>();
    Some(runs)
}

/// Repeat the finished performance so that ornaments, pedal releases, holds
/// and all simultaneous staves share the same jumps as the playhead.
pub(in crate::playback) fn expand(
    index: &ScoreIndex,
    layout: &ScoreLayout,
    times: &[MeasureTime],
    ppqn: u64,
    fermatas: &Fermatas,
    playback: &mut ScorePlayback,
    irregular: bool,
) {
    let Some(order) = sequence(index, layout, times, ppqn, &playback.systems, irregular) else {
        return;
    };
    let mut systems = Vec::with_capacity(order.len());
    let mut notes = Vec::new();
    let mut groups = Vec::new();
    let mut columns = Vec::new();
    let mut beats = Vec::new();
    let mut cursor = 0.;
    let boundary = |bar: usize| {
        times.get(bar).map_or(playback.duration_seconds, |time| {
            fermatas.time(time.start_seconds)
        })
    };
    // Keep ties and sustained notes intact within each continuous run. A jump
    // ends any sound still ringing at the right edge.
    for run in order.chunk_by(|a, b| a.bar + 1 == b.bar) {
        let start = boundary(run[0].bar);
        let end = boundary(run[0].bar + run.len());
        if end <= start {
            return;
        }
        let shift = |time: f64| cursor + (time - start);
        for visit in run {
            let mut span = playback.systems[visit.bar].clone();
            span.start_seconds = shift(boundary(visit.bar));
            span.end_seconds = shift(boundary(visit.bar + 1));
            span.repeat_passes = (!visit.passes.is_empty()).then(|| visit.passes.clone());
            systems.push(span);
        }
        let source = &playback.notes;
        let left = source.partition_point(|n| n.start_seconds < start);
        let right = source.partition_point(|n| n.start_seconds < end);
        for note in &source[left..right] {
            let mut note = note.clone();
            note.duration_seconds = note.duration_seconds.min(end - note.start_seconds);
            note.start_seconds = shift(note.start_seconds);
            notes.push(note);
        }
        let source = &playback.groups;
        let left = source.partition_point(|g| g.start_seconds < Some(start));
        let right = source.partition_point(|g| g.start_seconds < Some(end));
        for group in &source[left..right] {
            let Some(time) = group.start_seconds else {
                continue;
            };
            let mut group = group.clone();
            group.start_seconds = Some(shift(time));
            group.duration_seconds = group.duration_seconds.map(|d| d.min(end - time));
            group.playhead_seconds = group.playhead_seconds.map(|s| shift(s.clamp(start, end)));
            groups.push(group);
        }
        if let Some(source) = &playback.columns {
            let left = source.partition_point(|c| c.start_seconds < start);
            let right = source.partition_point(|c| c.start_seconds < end);
            for column in &source[left..right] {
                let mut column = column.clone();
                column.start_seconds = shift(column.start_seconds);
                columns.push(column);
            }
        }
        if let Some(source) = &playback.beats {
            let left = source.partition_point(|b| b.start_seconds < start);
            let right = source.partition_point(|b| b.start_seconds < end);
            for beat in &source[left..right] {
                let mut beat = beat.clone();
                beat.start_seconds = shift(beat.start_seconds);
                beats.push(beat);
            }
        }
        cursor = shift(end);
    }
    playback.duration_seconds = cursor;
    playback.systems = systems;
    playback.notes = notes;
    playback.groups = groups;
    playback.columns = (!columns.is_empty()).then_some(columns);
    playback.beats = (!beats.is_empty()).then_some(beats);
}
