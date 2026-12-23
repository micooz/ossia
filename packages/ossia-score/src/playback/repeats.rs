use super::{engraved, groups::NoteGroupBuild, note_groups, seconds_at, system_spans, MeasureTime};
use crate::{MidiFile, ScoreIndex, ScoreLayout};
use ossia_types::{AppError, PlaybackSystemSpan};
use std::collections::{BTreeMap, HashMap};

mod folded;
mod order;
pub(super) use folded::{expand, tick_runs};

/// Link source offsets to written bars without requiring bar checks in each voice.
/// Grace events borrow time from the surrounding notes and cannot define a bar.
fn printed_onsets(
    index: &ScoreIndex,
    layout: &ScoreLayout,
    times: &[MeasureTime],
    ppqn: u64,
) -> Option<HashMap<usize, usize>> {
    let origin = engraved::midi_origin(index, layout, ppqn);
    let mut onsets = HashMap::new();
    for object in layout.pages.iter().flat_map(|page| &page.objects) {
        if object.hit_only
            || !matches!(
                object.kind.as_str(),
                "NoteHead" | "TabNoteHead" | "Rest" | "MultiMeasureRest"
            )
        {
            continue;
        }
        let Some(span) = object.span.as_ref() else {
            continue;
        };
        let tick = if let Some(note) = &object.note {
            if note.grace_numerator != 0 {
                continue;
            }
            engraved::tick(note, ppqn, origin)
        } else if let Some(timing) = object.timing {
            engraved::moment_ticks(timing.numerator.into(), timing.denominator, ppqn)?
                .checked_add(origin)
        } else {
            continue;
        };
        let Some(tick) = tick else {
            continue;
        };
        let bar = times.partition_point(|time| time.end_tick <= tick);
        if onsets
            .insert(span.byte_start, bar)
            .is_some_and(|other| other != bar)
        {
            return None;
        }
    }
    Some(onsets)
}

/// MIDI tick displacements for each visit to a written measure.
#[derive(Default)]
pub(super) struct TickOffsets(BTreeMap<u64, Vec<u64>>);

impl TickOffsets {
    pub(super) fn at(&self, written: u64) -> &[u64] {
        self.0
            .range(..=written)
            .next_back()
            .map_or(&[0], |(_, offsets)| offsets)
    }
}

pub(super) struct Visits {
    order: Vec<order::Visit>,
    printed: Vec<MeasureTime>,
    midi: MidiFile,
    spans: Vec<PlaybackSystemSpan>,
    pub(super) offsets: TickOffsets,
}

