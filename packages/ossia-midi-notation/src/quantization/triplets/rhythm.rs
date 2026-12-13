//! Compare isolated and consecutive 3:2 groups in performance time.

use super::Key;

pub(super) struct Candidate {
    pub count: usize,
    pub clear: bool,
    aligned: bool,
    offsets: [f64; 3],
    spread: f64,
}

impl Candidate {
    pub fn supports(&self, next: &Self) -> bool {
        let [a, b, c] = self.offsets;
        let [d, e, f] = next.offsets;
        let errors = [a, b, c, d, e, f];
        let residuals = fit(errors);
        let triplet = loss(&residuals);
        // Give each interpretation the same freedom to shift and drift.
        // Withhold support only for a substantially better binary fit.
        let mut best_binary = f64::INFINITY;
        for pattern in BINARY {
            let adjusted = std::array::from_fn(|i| errors[i] - pattern[i % 3]);
            let residual = fit(adjusted);
            let binary = loss(&residual);
            best_binary = best_binary.min(binary);
            // A binary interpretation must explain each onset to within
            // half the distance to the nearest dotted grid position.
            if binary * 4.0 < triplet && residual.iter().all(|x| x.abs() < 1.0 / 16.0) {
                return false;
            }
        }
        if self.aligned && next.aligned {
            return true;
        }
        // Rolled chords do not provide a reliable phase estimate.
        if self.spread.max(next.spread) >= 0.25 {
            return false;
        }
        // Prefer close interior attacks in both groups. For a looser
        // group require a clear advantage over every binary template.
        residuals.iter().all(|x| x.abs() < 0.25)
            && (residuals
                .as_chunks::<3>()
                .0
                .iter()
                .all(|r| r[1].abs() + r[2].abs() < 0.25)
                || (triplet * 2.0 < best_binary && triplet < 6.0 * 0.125_f64.powi(2)))
    }
}

// Onset offsets from equal thirds, measured in triplet slots.
// Straight 2+2+4, 2+4+2, 4+2+2 and all rotations of 3+3+2.
const BINARY: [[f64; 3]; 6] = [
    [0.0, -0.25, -0.5],
    [0.0, -0.25, 0.25],
    [0.0, 0.5, 0.25],
    [0.0, 0.125, 0.25],
    [0.0, 0.125, -0.125],
    [0.0, -0.25, -0.125],
];

fn loss(errors: &[f64]) -> f64 {
    errors.iter().map(|e| e * e).sum()
}

fn fit(errors: [f64; 6]) -> [f64; 6] {
    // Fit one phase and linear drift across both groups. The six
    // indices have mean 2.5 and sum of squared deviations 17.5.
    let phase = errors.iter().sum::<f64>() / 6.0;
    let slope = errors
        .iter()
        .enumerate()
        .map(|(i, e)| (i as f64 - 2.5) * e)
        .sum::<f64>()
        / 17.5;
    std::array::from_fn(|i| (errors[i] - phase - slope * (i as f64 - 2.5)) / (1.0 + slope))
}

pub(super) fn candidate(keys: &[Key], start: u64, step: u64) -> Option<Candidate> {
    let unit = step as f64;
    // A straight sixteenth spans 3/4 of a triplet unit. Restrict the
    // initial search to half that distance on either side.
    const WINDOW: f64 = 0.375;
    let mut count = 0;
    let mut clear = true;
    let mut offsets = [0.0; 3];
    let mut spread = 0.0_f64;
    let mut aligned = true;
    let mut error = 0.0;
    for (slot, center) in offsets.iter_mut().enumerate() {
        let target = start as f64 + slot as f64 * unit;
        let mut pitches = 0_u128;
        let (mut early, mut late) = (1.0_f64, -1.0_f64);
        while let Some(key) = keys.get(count) {
            let offset = (key.onset - target) / unit;
            // Stay inside disjoint windows. The extra margin is usable
            // only with the adjacent group's timing evidence.
            if offset >= WINDOW {
                break;
            }
            if slot == 0 && key.sustains(start, step) {
                count += 1;
                continue;
            }
            let bit = 1_u128 << key.pitch;
            let gate = (key.release - key.onset) / unit;
            if pitches & bit != 0 || offset <= -WINDOW || !(0.25..=2.0).contains(&gate) {
                return None;
            }
            pitches |= bit;
            early = early.min(offset);
            late = late.max(offset);
            clear &= offset.abs() < 0.125 && (0.5..=1.5).contains(&gate);
            count += 1;
        }
        if pitches == 0 {
            return None;
        }
        *center = (early + late) * 0.5;
        spread = spread.max(late - early);
        let worst = early.abs().max(late.abs());
        aligned &= worst < 0.25;
        if slot != 0 {
            error += worst;
        }
    }
    let gap = keys
        .get(count)
        .map_or(f64::INFINITY, |k| (k.onset - start as f64) / unit);
    if gap < 3.0 - WINDOW {
        return None;
    }
    aligned &= error < 0.25 && gap >= 2.75;
    // Even a single evenly centered 3+2+3 pattern can fall just inside
    // the isolated triplet window. Require a clear advantage to veto it.
    if clear
        && BINARY.iter().any(|pattern| {
            let adjusted: [f64; 3] = std::array::from_fn(|i| offsets[i] - pattern[i]);
            adjusted.iter().all(|x| x.abs() < 1.0 / 32.0) && loss(&adjusted) * 4.0 < loss(&offsets)
        })
    {
        clear = false;
    }
    Some(Candidate {
        count,
        clear: clear && aligned,
        aligned,
        offsets,
        spread,
    })
}

// A short slice of a freely timed trill can coincide with a triplet.
// Look two groups to each side for the same alternating pair. Preserve
// metrical alternations whose surrounding attacks share the same pulse.
pub(super) fn free_alternation(keys: &[Key], first: usize, step: u64) -> bool {
    let first_pitch = keys[first].pitch;
    let second_pitch = keys[first + 1].pitch;
    if keys[first + 2].pitch != first_pitch
        || !(1..=2).contains(&first_pitch.abs_diff(second_pitch))
    {
        return false;
    }
    let unit = step as f64;
    let phase = (keys[first].onset + keys[first + 1].onset + keys[first + 2].onset) / 3.0 - unit;
    let mut surrounding = 0;
    let mut displaced = 0;
    for direction in [-1_isize, 1] {
        for i in 1..=6 {
            let slot = if direction < 0 { -i } else { 2 + i };
            let Some(key) = first.checked_add_signed(slot).and_then(|j| keys.get(j)) else {
                break;
            };
            let prior = &keys[first.checked_add_signed(slot - direction).unwrap()];
            let gap = (key.onset - prior.onset).abs() / unit;
            let expected = if slot % 2 == 0 {
                first_pitch
            } else {
                second_pitch
            };
            if key.pitch != expected || !(0.5..=1.5).contains(&gap) {
                break;
            }
            surrounding += 1;
            if ((key.onset - phase) / unit - slot as f64).abs() > 0.25 {
                displaced += 1;
            }
        }
    }
    surrounding >= 3 && displaced * 2 >= surrounding
}
