//! Reconstruct score positions from DuET's note-aligned predictions.

use super::DuetRecord;
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Vocabulary {
    fraction_ticks: Vec<i64>,
    duration_ticks: Vec<i64>,
    bar_length_ticks: Vec<i64>,
}

/// A predicted score note in 480 ticks per quarter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuetScoreNote {
    pub input_id: usize,
    pub pitch: u8,
    pub start_tick: u64,
    pub duration_tick: u64,
    pub staff: u8,
    pub voice: u8,
    pub grace: bool,
}

/// A predicted bar and its score position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuetBar {
    pub start_tick: u64,
    pub length_tick: u64,
    pub numerator: u8,
    pub denominator: u8,
    pub key_fifths: i8,
}

/// Model-level score, including incomplete bars and conflicting metadata.
#[derive(Debug, Clone)]
pub struct DuetScore {
    pub notes: Vec<DuetScoreNote>,
    pub bars: Vec<DuetBar>,
    pub inherited_bars: usize,
    pub conflicting_bars: usize,
}

// Broad quarter-note bounds for inferred piano performance. A shorter
// interval than this permits is usually a split chord, not a new pulse.
const MIN_BPM: f64 = 15.;
const MAX_BPM: f64 = 360.;
const TOLERANCE: f64 = 0.030;

fn plausible(left: (u64, f64), right: (u64, f64)) -> bool {
    let beats = (right.0 - left.0) as f64 / 480.;
    let elapsed = right.1 - left.1;
    (60. * beats / MAX_BPM..=60. * beats / MIN_BPM).contains(&elapsed)
}

// When two attacks cannot both fit, keep the one better supported by
// the surrounding span. Never delete score notes or the two endpoints.
fn filter_attacks(points: &[(u64, f64)]) -> Vec<(u64, f64)> {
    let mut kept = vec![points[0]];
    for (i, &right) in points.iter().enumerate().skip(1) {
        let left = kept[kept.len() - 1];
        if !plausible(left, right) {
            let previous = kept
                .iter()
                .rev()
                .nth(1)
                .copied()
                .filter(|&p| plausible(p, right));
            let next = points.get(i + 1).copied().filter(|&n| plausible(left, n));
            match (previous, next) {
                (Some(previous), Some(next)) => {
                    let residual = |(tick, seconds): (u64, f64)| {
                        let fraction = (tick - previous.0) as f64 / (next.0 - previous.0) as f64;
                        (seconds - previous.1 - fraction * (next.1 - previous.1)).abs()
                    };
                    if residual(left) <= residual(right) {
                        continue;
                    }
                    kept.pop();
                }
                (Some(_), None) => {
                    kept.pop();
                }
                (None, Some(_)) => continue,
                // No local repair. Bound this interval in the fit instead
                // of discarding distant anchors to explain a long pause.
                (None, None) => {}
            }
        }
        kept.push(right);
    }
    kept
}

impl DuetScore {
    // A pickup may begin partway through an inferred measure. Only trim
    // empty time that cannot represent the recorded lead-in. Leave the
    // downbeat and all relative positions (including graces) intact.
    pub(super) fn align_opening(&mut self, notes: &[super::DuetNote]) -> Result<u32> {
        let first = notes
            .first()
            .context("missing DuET performance")?
            .start_seconds;
        let gap = self
            .notes
            .iter()
            .map(|n| n.start_tick)
            .min()
            .context("empty DuET score")?;
        if gap > 0 {
            if first > TOLERANCE && plausible((0, 0.), (gap, first)) {
                return Ok(0);
            }
            let empty = self
                .bars
                .partition_point(|bar| bar.start_tick + bar.length_tick <= gap);
            self.bars.drain(..empty);
            self.inherited_bars = self.inherited_bars.saturating_sub(empty);
            let bar = self.bars.first_mut().context("missing DuET opening bar")?;
            bar.length_tick -= gap - bar.start_tick;
            bar.start_tick = gap;
            for bar in &mut self.bars {
                bar.start_tick -= gap;
            }
            for note in &mut self.notes {
                note.start_tick -= gap;
            }
        }
        if first <= TOLERANCE {
            return Ok(0);
        }
        let millis = (first * 1000.).round();
        if millis > f64::from(u32::MAX) {
            bail!("DuET lead-in is too long");
        }
        Ok(millis as u32)
    }

