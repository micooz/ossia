use super::{engraved, groups::NoteGroupBuild, note_groups, seconds_at, system_spans, MeasureTime};
use crate::{MidiFile, ScoreIndex, ScoreLayout};
use ossia_types::{AppError, PlaybackSystemSpan};
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

mod folded;
mod order;
mod practice;
mod sections;
pub(super) use folded::{expand, tick_runs};
pub(super) use practice::practice_grid;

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

#[derive(Default)]
struct Plan {
    order: Vec<order::Visit>,
    printed: Vec<Range<u64>>,
}

impl Plan {
    fn once(&mut self, range: Range<u64>) {
        self.order.push(order::Visit {
            bar: self.printed.len(),
            passes: Vec::new(),
        });
        self.printed.push(range);
    }
}

pub(super) struct Visits {
    plan: Plan,
    starts: Vec<u64>,
    midi: MidiFile,
    spans: Vec<PlaybackSystemSpan>,
    pub(super) offsets: TickOffsets,
}

impl Visits {
    /// Match the engraved score against one visit per printed bar or section. The audio
    /// always uses the original MIDI, including its tempo and pedal events.
    pub(super) fn new(
        index: &ScoreIndex,
        layout: &ScoreLayout,
        midi: &MidiFile,
        times: &[MeasureTime],
        ppqn: u64,
    ) -> Option<Self> {
        if !index.source().contains(r"\repeat") {
            return None;
        }
        if !times.is_empty() {
            let measured = Self::measured(index, layout, midi, times, ppqn);
            if measured.is_some() || !index.source().contains(r"\partial") {
                return measured;
            }
        }
        // A short ending and a repeated pickup can share one MIDI bar.
        // In that case only engraved section boundaries expose the jump.
        let plan = sections::plan(
            index,
            layout,
            ppqn,
            midi.end_tick,
            order::MidiOrder::Unfolded,
        )?;
        Self::fold(midi, plan)
    }

    fn measured(
        index: &ScoreIndex,
        layout: &ScoreLayout,
        midi: &MidiFile,
        times: &[MeasureTime],
        ppqn: u64,
    ) -> Option<Self> {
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
        let mut tick = 0;
        let mut signatures = Vec::new();
        for (bar, time) in bars.zip(times) {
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
        let plan = Plan {
            order,
            printed: printed.iter().map(|t| t.start_tick..t.end_tick).collect(),
        };
        let mut visits = Self::fold(midi, plan)?;
        visits.midi.time_signatures = signatures;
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
            &visits.midi,
            ppqn,
            visits.midi.end_tick,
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
        visits.spans = spans;
        Some(visits)
    }

    fn fold(midi: &MidiFile, plan: Plan) -> Option<Self> {
        let mut offsets = TickOffsets::default();
        let mut starts = Vec::new();
        let mut first = Vec::new();
        let mut tick = 0u64;
        for (visit, item) in plan.order.iter().enumerate() {
            if item.bar == first.len() {
                first.push(visit);
            } else if item.bar > first.len() {
                return None;
            }
            let range = plan.printed.get(item.bar)?;
            starts.push(tick);
            offsets
                .0
                .entry(range.start)
                .or_default()
                .push(tick.checked_sub(range.start)?);
            tick = tick.checked_add(range.end - range.start)?;
        }
        if first.len() != plan.printed.len() {
            return None;
        }
        let visit_at =
            |time| (time < tick).then(|| starts.partition_point(|&start| start <= time) - 1);
        // Durations alone cannot prove that a separate MIDI block unfolds this
        // layout. Check attacks, allowing tempo and dynamics to change per pass.
        let mut attacks = vec![Vec::new(); starts.len()];
        for track in &midi.tracks {
            for note in &track.notes {
                let visit = visit_at(note.time)?;
                attacks.get_mut(visit)?.push((
                    note.time - starts[visit],
                    track.track,
                    note.channel,
                    note.note,
                ));
            }
        }
        for (visit, bar) in plan.order.iter().map(|item| item.bar).enumerate() {
            if attacks[visit] != attacks[first[bar]] {
                return None;
            }
        }
        let mut folded = midi.clone();
        folded.time_signatures.clear();
        folded.tempos = vec![crate::MidiTempo {
            tick: 0,
            microseconds_per_quarter: 1_000_000,
        }];
        folded.end_tick = plan.printed.last()?.end;
        folded.sustain.clear();
        for track in &mut folded.tracks {
            let project = |tick: u64| {
                let visit = visit_at(tick)?;
                let bar = plan.order.get(visit)?.bar;
                (first[bar] == visit).then(|| plan.printed[bar].start + (tick - starts[visit]))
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
        Some(Self {
            offsets,
            spans: Vec::new(),
            plan,
            starts,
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
        for (i, visit) in self.plan.order.iter().enumerate() {
            let bar = visit.bar;
            if let Some(mut span) = self.spans.get(bar).cloned() {
                let time = &times[i];
                span.repeat_passes = Some(visit.passes.clone()).filter(|passes| !passes.is_empty());
                span.start_seconds = time.start_seconds;
                span.end_seconds = time.end_seconds;
                systems.push(span);
            }
            let source = &self.plan.printed[bar];
            let shift = |tick: u64| self.starts[i] + (tick - source.start);
            let to_tick = |s: f64| (s * ppqn as f64).round() as u64;
            let start =
                groups.partition_point(|g| g.start_seconds.map(to_tick) < Some(source.start));
            for group in &groups[start..] {
                let Some(onset) = group.start_seconds else {
                    continue;
                };
                let tick = to_tick(onset);
                if tick >= source.end {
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
                if source.contains(&note.tick) {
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
