//! Choose a common subdivision for simultaneous piano attacks.

use super::{NotationGrid, PerformanceNote, SIXTEENTH};
use ossia_types::AppError;
use std::collections::BTreeMap;

const STEPS: [u64; 4] = [SIXTEENTH, 60, 30, 15];

#[derive(Default)]
struct Quarter {
    // Minimize lost repetitions first, then distinct keys merged into a chord.
    losses: [(usize, usize); STEPS.len()],
    linked_to_next: bool,
}

pub(super) fn subdivisions(
    grid: &NotationGrid,
    notes: &[PerformanceNote],
    staves: &[u8],
) -> Result<BTreeMap<u64, u64>, AppError> {
    let mut timeline: Vec<_> = notes.iter().zip(staves).collect();
    timeline.sort_by(|a, b| a.0.start_seconds.total_cmp(&b.0.start_seconds));
    let mut quarters = BTreeMap::new();
    let mut by_pitch = [None; 128];
    let mut by_staff: [Option<(&PerformanceNote, f64)>; 2] = [None; 2];
    for (note, &staff) in timeline {
        let onset = grid.position(note.start_seconds)?.max(0.0);
        if let Some(previous) = by_pitch[note.pitch as usize].replace(onset) {
            record_pair(&mut quarters, previous, onset, true);
        }
        // Preserve short runs and ornaments without treating the spread of
        // an overlapping chord as evidence for a faster subdivision.
        let staff = usize::from(staff);
        if let Some((prev, start)) = by_staff[staff].replace((note, onset)) {
            if note.pitch != prev.pitch && prev.end_seconds <= note.start_seconds {
                record_pair(&mut quarters, start, onset, false);
            }
        }
    }

    // Rounding inside quarter boundaries is monotone. If any candidate
    // merges a pair across a boundary, resolve both sides together.
    let mut steps = BTreeMap::new();
    let mut pending = quarters.into_iter().peekable();
    while let Some((first, mut quarter)) = pending.next() {
        let mut last = first;
        while quarter.linked_to_next {
            last += 1;
            let Some((_, next)) = pending.next_if(|(q, _)| *q == last) else {
                break;
            };
            for (cost, extra) in quarter.losses.iter_mut().zip(next.losses) {
                cost.0 += extra.0;
                cost.1 += extra.1;
            }
            quarter.linked_to_next = next.linked_to_next;
        }
        // STEPS is ordered coarsest first to break ties.
        let best = (0..STEPS.len()).min_by_key(|&i| quarter.losses[i]).unwrap();
        for q in first..=last {
            steps.insert(q, STEPS[best]);
        }
    }
    Ok(steps)
}

fn record_pair(quarters: &mut BTreeMap<u64, Quarter>, a: f64, b: f64, repeated: bool) {
    if a == b || b - a > SIXTEENTH as f64 / 480.0 {
        return;
    }
    // A finer grid can merge a different pair straddling a coarse midpoint.
    for (i, step) in STEPS.into_iter().enumerate() {
        let units = 480.0 / step as f64;
        if (a * units).round_ties_even() != (b * units).round_ties_even() {
            continue;
        }
        let quarter = quarters.entry(a as u64).or_default();
        quarter.linked_to_next |= a as u64 != b as u64;
        if repeated {
            quarter.losses[i].0 += 1;
        } else {
            quarter.losses[i].1 += 1;
        }
    }
}
