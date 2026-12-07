//! Construct a multi-page score from recognised staff systems.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::{
    assemble_voices, bar_events, measure_annotations, plan_parts, BarState, BoxStaff, BoxSystem,
    MeasureAnnotations, MeasureState, ModelMetadata, NotatedEvent, Reading, Symbol, Voices,
};
use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;

/// A recognised staff within a score measure.
pub struct ScoreStaff {
    /// Zero-based source page, for resolving symbol locations.
    pub page: usize,
    pub spacing: f64,
    pub state: MeasureState,
    pub annotations: MeasureAnnotations,
    pub events: Vec<NotatedEvent>,
    pub voices: Voices,
}

/// A score measure, including absent staves in partial systems.
pub struct ScoreMeasure {
    pub staves: Vec<Option<ScoreStaff>>,
}

/// One instrument part and its sequential measures.
pub struct ScorePart {
    pub measures: Vec<ScoreMeasure>,
    pub(super) positions: Vec<usize>,
    pub(super) states: Vec<MeasureState>,
    pub(super) previous_events: Vec<Option<Vec<NotatedEvent>>>,
}

/// Incremental score assembly. Pages are appended in document order.
#[derive(Default)]
pub struct ScoreAssembly {
    pub parts: Vec<ScorePart>,
    pub page_count: usize,
    pub(super) geometry: Vec<PageGeometry>,
}

pub(super) struct PageGeometry {
    pub symbols: Vec<([f64; 4], Option<usize>)>,
    pub staves: Vec<(f64, f64, Option<usize>)>,
    pub curves: Vec<usize>,
    pub beams: Vec<usize>,
    pub arpeggios: Vec<usize>,
    pub spanners: Vec<(usize, String)>,
    pub staff_midpoints: Vec<f64>,
}

fn bar_ticks(time: &str) -> Result<usize> {
    if time == "other" {
        return Ok(192);
    }
    let (beats, unit) = time.split_once('/').context("invalid Copisteria meter")?;
    let beats: usize = beats
        .parse()
        .context("invalid Copisteria meter numerator")?;
    let unit: usize = unit
        .parse()
        .context("invalid Copisteria meter denominator")?;
    let ticks = beats
        .checked_mul(192)
        .context("Copisteria meter overflow")?;
    if unit == 0 || ticks % unit != 0 {
        bail!("unsupported Copisteria meter");
    }
    Ok(ticks / unit)
}

impl ScoreAssembly {
    /// Append one fully interpreted page, rejecting incompatible part layouts.
    /// On error the previously assembled pages remain unchanged.
    pub fn append_page(
        &mut self,
        symbols: &[Symbol],
        staves: &[BoxStaff],
        systems: &[BoxSystem],
        readings: &BTreeMap<usize, Reading>,
        meta: &ModelMetadata,
    ) -> Result<()> {
        let opening = if self.page_count == 0 {
            super::meter::infer_page_meter(symbols, staves, systems, readings, meta)?
        } else {
            None
        };
        self.append_page_with_meter(symbols, staves, systems, readings, meta, opening.as_deref())
    }