    // Each predicted note retains its performance identity, even across staves
    // and inference windows. Each chord contributes one attack.
    pub(super) fn playback_tempos(&self, notes: &[super::DuetNote]) -> Result<Vec<(u64, u32)>> {
        let mut attacks = BTreeMap::<u64, Vec<f64>>::new();
        for note in self.notes.iter().filter(|note| !note.grace) {
            let input = notes
                .get(note.input_id)
                .context("invalid DuET performance note")?;
            attacks
                .entry(note.start_tick)
                .or_default()
                .push(input.start_seconds);
        }
        let mut points = Vec::new();
        for (tick, mut times) in attacks {
            times.sort_unstable_by(f64::total_cmp);
            // Playback starts at the first key press, even for a rolled
            // chord. Using its median here would bias every later beat.
            let seconds = if points.is_empty() {
                times[0]
            } else {
                (times[(times.len() - 1) / 2] + times[times.len() / 2]) / 2.0
            };
            // Independently quantized voices can cross in performance time.
            if points
                .last()
                .is_none_or(|&(_, previous)| seconds > previous)
            {
                points.push((tick, seconds));
            }
        }
        if points.len() < 2 {
            return Ok(Vec::new());
        }
        let mut points = filter_attacks(&points);
        if points[0].0 > 0 {
            // An earlier grace can already carry a silent lead-in.
            let origin = if self.notes.iter().any(|n| n.start_tick == 0) {
                notes[0].start_seconds
            } else {
                0.
            };
            if plausible((0, origin), points[0]) {
                points.insert(0, (0, origin));
            }
        }
        let mut result = Vec::new();
        let mut start = 0;
        let mut played = points[0].1;
        while start + 1 < points.len() {
            // Keep one integer LilyPond tempo as long as every attack fits
            // within 30 ms. This absorbs onset jitter without cumulative drift.
            let mut slowest = MIN_BPM;
            let mut fastest = MAX_BPM;
            let mut end = start;
            let mut bpm = 0;
            for (index, &(tick, seconds)) in points.iter().enumerate().skip(start + 1) {
                let beats = (tick - points[start].0) as f64 / 480.0;
                let elapsed = seconds - played;
                if elapsed <= 0.0 {
                    continue;
                }
                let min = slowest.max((60.0 * beats / (elapsed + TOLERANCE)).ceil());
                let max = fastest.min((60.0 * beats / (elapsed - TOLERANCE).max(0.0)).floor());
                if min > max && end > start {
                    break;
                }
                // A single long interval may require fractional BPM. Use
                // the nearest representable tempo and carry its error forward.
                let nearest = (60.0 * beats / elapsed).round();
                end = index;
                if min > max {
                    bpm = nearest.clamp(slowest, fastest) as u32;
                    break;
                }
                slowest = min;
                fastest = max;
                bpm = nearest.clamp(min, max) as u32;
            }
            if end == start {
                break;
            }
            if result.last().is_none_or(|&(_, previous)| previous != bpm) {
                let tick = if result.is_empty() {
                    0
                } else {
                    points[start].0
                };
                result.push((tick, bpm));
            }
            played += (points[end].0 - points[start].0) as f64 / 480.0 * 60.0 / f64::from(bpm);
            start = end;
        }
        Ok(result)
    }

    /// Whether same-pitch notes overlap on one staff and may merge during playback.
    pub fn has_overlapping_unisons(&self) -> bool {
        let mut notes: Vec<_> = self.notes.iter().filter(|note| !note.grace).collect();
        notes.sort_by_key(|note| (note.staff, note.pitch, note.start_tick));
        let mut last: Option<(u8, u8, u64)> = None;
        for note in notes {
            if let Some((staff, pitch, end)) = last {
                if staff == note.staff && pitch == note.pitch && end > note.start_tick {
                    return true;
                }
            }
            last = Some((
                note.staff,
                note.pitch,
                note.start_tick.saturating_add(note.duration_tick),
            ));
        }
        false
    }
}

