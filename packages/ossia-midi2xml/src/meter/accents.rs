//! Use recurring chord accents to resolve ambiguous beats and bar starts.

use super::{path::MeterBar, scale::peaks};
use crate::{PulseCandidates, PulseTrack};
use ossia_types::AppError;

fn attacks(times: &[f64], t: f64, radius: f64) -> usize {
    times.partition_point(|x| *x <= t + radius) - times.partition_point(|x| *x < t - radius)
}

fn abrupt(beats: &[f64]) -> bool {
    beats.windows(3).any(|w| {
        let a = w[1] - w[0];
        let b = w[2] - w[1];
        a.max(b) > 1.5 * a.min(b)
    })
}

// A pulse decoder can start following subdivisions mid-phrase. Require
// independent evidence at both levels before replacing the selected track:
// the performed subdivisions must cover the piece and the strongest chord
// must recur at the same phase across bars.
pub(super) fn regular_track(
    selected: &PulseTrack,
    candidates: &PulseCandidates,
    times: &[f64],
) -> Result<Option<(PulseTrack, bool)>, AppError> {
    if !abrupt(&selected.beats)
        || !super::stable_count_changes(&selected.beats, &selected.downbeats, 8)?.is_empty()
    {
        return Ok(None);
    }
    let mut best = None;
    let mut best_score = 0.0;
    for track in [&candidates.adaptive, &candidates.meter, &candidates.guarded] {
        let beats = &track.beats;
        // A steady excerpt cannot explain a longer performance.
        if beats.len() < 9
            || abrupt(beats)
            || beats[0] - selected.beats[0] > beats[1] - beats[0]
            || selected.beats[selected.beats.len() - 1] - beats[beats.len() - 1]
                > beats[beats.len() - 1] - beats[beats.len() - 2]
        {
            continue;
        }
        let mut sizes = Vec::with_capacity(beats.len() - 1);
        let mut support = [0; 2];
        let mut contrast = [0.0; 2];
        for w in beats.windows(2) {
            let step = w[1] - w[0];
            let count = |phase: f64| attacks(times, w[0] + phase * step, (step / 8.0).min(0.055));
            let main = count(0.0);
            sizes.push(main);
            let half = count(0.5);
            let thirds = (count(1.0 / 3.0), count(2.0 / 3.0));
            for (i, (a, b)) in [(half, half), thirds].into_iter().enumerate() {
                if main > 0 && a > 0 && b > 0 {
                    support[i] += 1;
                    contrast[i] += main as f64 - (a + b) as f64 / 2.0;
                }
            }
        }
        let n = sizes.len();
        let level = usize::from(support[1] > support[0]);
        if support[level] * 3 < n * 2 || support[1 - level] * 3 >= n || contrast[level] <= 0.0 {
            continue;
        }
        for meter in 2..=4 {
            for phase in 0..meter {
                let groups = sizes[phase..].chunks_exact(meter);
                let bars = groups.len();
                if bars < 4 {
                    continue;
                }
                let clear = groups
                    .filter(|bar| bar[1..].iter().all(|&v| v < bar[0]))
                    .count();
                let score = clear as f64 / bars as f64 * support[level] as f64 / n as f64;
                if clear * 4 >= bars * 3 && score > best_score {
                    best_score = score;
                    best = Some((beats, phase, meter, level == 1));
                }
            }
        }
    }
    Ok(best.map(|(beats, phase, meter, compound)| {
        let downbeats = beats.iter().skip(phase).step_by(meter).copied().collect();
        (
            PulseTrack {
                beats: beats.clone(),
                downbeats,
            },
            compound,
        )
    }))
}

// Distinguish two-pulse bars from the two halves of a four-pulse bar.
// Compare adjacent groups to cancel local texture changes. Never move a
// detected change of meter or an irregular bar boundary.
pub(super) fn pair_simple_bars(
    bars: &[MeterBar],
    beats: &[f64],
    times: &[f64],
    views: &[Vec<[f32; 2]>],
) -> bool {
    // Eight pairs of complete bars plus their closing boundary.
    if bars.len() < 17
        || bars.iter().any(|b| b.template != 0)
        || bars.windows(2).any(|w| w[1].pulse - w[0].pulse != 2)
    {
        return false;
    }
    let mut sum = 0.0;
    let mut squares = 0.0;
    let mut contrast = [0.0; 3];
    let (pairs, _) = bars[..bars.len() - 1].as_chunks::<2>();
    let n = pairs.len() as f64;
    for pair in pairs {
        let a = beats[pair[0].pulse];
        let b = beats[pair[1].pulse];
        let density = |t| (attacks(times, t, 0.055) as f64).ln_1p();
        let difference = density(a) - density(b);
        sum += difference;
        squares += difference * difference;
        let first = peaks(a, 1, views);
        let second = peaks(b, 1, views);
        for i in 0..3 {
            contrast[i] += first[i] - second[i];
        }
    }
    // Require the paired mean to exceed two standard errors and the model
    // to favor the same phase in a majority of the central tempo views.
    let variance = (squares - sum * sum / n).max(0.0) / (n - 1.0);
    sum / n > 2.0 * (variance / n).sqrt() && contrast.iter().filter(|v| **v > 0.0).count() >= 2
}
