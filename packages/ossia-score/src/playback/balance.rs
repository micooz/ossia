use super::{matching::Attack, MeasureTime};
use std::collections::HashSet;

// Work from the printed attacks before graces and rolled chords move
// individual keys. A repeated notehead can identify more than one visit.
pub(super) fn apply(mut hands: [Vec<usize>; 2], times: &[MeasureTime], notes: &mut [Attack]) {
    for hand in &mut hands {
        hand.sort_unstable();
        hand.dedup();
    }
    for bar in times {
        let slice = hands.each_ref().map(|hand| {
            let at = |tick| hand.partition_point(|&i| notes[i].1 < tick);
            &hand[at(bar.start_tick)..at(bar.end_tick)]
        });
        shape(slice, notes);
    }
}

struct Pattern {
    lowest: u8,
    highest: u8,
    moving: HashSet<usize>,
    repeated: HashSet<usize>,
    accompaniment: bool,
}

impl Pattern {
    fn read(indices: &[usize], notes: &[Attack]) -> Option<Self> {
        let mut chords = indices
            .chunk_by(|&a, &b| notes[a].1 == notes[b].1)
            .map(|row| row.to_vec())
            .collect::<Vec<_>>();
        if !(3..=24).contains(&chords.len()) || chords.iter().any(|row| row.len() > 6) {
            return None;
        }
        let pitch = |i: usize| notes[i].0.pitch;
        for chord in &mut chords {
            chord.sort_unstable_by_key(|&i| pitch(i));
        }

        // Check successive chord members from both ends. This keeps inner
        // melodies and octave doublings, including when chord sizes change.
        let mut moving = HashSet::new();
        let width = chords.iter().map(Vec::len).max()?;
        for rank in 0..width {
            for high in [false, true] {
                let line = chords
                    .iter()
                    .filter_map(|row| {
                        if high {
                            row.iter().rev().nth(rank)
                        } else {
                            row.get(rank)
                        }
                    })
                    .copied()
                    .collect::<Vec<_>>();
                if line.len() * 4 < chords.len() * 3
                    || line.iter().map(|&i| pitch(i)).collect::<HashSet<_>>().len() < 3
                {
                    continue;
                }
                let intervals = line
                    .windows(2)
                    .map(|pair| pitch(pair[0]).abs_diff(pitch(pair[1])))
                    .collect::<Vec<_>>();
                let steps = intervals.iter().filter(|&&v| (1..=5).contains(&v)).count();
                if steps >= 2
                    && steps * 2 >= intervals.len()
                    && intervals.iter().any(|v| matches!(v, 1 | 2))
                    && intervals.iter().filter(|&&v| v > 5).count() * 3 <= intervals.len()
                {
                    moving.extend(line)
                }
            }
        }

        // A regular pulse and recurring pitches provide independent
        // accompaniment evidence. A quiet or low part alone is insufficient.
        let mut spacing = chords
            .windows(2)
            .map(|w| notes[w[1][0]].1 - notes[w[0][0]].1)
            .collect::<Vec<_>>();
        spacing.sort_unstable();
        let median = spacing[spacing.len() / 2];
        let regular = spacing
            .iter()
            .filter(|&&delta| delta.abs_diff(median) <= median / 8)
            .count();
        let mut repeated = HashSet::new();
        let mut returns = 0;
        for (i, row) in chords.iter().enumerate().skip(1) {
            for &note in row {
                if let Some(&prev) = chords[i.saturating_sub(4)..i]
                    .iter()
                    .rev()
                    .flatten()
                    .find(|&&prev| pitch(prev) == pitch(note))
                {
                    repeated.insert(prev);
                    repeated.insert(note);
                    returns += 1;
                }
            }
        }
        let lowest = indices.iter().map(|&i| pitch(i)).min()?;
        let highest = indices.iter().map(|&i| pitch(i)).max()?;
        // Two alternating neighbours can be a trill or a second melody.
        // Require a repeated pitch or an actual harmonic interval.
        let same_bass = chords
            .windows(2)
            .filter(|w| pitch(w[0][0]) == pitch(w[1][0]))
            .count();
        let accompaniment = (same_bass * 2 >= spacing.len() || highest - lowest >= 3)
            && regular * 3 >= spacing.len() * 2
            && returns * 2 >= indices.len() - chords[0].len()
            && repeated.len() * 2 >= indices.len();
        Some(Self {
            lowest,
            highest,
            moving,
            repeated,
            accompaniment,
        })
    }
}

fn shape(hands: [&[usize]; 2], notes: &mut [Attack]) {
    let [Some(upper), Some(lower)] = hands.map(|indices| Pattern::read(indices, notes)) else {
        return;
    };
    let (lead, support, lower_support) = match (upper.moving.is_empty(), lower.moving.is_empty()) {
        (false, true) if lower.accompaniment => (&upper, &lower, true),
        (true, false) if upper.accompaniment => (&lower, &upper, false),
        _ => return,
    };
    // Crossing parts and passages in unison do not identify a foreground.
    let mut from = f64::INFINITY;
    let mut until: f64 = 0.;
    for &i in &lead.moving {
        let note = &notes[i].0;
        if (lower_support && note.pitch <= support.highest)
            || (!lower_support && note.pitch >= support.lowest)
        {
            return;
        }
        from = from.min(note.start_seconds);
        until = until.max(note.start_seconds + note.duration_seconds);
    }
    // Keep a stable level for each bass pitch, even if a recurring chord
    // loses its root on weak beats. Never turn down a solo response.
    for &i in hands[usize::from(lower_support)] {
        let n = &mut notes[i].0;
        if n.start_seconds >= from && n.start_seconds < until {
            let bass = lower_support && n.pitch == support.lowest && n.pitch <= 48;
            n.piano_balance_gain = Some(if bass { 0.90 } else { 0.79 });
        }
    }
    // Within the melody hand, leave uncertain or independently moving
    // members alone, reducing only the recurring background.
    for &i in lead.repeated.difference(&lead.moving) {
        let n = &mut notes[i].0;
        if n.start_seconds >= from && n.start_seconds < until {
            n.piano_balance_gain = Some(0.83);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/playback/balance.rs"]
mod tests;