/// Assemble note-level predictions into absolute score positions.
pub fn assemble_score(records: &[DuetRecord]) -> Result<DuetScore> {
    if records.is_empty() {
        bail!("DuET produced no notes");
    }
    let vocab: Vocabulary = serde_json::from_str(include_str!("vocabulary.json"))?;
    let mut by_bar: BTreeMap<usize, Vec<&DuetRecord>> = BTreeMap::new();
    let mut ids = std::collections::HashSet::new();
    for r in records {
        if r.bar < 0 || r.bar > 100_000 || !ids.insert(r.input_id) {
            bail!("invalid DuET note identity or bar");
        }
        by_bar.entry(r.bar as usize).or_default().push(r);
    }
    let mut bars = Vec::new();
    let mut previous = None;
    let mut inherited = 0;
    let mut conflicts = 0;
    let mut tick = 0_u64;
    let first = *by_bar.keys().next().context("missing DuET bars")?;
    let metadata = |r: &DuetRecord| -> Result<(u64, u8, u8, i8)> {
        let f = &r.fields;
        let length = *vocab
            .bar_length_ticks
            .get(usize::try_from(f[5])?)
            .context("invalid bar length")?;
        let numerator = u8::try_from(f[6] + 1)?;
        let denominator = *([1, 2, 4, 8, 16, 32, 64].get(usize::try_from(f[7])?))
            .context("invalid meter denominator")?;
        let key = i8::try_from(f[8] - 7)?;
        if length <= 0 || numerator == 0 || !(-7..=7).contains(&key) {
            bail!("invalid DuET bar metadata");
        }
        Ok((length as u64, numerator, denominator, key))
    };
    let onset = |r: &DuetRecord| -> Result<u64> {
        let q = u64::try_from(r.fields[1])?;
        let fraction = *vocab
            .fraction_ticks
            .get(usize::try_from(r.fields[2])?)
            .context("invalid fraction")?;
        Ok(q * 480 + u64::try_from(fraction)?)
    };
    let mut groups: BTreeMap<usize, (u64, u8, u8, i8)> = BTreeMap::new();
    for (&bar, group) in &by_bar {
        let needed = group
            .iter()
            .map(|r| onset(r))
            .collect::<Result<Vec<_>>>()?
            .into_iter()
            .max()
            .unwrap();
        let mut counts: Vec<((u64, u8, u8, i8), usize)> = Vec::new();
        let mut distinct = std::collections::HashSet::new();
        for r in group {
            let meta = metadata(r)?;
            distinct.insert(meta);
            if meta.0 > needed {
                if let Some((_, count)) = counts.iter_mut().find(|(m, _)| *m == meta) {
                    *count += 1
                } else {
                    counts.push((meta, 1));
                }
            }
        }
        if distinct.len() > 1 {
            conflicts += 1;
        }
        let selected = counts
            .into_iter()
            .fold(None, |best, item| match best {
                Some((_, count)) if count >= item.1 => best,
                _ => Some(item),
            })
            .context("no DuET bar length covers all notes")?
            .0;
        groups.insert(bar, selected);
    }
    let initial = *groups
        .get(&first)
        .context("missing initial DuET metadata")?;
    for bar in 0..=*by_bar.keys().next_back().unwrap() {
        let (length, numerator, denominator, key) = if let Some(&m) = groups.get(&bar) {
            previous = Some(m);
            m
        } else {
            inherited += 1;
            let (_, n, d, k) = previous.unwrap_or(initial);
            ((1920_u64 * u64::from(n)) / u64::from(d), n, d, k)
        };
        bars.push(DuetBar {
            start_tick: tick,
            length_tick: length,
            numerator,
            denominator,
            key_fifths: key,
        });
        tick = tick
            .checked_add(length)
            .context("DuET score time overflow")?;
    }
    let mut notes = Vec::with_capacity(records.len());
    for r in records {
        let f = &r.fields;
        let duration = *vocab
            .duration_ticks
            .get(usize::try_from(f[3])?)
            .context("invalid duration")?;
        let staff = u8::try_from(f[4])?;
        let voice = u8::try_from(f[9])?;
        if staff > 1 || voice > 15 || !(0..=1).contains(&f[10]) || duration < 0 {
            bail!("invalid DuET note attributes");
        }
        notes.push(DuetScoreNote {
            input_id: r.input_id,
            pitch: r.pitch,
            start_tick: bars[r.bar as usize]
                .start_tick
                .checked_add(onset(r)?)
                .context("DuET note time overflow")?,
            duration_tick: duration as u64,
            staff,
            voice,
            grace: f[10] != 0,
        });
    }
    Ok(DuetScore {
        notes,
        bars,
        inherited_bars: inherited,
        conflicting_bars: conflicts,
    })
}

#[cfg(test)]
#[path = "../../tests/duet/score.rs"]
mod tests;
