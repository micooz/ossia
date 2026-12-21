//! Neural Semi-CRF backward Viterbi decoding, attribute decoding and stitching.
use std::collections::HashMap;

/// A decoded Transkun event: MIDI note (`pitch >= 21`) or pedal (`-64` sustain, `-67` soft).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Note {
    pub start: f64,
    pub end: f64,
    pub pitch: i32,
    pub velocity: u8,
    pub has_onset: bool,
    pub has_offset: bool,
}

/// Exact port of `NeuralSemiCRFInterval.viterbiBackward` with `noiseScore = 0`.
/// `scores` has shape `[t, t, n_symbols]` laid out as `scores[(e * t + b) * n_symbols + k]`.
pub(super) fn viterbi_backward(
    scores: &[f32],
    t: usize,
    n_symbols: usize,
    forced_start_pos: Option<&[usize]>,
) -> Vec<Vec<(usize, usize)>> {
    assert_eq!(scores.len(), t * t * n_symbols);
    if t == 0 {
        return vec![Vec::new(); n_symbols];
    }
    let mut result = Vec::with_capacity(n_symbols);
    let mut q = vec![0.0f64; t];
    let mut ptr = vec![-1i32; t.saturating_sub(1)];

    for k in 0..n_symbols {
        let diag = |pos: usize| -> f64 { f64::from(scores[(pos * t + pos) * n_symbols + k]) };
        q[t - 1] = diag(t - 1).max(0.0);

        for b in (0..t - 1).rev() {
            // Option 0: skip frame b to b+1 (noiseScore == 0).
            let mut best_v = q[b + 1];
            let mut best_sel = -1i32;
            for e in (b + 1)..t {
                let candidate = q[e] + f64::from(scores[(e * t + b) * n_symbols + k]);
                if candidate > best_v {
                    best_v = candidate;
                    best_sel = (e - (b + 1)) as i32;
                }
            }
            ptr[b] = best_sel;
            q[b] = best_v + diag(b).max(0.0);
        }

        let mut intervals = Vec::new();
        let mut j = forced_start_pos.map_or(0, |starts| starts[k]).min(t - 1);
        while j < t - 1 {
            if diag(j) > 0.0 {
                intervals.push((j, j));
            }
            let sel = ptr[j];
            if sel < 0 {
                j += 1;
            } else {
                let e = j + 1 + sel as usize;
                intervals.push((j, e));
                j = e;
            }
        }
        if diag(t - 1) > 0.0 {
            intervals.push((t - 1, t - 1));
        }
        result.push(intervals);
    }
    result
}

/// Mean of `torch.distributions.ContinuousBernoulli(logits=logit)`.
pub(super) fn continuous_bernoulli_mean(logit: f64) -> f64 {
    if logit.abs() < 1e-3 {
        return 0.5 + logit / 12.0 - logit * logit * logit / 720.0;
    }
    let p = 1.0 / (1.0 + (-logit).exp());
    let denom = 2.0 * p - 1.0;
    if denom.abs() < 1e-12 {
        return 0.5;
    }
    (p / denom - 1.0 / logit).clamp(0.0, 1.0)
}

/// Map a raw `refinedOFPredictor` logit to a sub-frame offset in `[-0.5, 0.5]` frames.
pub(super) fn refine_offset(logit: f32) -> f64 {
    let mean = continuous_bernoulli_mean(f64::from(logit));
    ((mean - 0.5) / 0.99).clamp(-0.5, 0.5)
}

/// Build the `[N, 768]` attribute tensor `[ctx_a, ctx_b, ctx_a * ctx_b]` for decoded intervals.
/// `ctx` has shape `[n_symbols, t, 256]`.
pub(super) fn gather_interval_features(
    ctx: &[f32],
    t: usize,
    intervals_by_track: &[Vec<(usize, usize)>],
) -> Vec<f32> {
    const D: usize = 256;
    let total: usize = intervals_by_track.iter().map(Vec::len).sum();
    let mut attr = Vec::with_capacity(total * D * 3);
    for (k, intervals) in intervals_by_track.iter().enumerate() {
        let track_base = k * t * D;
        for &(b, e) in intervals {
            let a_slice = &ctx[track_base + b * D..track_base + (b + 1) * D];
            let b_slice = &ctx[track_base + e * D..track_base + (e + 1) * D];
            attr.extend_from_slice(a_slice);
            attr.extend_from_slice(b_slice);
            for i in 0..D {
                attr.push(a_slice[i] * b_slice[i]);
            }
        }
    }
    attr
}