impl Visits {
    /// Match the engraved score against one visit per printed bar. The audio
    /// always uses the original MIDI, including its tempo and pedal events.
    pub(super) fn new(
        index: &ScoreIndex,
        layout: &ScoreLayout,
        midi: &MidiFile,
        times: &[MeasureTime],
        ppqn: u64,
    ) -> Option<Self> {
        if !index.source().contains(r"\repeat") || times.is_empty() {
            return None;
        }
        let order =
            order::parse(index, times.len(), order::MidiOrder::Unfolded, None).or_else(|| {
                let onsets = printed_onsets(index, layout, times, ppqn)?;
                order::parse(
                    index,
                    times.len(),
                    order::MidiOrder::Unfolded,
                    Some(&onsets),
                )
            })?;
        let bars = order.iter().map(|visit| visit.bar);
        let mut printed = Vec::<MeasureTime>::new();
        let mut first = Vec::new();
        let mut tick = 0;
        let mut signatures = Vec::new();
        for (visit, (bar, time)) in bars.clone().zip(times).enumerate() {
            let len = time.end_tick - time.start_tick;
            if let Some(previous) = printed.get(bar) {
                if previous.end_tick - previous.start_tick != len {
                    return None;
                }
                continue;
            }
            if bar != printed.len() {
                return None;
            }
            first.push(visit);
            let mut signature = midi.time_signatures[time.signature];
            signature.tick = tick;
            signatures.push(signature);
            // At 60 bpm group times convert exactly back to rounded MIDI ticks.
            printed.push(MeasureTime {
                start_tick: tick,
                end_tick: tick + len,
                signature: bar,
                measure: u32::try_from(bar + 1).ok()?,
                start_seconds: tick as f64 / ppqn as f64,
                end_seconds: (tick + len) as f64 / ppqn as f64,
            });
            tick += len;
        }
        // Bar counts alone cannot prove that a separate MIDI block unfolds this
        // layout. Check attacks, allowing tempo and dynamics to change per pass.
        let mut attacks = vec![Vec::new(); times.len()];
        for track in &midi.tracks {
            for note in &track.notes {
                let visit = times.partition_point(|t| t.end_tick <= note.time);
                attacks.get_mut(visit)?.push((
                    note.time - times[visit].start_tick,
                    track.track,
                    note.channel,
                    note.note,
                ));
            }
        }
        for (visit, bar) in bars.enumerate() {
            if attacks[visit] != attacks[first[bar]] {
                return None;
            }
        }
        let mut folded = midi.clone();
        folded.time_signatures = signatures;
        folded.tempos = vec![crate::MidiTempo {
            tick: 0,
            microseconds_per_quarter: 1_000_000,
        }];
        folded.end_tick = tick;
        folded.sustain.clear();
        for track in &mut folded.tracks {
            let project = |tick: u64| {
                let visit = times.partition_point(|t| t.end_tick <= tick);
                let bar = order.get(visit)?.bar;
                (first[bar] == visit)
                    .then(|| printed[bar].start_tick + (tick - times[visit].start_tick))
            };
            track.notes.retain_mut(|note| {
                let Some(time) = project(note.time) else {
                    return false;
                };
                note.time = time;
                true
            });
            track.programs.retain_mut(|program| {
                let Some(time) = project(program.time) else {
                    return false;
                };
                program.time = time;
                true
            });
        }
        // A short inferred sequence must not truncate a longer printed score
        // merely because its first bars happen to contain identical attacks.
        if layout
            .columns
            .iter()
            .filter_map(|column| column.measure_end)
            .any(|end| end as usize > printed.len())
        {
            return None;
        }
        let spans = system_spans(
            layout,
            &folded,
            ppqn,
            folded.end_tick,
            &printed,
            crate::is_jianpu_source(index.source()),
        );
        if spans.len() != printed.len()
            || spans
                .iter()
                .zip(&printed)
                .any(|(s, t)| s.measure_start != t.measure)
        {
            return None;
        }
        let mut offsets = TickOffsets::default();
        for (visit, time) in order.iter().zip(times) {
            let start = printed[visit.bar].start_tick;
            offsets
                .0
                .entry(start)
                .or_default()
                .push(time.start_tick - start);
        }
        Some(Self {
            offsets,
            spans,
            order,
            printed,
            midi: folded,
        })
    }

    pub(super) fn map(
        &self,
        index: &ScoreIndex,
        layout: &ScoreLayout,
        pages: &[ossia_types::GeometryPage],
        midi: &MidiFile,
        times: &[MeasureTime],
        ppqn: u64,
    ) -> Result<(NoteGroupBuild, Vec<PlaybackSystemSpan>), AppError> {
        let programs = crate::ProgramTimeline::new(&self.midi);
        let mut build = note_groups(
            index,
            layout,
            pages,
            &self.midi,
            &programs,
            ppqn,
            &self.spans,
        )?;
        let groups = std::mem::take(&mut build.groups);
        let muted = std::mem::take(&mut build.muted_notes);
        let mut systems = Vec::with_capacity(times.len());
        for (visit, time) in self.order.iter().zip(times) {
            let bar = visit.bar;
            let mut span = self.spans[bar].clone();
            span.repeat_passes = Some(visit.passes.clone()).filter(|passes| !passes.is_empty());
            span.start_seconds = time.start_seconds;
            span.end_seconds = time.end_seconds;
            systems.push(span);
            let source = self.printed[bar];
            let shift = |tick: u64| time.start_tick + (tick - source.start_tick);
            let to_tick = |s: f64| (s * ppqn as f64).round() as u64;
            let start =
                groups.partition_point(|g| g.start_seconds.map(to_tick) < Some(source.start_tick));
            for group in &groups[start..] {
                let Some(onset) = group.start_seconds else {
                    continue;
                };
                let tick = to_tick(onset);
                if tick >= source.end_tick {
                    break;
                }
                let at = shift(tick);
                let seconds = seconds_at(at, ppqn, midi);
                let mut group = group.clone();
                group.start_seconds = Some(seconds);
                group.duration_seconds = group
                    .duration_seconds
                    .map(|d| seconds_at(at + to_tick(d), ppqn, midi) - seconds);
                group.playhead_seconds = group.playhead_seconds.map(|s| {
                    seconds_at(
                        at.saturating_add_signed(to_tick(s) as i64 - tick as i64),
                        ppqn,
                        midi,
                    )
                });
                build.groups.push(group);
            }
            for note in &muted {
                if (source.start_tick..source.end_tick).contains(&note.tick) {
                    build.muted_notes.push(super::groups::MutedNote {
                        tick: shift(note.tick),
                        ..*note
                    });
                }
            }
        }
        Ok((build, systems))
    }
}