    pub(super) fn append_page_with_meter(
        &mut self,
        symbols: &[Symbol],
        staves: &[BoxStaff],
        systems: &[BoxSystem],
        readings: &BTreeMap<usize, Reading>,
        meta: &ModelMetadata,
        opening: Option<&str>,
    ) -> Result<()> {
        let layout = plan_parts(symbols, staves, systems, readings)?;
        if layout.plans.is_empty() {
            bail!("Copisteria page has no recognised systems");
        }
        if !self.parts.is_empty()
            && (self.parts.len() != layout.plans.len()
                || self
                    .parts
                    .iter()
                    .zip(&layout.plans)
                    .any(|(p, plan)| p.positions != plan.staves))
        {
            bail!("Copisteria page has an incompatible part layout");
        }
        let mut states: Vec<Vec<MeasureState>> = if self.parts.is_empty() {
            layout
                .plans
                .iter()
                .map(|p| vec![MeasureState::default(); p.staves.len()])
                .collect()
        } else {
            self.parts.iter().map(|p| p.states.clone()).collect()
        };
        let mut previous_events: Vec<Vec<Option<Vec<NotatedEvent>>>> = if self.parts.is_empty() {
            layout
                .plans
                .iter()
                .map(|p| vec![None; p.staves.len()])
                .collect()
        } else {
            self.parts
                .iter()
                .map(|p| p.previous_events.clone())
                .collect()
        };
        let mut first: Vec<Vec<bool>> = layout
            .plans
            .iter()
            .map(|p| vec![true; p.staves.len()])
            .collect();
        let mut pending: Vec<Vec<ScoreMeasure>> =
            (0..layout.plans.len()).map(|_| Vec::new()).collect();
        for (system_index, system) in systems.iter().enumerate() {
            if system.staves.len() != system.columns.len() {
                bail!("invalid Copisteria measure columns");
            }
            let count = system
                .columns
                .iter()
                .flatten()
                .copied()
                .max()
                .map_or(0, |n| n + 1);
            for column in 0..count {
                for (part_index, part) in layout.plans.iter().enumerate() {
                    let mut measure = ScoreMeasure {
                        staves: Vec::with_capacity(part.staves.len()),
                    };
                    for (position_index, position) in part.staves.iter().enumerate() {
                        let Some(&staff_index) = layout.placements[system_index].get(position)
                        else {
                            measure.staves.push(None);
                            continue;
                        };
                        let staff = staves
                            .get(staff_index)
                            .context("invalid Copisteria staff")?;
                        let local = system
                            .staves
                            .iter()
                            .position(|k| *k == staff_index)
                            .context("staff outside Copisteria system")?;
                        let bars: Vec<_> = system.columns[local]
                            .iter()
                            .enumerate()
                            .filter_map(|(i, c)| (*c == column).then_some(i))
                            .collect();
                        if bars.is_empty() {
                            measure.staves.push(None);
                            continue;
                        }
                        if system.columns[local].len() != staff.bars.len() {
                            bail!("invalid Copisteria staff columns");
                        }
                        let state = &mut states[part_index][position_index];
                        state.advance(readings.get(&staff.bars[bars[0]]))?;
                        if first[part_index][position_index] {
                            first[part_index][position_index] = false;
                            if let Some(opening) = opening {
                                state.time = opening.to_owned();
                            }
                        }
                        let start_state = state.clone();
                        let mut events = Vec::new();
                        let mut annotations = None;
                        for &bar in &bars {
                            events.extend(bar_events(
                                symbols,
                                readings,
                                meta,
                                BarState {
                                    staff: staff_index,
                                    bar,
                                    clef: &start_state.clef,
                                    key: start_state.key,
                                    spacing: staff.spacing,
                                },
                            )?);
                            let next =
                                measure_annotations(symbols, readings, staff_index, staff, bar)?;
                            if let Some(current) = &mut annotations {
                                let current: &mut MeasureAnnotations = current;
                                if next.right_bar.is_some() {
                                    current.right_bar = next.right_bar;
                                }
                                if next.end_clef.is_some() {
                                    current.end_clef = next.end_clef;
                                }
                                current.endings.extend(next.endings);
                                if next.ending_span.is_some() {
                                    current.ending_span = next.ending_span;
                                }
                                current.directions.extend(next.directions);
                                current.repeat_bar |= next.repeat_bar;
                                current.multirest |= next.multirest;
                            } else {
                                annotations = Some(next);
                            }
                        }
                        let annotations = annotations.context("missing measure annotations")?;
                        if annotations.repeat_bar && events.is_empty() {
                            if let Some(previous) = &previous_events[part_index][position_index] {
                                events = previous
                                    .iter()
                                    .cloned()
                                    .map(|mut event| {
                                        event.tie = false;
                                        event.marks.clear();
                                        event.copied = true;
                                        event
                                    })
                                    .collect();
                            }
                        }
                        let voices = assemble_voices(
                            &mut events,
                            readings,
                            staff.spacing,
                            part.staves.len() == 1,
                            Some(bar_ticks(&start_state.time)?),
                        )?;
                        if !events.is_empty() {
                            previous_events[part_index][position_index] = Some(events.clone());
                        }
                        if let Some(clef) = &annotations.end_clef {
                            state.clef.clone_from(clef);
                        }
                        measure.staves.push(Some(ScoreStaff {
                            page: self.page_count,
                            spacing: staff.spacing,
                            state: start_state,
                            annotations,
                            events,
                            voices,
                        }));
                    }
                    pending[part_index].push(measure);
                }
            }
        }
        if pending.iter().all(Vec::is_empty) {
            bail!("Copisteria page has no recognised measures");
        }
        if self.parts.is_empty() {
            self.parts = layout
                .plans
                .iter()
                .map(|p| ScorePart {
                    measures: Vec::new(),
                    positions: p.staves.clone(),
                    states: Vec::new(),
                    previous_events: Vec::new(),
                })
                .collect();
        }
        for (((part, measures), final_states), previous) in self
            .parts
            .iter_mut()
            .zip(pending)
            .zip(states)
            .zip(previous_events)
        {
            part.measures.extend(measures);
            part.states = final_states;
            part.previous_events = previous;
        }
        self.geometry.push(PageGeometry {
            symbols: symbols.iter().map(|s| (s.bounds, s.staff)).collect(),
            staves: staves
                .iter()
                .map(|s| (s.spacing, s.right, s.system))
                .collect(),
            curves: symbols
                .iter()
                .enumerate()
                .filter_map(|(i, s)| {
                    (s.staff.is_some()
                        && readings.get(&i).is_some_and(|r| {
                            r.real >= 0.5 && r.heads.get("cls").is_some_and(|h| h.value == "curve")
                        }))
                    .then_some(i)
                })
                .collect(),
            beams: symbols
                .iter()
                .enumerate()
                .filter_map(|(i, s)| {
                    (s.staff.is_some()
                        && readings.get(&i).is_some_and(|r| {
                            r.real >= 0.5 && r.heads.get("cls").is_some_and(|h| h.value == "beam")
                        }))
                    .then_some(i)
                })
                .collect(),
            arpeggios: symbols
                .iter()
                .enumerate()
                .filter_map(|(i, s)| {
                    (s.staff.is_some()
                        && readings.get(&i).is_some_and(|r| {
                            r.real >= 0.5 && r.heads.get("cls").is_some_and(|h| h.value == "arpeg")
                        }))
                    .then_some(i)
                })
                .collect(),
            spanners: symbols
                .iter()
                .enumerate()
                .filter_map(|(i, s)| {
                    let reading = readings.get(&i)?;
                    let class = reading.heads.get("cls")?.value.as_str()?;
                    (s.staff.is_some()
                        && reading.real >= 0.5
                        && (class == "pedal"
                            || class.starts_with("octave_")
                            || class == "repeatMark_segno"
                            || class == "repeatMark_coda"))
                        .then(|| (i, class.to_owned()))
                })
                .collect(),
            staff_midpoints: staves.iter().map(|s| (s.top + s.bottom) / 2.0).collect(),
        });
        self.page_count += 1;
        Ok(())
    }
}
