//! Percussion gates do not describe written durations. Group attacks by
//! limb and beat before choosing a subdivision and filling rhythmic slots.
use super::{
    ordered_notes, NotationGrid, PerformanceNote, QuantizedNote, QuantizedNotes, SIXTEENTH,
};
use crate::TimeSignature;
use ossia_types::{AppError, DrumSound};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
struct Hit {
    offset: f64,
    pitch: u8,
    velocity: u8,
}

// Require tighter timing for faster subdivisions. Use this rule for
// beat membership too, so early downbeats are not clipped to a prior slot.
fn binary_step(offset: f64) -> u64 {
    for fine in [SIXTEENTH, 60, 30] {
        let units = offset / fine as f64;
        if (units - units.round()).abs() <= 0.15 {
            return fine;
        }
    }
    SIXTEENTH
}

fn subdivision(hits: &[Hit], span: u64) -> u64 {
    // A complete group or a long-short shuffle, with the second attack
    // distinctly closer to a third than to a binary subdivision.
    if span == 480 {
        let mut slots = 0;
        for hit in hits {
            let slot = (hit.offset / 160.0).round();
            if (hit.offset - slot * 160.0).abs() > 14.0 {
                slots = 0;
                break;
            }
            slots |= 1 << slot as usize;
        }
        if slots == 7 || slots == 5 {
            return 160;
        }
    }
    // Retain precise short subdivisions, including alternating toms, and
    // refine a noisy roll only if doing so separates repeated attacks.
    let mut step = hits
        .iter()
        .map(|hit| binary_step(hit.offset))
        .min()
        .unwrap();
    let collisions = |step: u64| {
        let mut last = [None; 128];
        let mut count = 0;
        for hit in hits {
            let tick = ((hit.offset / step as f64).round() as u64).min(span / step - 1);
            count += usize::from(last[hit.pitch as usize].replace(tick) == Some(tick));
        }
        count
    };
    let mut best = collisions(step);
    for fine in [60, 30] {
        if best == 0 || fine >= step {
            continue;
        }
        let count = collisions(fine);
        if count < best {
            step = fine;
            best = count;
        }
    }
    step
}

/// Quantize GM kit attacks with independent hands and feet, sharing bar
/// boundaries, pickup and tempo with the rest of the score.
pub fn quantize_drums(
    grid: &NotationGrid,
    notes: &[PerformanceNote],
    signatures: &[TimeSignature],
    pickup: u64,
) -> Result<QuantizedNotes, AppError> {
    if signatures.first().is_none_or(|s| s.tick != 0)
        || signatures
            .iter()
            .any(|s| s.numerator == 0 || !matches!(s.denominator, 1 | 2 | 4 | 8 | 16))
        || signatures
            .windows(2)
            .any(|pair| pair[0].tick >= pair[1].tick)
        || !pickup.is_multiple_of(120)
        || pickup
            >= u64::from(signatures[0].numerator) * 1920 / u64::from(signatures[0].denominator)
    {
        return Err(AppError::invalid("invalid drum meter or pickup"));
    }
    let mut groups = BTreeMap::<(u64, u64, bool), Vec<Hit>>::new();
    let mut clamped_onsets = 0;
    for note in ordered_notes(notes)? {
        let drum = DrumSound::from_midi(note.pitch)
            .ok_or_else(|| AppError::unsupported(format!("unmapped drum key {}", note.pitch)))?;
        let raw = grid.position(note.start_seconds)? * 480.0;
        if !raw.is_finite() || raw >= (u64::MAX / 2) as f64 {
            return Err(AppError::invalid("drum attack time is too large"));
        }
        clamped_onsets += usize::from(raw < 0.0);
        // Place a slightly early downbeat in the following beat group.
        let step = binary_step(raw);
        let tick = ((raw.max(0.0) / step as f64).round() as u64) * step;
        let meter = signatures[signatures.partition_point(|s| s.tick <= tick) - 1];
        let beat = meter.beat_ticks();
        let (start, stop) = if tick < pickup {
            let stop = pickup - (pickup - tick - 1) / beat * beat;
            (stop.saturating_sub(beat), stop)
        } else {
            let anchor = meter.tick.max(pickup);
            let start = tick - (tick - anchor) % beat;
            (start, start + beat)
        };
        groups
            .entry((start, stop, drum.foot()))
            .or_default()
            .push(Hit {
                offset: (raw - start as f64).max(0.0),
                pitch: note.pitch,
                velocity: note.velocity,
            });
    }
    let mut collisions = 0;
    let mut result = Vec::with_capacity(notes.len());
    for ((start, stop, _), hits) in groups {
        let step = subdivision(&hits, stop - start);
        let mut attacks = BTreeMap::new();
        for hit in hits {
            let at = start + (hit.offset / step as f64).round() as u64 * step;
            let at = at.min(stop - step);
            attacks
                .entry((at, hit.pitch))
                .and_modify(|v: &mut u8| {
                    collisions += 1;
                    *v = (*v).max(hit.velocity);
                })
                .or_insert(hit.velocity);
        }
        let mut next = stop;
        let mut previous = stop;
        for ((at, pitch), velocity) in attacks.into_iter().rev() {
            if at != previous {
                next = previous;
                previous = at;
            }
            // Never split a percussion attack into tied notes. The writer
            // fills any unused time with rests.
            let duration = if step == 160 {
                step
            } else {
                [720, 480, 360, 240, 180, 120, 90, 60, 30]
                    .into_iter()
                    .find(|&value| value <= next - at)
                    .unwrap()
            };
            result.push(QuantizedNote {
                pitch,
                velocity,
                start_tick: at,
                end_tick: at + duration,
                piano_staff: None,
                staccato: false,
            });
        }
    }
    result.sort_unstable_by_key(|n| (n.start_tick, n.pitch));
    Ok(QuantizedNotes {
        notes: result,
        collisions,
        clamped_onsets,
        truncated: 0,
    })
}

#[cfg(test)]
#[path = "../../tests/quantization/drums.rs"]
mod tests;
