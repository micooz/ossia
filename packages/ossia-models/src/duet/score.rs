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

impl DuetScore {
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