/// Convert interval endpoints and attribute head outputs into segment-local notes and `lastP`.
pub(super) fn assemble_segment_notes(
    intervals_by_track: &[Vec<(usize, usize)>],
    symbols: &[i32],
    vel_logits: &[f32],
    of_raw: &[f32],
    frame_dur: f64,
    last_frame_idx: usize,
) -> (Vec<Note>, Vec<usize>) {
    let mut notes = Vec::new();
    let mut last_p = Vec::with_capacity(symbols.len());
    let mut idx = 0usize;

    for (j, &symbol) in symbols.iter().enumerate() {
        let mut last_end = 0.0f64;
        let mut cur_last_p = 0usize;
        for &(b, e) in &intervals_by_track[j] {
            let vel_row = &vel_logits[idx * 128..(idx + 1) * 128];
            let velocity = vel_row
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| a.total_cmp(b))
                .map_or(64, |(v, _)| v as u8);
            let of_row = &of_raw[idx * 4..(idx + 1) * 4];
            let off_a = refine_offset(of_row[0]);
            let off_b = refine_offset(of_row[1]);
            let has_onset = b > 0 || of_row[2] > 0.0;
            let has_offset = e < last_frame_idx || of_row[3] > 0.0;

            let mut start = (b as f64 + off_a) * frame_dur;
            let mut end = (e as f64 + off_b) * frame_dur;
            start = start.max(last_end);
            end = end.max(start + 1e-8);
            last_end = end;

            notes.push(Note {
                start,
                end,
                pitch: symbol,
                velocity,
                has_onset,
                has_offset,
            });
            if has_offset {
                cur_last_p = e;
            }
            idx += 1;
        }
        last_p.push(cur_last_p);
    }

    notes.sort_by(|a, b| {
        a.start
            .total_cmp(&b.start)
            .then_with(|| a.end.total_cmp(&b.end))
            .then_with(|| a.pitch.cmp(&b.pitch))
    });
    (notes, last_p)
}

/// Merge segment notes across boundaries and resolve same-pitch overlaps (`TransKun.transcribe`).
pub(super) fn stitch_and_resolve(
    segments: Vec<Vec<Note>>,
    duration: f64,
) -> Vec<Note> {
    let mut by_pitch: HashMap<i32, Vec<Note>> = HashMap::new();
    for seg_notes in segments {
        for note in seg_notes {
            let list = by_pitch.entry(note.pitch).or_default();
            if let Some(last) = list.last_mut() {
                if note.start < last.end {
                    if note.has_onset {
                        *last = note;
                    } else {
                        last.has_offset = note.has_offset;
                        last.end = note.end.max(last.end);
                    }
                    continue;
                }
            }
            if note.has_onset {
                list.push(note);
            }
        }
    }

    let mut all = Vec::new();
    for mut list in by_pitch.into_values() {
        if let Some(last) = list.last_mut() {
            last.has_offset = true;
        }
        for note in list {
            if note.has_offset {
                all.push(note);
            }
        }
    }

    resolve_overlapping(all, duration)
}

fn resolve_overlapping(mut notes: Vec<Note>, duration: f64) -> Vec<Note> {
    notes.sort_by(|a, b| {
        a.start
            .total_cmp(&b.start)
            .then_with(|| a.end.total_cmp(&b.end))
            .then_with(|| a.pitch.cmp(&b.pitch))
    });

    let mut out: Vec<Note> = Vec::with_capacity(notes.len());
    let mut last_idx_by_pitch: HashMap<i32, usize> = HashMap::new();
    for mut note in notes {
        if let Some(&prev_idx) = last_idx_by_pitch.get(&note.pitch) {
            if out[prev_idx].end > note.start {
                out[prev_idx].end = note.start;
            }
        }
        note.end = note.end.min(duration);
        let idx = out.len();
        last_idx_by_pitch.insert(note.pitch, idx);
        out.push(note);
    }

    out.retain(|n| n.start < n.end && n.start < duration);
    out.sort_by(|a, b| {
        a.start
            .total_cmp(&b.start)
            .then_with(|| a.end.total_cmp(&b.end))
            .then_with(|| a.pitch.cmp(&b.pitch))
    });
    out
}
