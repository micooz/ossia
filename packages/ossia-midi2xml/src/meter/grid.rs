//! Construct a notation-time grid from inferred bar starts.

use super::{path::MeterBar, METERS};
use crate::{NotationGrid, PerformanceNote, TimeSignature};
use ossia_types::AppError;

/// Audio-to-score mapping and the time signatures inferred at bar boundaries.
#[derive(Debug)]
pub struct MeterGrid {
    pub grid: NotationGrid,
    pub signatures: Vec<TimeSignature>,
    pub pickup_quarters: f64,
}

/// Build a notation grid from a meter path, allowing an opening pickup.
pub fn build_meter_grid(
    beats: &[f64],
    bars: &[MeterBar],
    notes: &[PerformanceNote],
) -> Result<MeterGrid, AppError> {
    if beats.len() < 2
        || bars.len() < 2
        || notes.is_empty()
        || beats.iter().any(|value| !value.is_finite())
        || beats.windows(2).any(|pair| pair[0] >= pair[1])
        || bars
            .iter()
            .any(|bar| bar.pulse >= beats.len() || bar.template >= METERS.len())
        || bars.windows(2).any(|pair| pair[0].pulse >= pair[1].pulse)
        || notes
            .iter()
            .any(|note| !note.start_seconds.is_finite() || !note.end_seconds.is_finite())
    {
        return Err(AppError::invalid("invalid meter grid inputs"));
    }
    let first = bars[0];
    let mut meters = METERS;
    if bars.iter().all(|bar| bar.template == first.template) {
        meters[first.template] = super::scale::written_pulse(
            &beats[first.pulse..=bars.last().unwrap().pulse],
            notes,
            meters[first.template],
        );
    }
    let (count, numerator, denominator) = meters[first.template];
    let unit = f64::from(numerator) * 4.0 / f64::from(denominator) / count as f64;
    let step = (beats[bars[1].pulse] - beats[first.pulse]) / count as f64;
    let first_attack = notes
        .iter()
        .map(|note| note.start_seconds)
        .fold(f64::INFINITY, f64::min);
    let elapsed = (beats[first.pulse] - first_attack) / step * unit;
    let bar_length = count as f64 * unit;
    let slot = (unit / 2.0).min(0.5);
    let mut opening = ((elapsed / slot - 0.30).ceil() * slot).clamp(0.0, bar_length);
    if elapsed < 0.23 * unit {
        opening = 0.0;
    }
    let mut opening_seconds = beats[first.pulse] - opening / unit * step;
    if (1.6..=2.3).contains(&(elapsed / unit)) && unit == 1.0 {
        let middle = (first_attack + beats[first.pulse]) / 2.0;
        let phrase: Vec<_> = notes
            .iter()
            .filter(|note| note.start_seconds < beats[first.pulse] - 0.06)
            .collect();
        let held = phrase
            .iter()
            .filter(|note| note.start_seconds < first_attack + 0.06)
            .map(|note| note.end_seconds)
            .fold(f64::NEG_INFINITY, f64::max);
        if !phrase.is_empty()
            && held > middle
            && phrase
                .iter()
                .all(|note| (note.start_seconds - middle).abs() > 0.14 * step)
        {
            opening = 1.0;
            opening_seconds = first_attack;
        }
    }
    // Count observed pickup pulses when the performance stretches the
    // opening relative to the first full bar. Keep partial beats fractional.
    if first.pulse > 0 && opening != unit {
        let preceding = beats[first.pulse - 1];
        let span = beats[first.pulse] - preceding;
        if (first_attack - preceding).abs() <= 0.07 && (0.6..=1.6).contains(&(span / step)) {
            opening = unit;
            opening_seconds = preceding;
        }
    }
    let mut seconds = vec![beats[first.pulse]];
    let mut quarters = vec![opening];
    let mut signatures = Vec::new();
    let mut previous = None;
    for pair in bars.windows(2) {
        let current = pair[0];
        let next = pair[1];
        let (amount, num, den) = meters[current.template];
        let unit = f64::from(num) * 4.0 / f64::from(den) / amount as f64;
        if previous != Some(current.template) {
            signatures.push((quarters[quarters.len() - 1], num, den));
        }
        previous = Some(current.template);
        let begin = beats[current.pulse];
        let end = beats[next.pulse];
        let width = (end - begin) / amount as f64;
        let start_q = *quarters.last().unwrap();
        for k in 1..=amount {
            let mut time = begin + width * k as f64;
            if next.pulse - current.pulse == amount {
                time = beats[current.pulse + k];
            } else if k < amount {
                let local = &beats[current.pulse..=next.pulse];
                let nearest = local
                    .iter()
                    .min_by(|a, b| (*a - time).abs().total_cmp(&(*b - time).abs()))
                    .unwrap();
                if (*nearest - time).abs() < 0.35 * width {
                    time = *nearest;
                }
            }
            seconds.push(time);
            quarters.push(start_q + unit * k as f64);
        }
    }
    let last = *bars.last().unwrap();
    let (amount, num, den) = meters[last.template];
    let unit = f64::from(num) * 4.0 / f64::from(den) / amount as f64;
    if previous != Some(last.template) {
        signatures.push((*quarters.last().unwrap(), num, den));
    }
    let start_q = *quarters.last().unwrap();
    for (k, &time) in beats[last.pulse + 1..].iter().enumerate() {
        seconds.push(time);
        quarters.push(start_q + unit * (k + 1) as f64);
    }
    if opening > 0.0 {
        seconds.insert(0, opening_seconds);
        quarters.insert(0, 0.0);
    }
    let grid = NotationGrid::new(seconds, quarters)?;
    let first_signature = signatures
        .first()
        .copied()
        .ok_or_else(|| AppError::invalid("meter path has no time signature"))?;
    let mut result = Vec::new();
    if opening > 0.0 {
        let (_, numerator, denominator) = first_signature;
        result.push(TimeSignature {
            tick: 0,
            numerator,
            denominator,
        });
    }
    for (quarter, numerator, denominator) in signatures {
        let tick = if result.len() == 1 && quarter == opening {
            0
        } else {
            (quarter * 480.0).round_ties_even() as u64
        };
        let signature = TimeSignature {
            tick,
            numerator,
            denominator,
        };
        if result.last().is_some_and(|previous| previous.tick == tick) {
            result.pop();
        }
        result.push(signature);
    }
    Ok(MeterGrid {
        grid,
        signatures: result,
        // A full opening bar shifts the first detected downbeat, but
        // must not be emitted as an incomplete measure.
        pickup_quarters: if opening < bar_length { opening } else { 0.0 },
    })
}

#[cfg(test)]
#[path = "../../tests/meter/grid.rs"]
mod tests;
