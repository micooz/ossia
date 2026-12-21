//! RMVPE F0 decoding, ROSVOT boundary regulation, attention pooling and note assembly.

const RMVPE_CLASSES: usize = 360;
const RMVPE_CONST: f64 = 1_997.379_408_437_619;
const RMVPE_THRED: f32 = 0.03;
const RMVPE_FMIN: f64 = 30.0;
const RMVPE_FMAX: f64 = 12_000.0;
const RMVPE_GLITCH_GAP: usize = 6;

const COARSE_F0_MIN: f64 = 50.0;
const COARSE_F0_MAX: f64 = 900.0;
const COARSE_F0_BIN: f64 = 256.0;

const NOTE_START: usize = 30;
const NOTE_NUM: usize = 85;
const DEFAULT_VELOCITY: u8 = 100;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Note {
    pub start: f64,
    pub end: f64,
    pub pitch: u8,
    pub velocity: u8,
}

/// Convert RMVPE `hidden [T, 360]` to postprocessed F0 in Hz at 100 fps (`to_local_average_f0` + `postprocess`).
pub(super) fn rmvpe_hidden_to_f0(hidden: &[f32], n_frames: usize) -> Vec<f64> {
    let mut f0 = vec![0.0f64; n_frames];
    for t in 0..n_frames {
        let row = &hidden[t * RMVPE_CLASSES..(t + 1) * RMVPE_CLASSES];
        let mut center = 0usize;
        let mut best = f32::NEG_INFINITY;
        for (i, &v) in row.iter().enumerate() {
            if v > best {
                best = v;
                center = i;
            }
        }
        if best < RMVPE_THRED {
            continue;
        }
        let lo = center.saturating_sub(4);
        let hi = (center + 5).min(RMVPE_CLASSES);
        let mut prod = 0.0f64;
        let mut wsum = 0.0f64;
        for (i, &v) in row[lo..hi].iter().enumerate() {
            let idx = lo + i;
            let w = f64::from(v);
            prod += w * (idx as f64 * 20.0 + RMVPE_CONST);
            wsum += w;
        }
        if wsum > 0.0 {
            let cents = prod / wsum;
            let hz = 10.0 * 2.0f64.powf(cents / 1200.0);
            if (RMVPE_FMIN..=RMVPE_FMAX).contains(&hz) {
                f0[t] = hz;
            }
        }
    }

    // Glitch suppression matching `RMVPE.postprocess(..., min_gap=6)`.
    if f0.len() > RMVPE_GLITCH_GAP + 1 {
        for idx in 0..f0.len() - RMVPE_GLITCH_GAP - 1 {
            if f0[idx] == 0.0 && f0[idx + RMVPE_GLITCH_GAP + 1] == 0.0 {
                let sum: f64 = f0[idx..=idx + RMVPE_GLITCH_GAP + 1].iter().sum();
                if sum > 0.0 {
                    for v in &mut f0[idx..=idx + RMVPE_GLITCH_GAP + 1] {
                        *v = 0.0;
                    }
                }
            }
        }
    }
    f0
}

fn resample_align_curve(
    points: &[f64],
    orig_dt: f64,
    target_dt: f64,
    align_len: usize,
) -> Vec<f64> {
    if points.is_empty() || align_len == 0 {
        return vec![0.0; align_len];
    }
    if points.len() == 1 {
        return vec![points[0]; align_len];
    }
    let t_max = (points.len() - 1) as f64 * orig_dt;
    let mut curve = Vec::with_capacity(align_len);
    let mut k = 0usize;
    loop {
        let t = k as f64 * target_dt;
        if t >= t_max || curve.len() == align_len {
            break;
        }
        let pos = t / orig_dt;
        let i0 = (pos.floor() as usize).min(points.len() - 2);
        let frac = pos - i0 as f64;
        curve.push(points[i0] * (1.0 - frac) + points[i0 + 1] * frac);
        k += 1;
    }
    let fill = *curve.last().unwrap_or(&points[points.len() - 1]);
    while curve.len() < align_len {
        curve.push(fill);
    }
    curve.truncate(align_len);
    curve
}

/// Align 100 fps RMVPE F0 to ROSVOT 24 kHz / 128 hop frames and quantize into `(pitch_coarse, uv)`.
pub(super) fn align_f0_to_rosvot(
    f0_100hz: &[f64],
    real_len: usize,
    padded_len: usize,
) -> (Vec<i64>, Vec<i64>) {
    let target_dt = 128.0 / 24_000.0;
    let uv_src: Vec<f64> = f0_100hz
        .iter()
        .map(|&v| if v == 0.0 { 1.0 } else { 0.0 })
        .collect();
    let mut f0_res = resample_align_curve(f0_100hz, 0.01, target_dt, real_len);
    let uv_interp = resample_align_curve(&uv_src, 0.01, target_dt, real_len);
    let mut uv_bool = vec![false; real_len];
    for t in 0..real_len {
        uv_bool[t] = uv_interp[t] > 0.5 || f0_res[t] <= 0.0;
        if uv_bool[t] {
            f0_res[t] = 0.0;
        }
    }

    // Match `norm_interp_f0` -> `pad_or_cut_xd(..., padded_len)` -> `denorm_f0` -> `f0_to_coarse`.
    let mut log_f0 = vec![0.0f64; real_len];
    let mut voiced_idx = Vec::new();
    for t in 0..real_len {
        if !uv_bool[t] {
            log_f0[t] = (f0_res[t] + 1e-8).log2();
            voiced_idx.push(t);
        }
    }
    if !voiced_idx.is_empty() && voiced_idx.len() < real_len {
        let mut cursor = 0usize;
        for t in 0..real_len {
            if uv_bool[t] {
                while cursor < voiced_idx.len() && voiced_idx[cursor] < t {
                    cursor += 1;
                }
                log_f0[t] = if cursor == 0 {
                    log_f0[voiced_idx[0]]
                } else if cursor >= voiced_idx.len() {
                    log_f0[voiced_idx[voiced_idx.len() - 1]]
                } else {
                    let i0 = voiced_idx[cursor - 1];
                    let i1 = voiced_idx[cursor];
                    let alpha = (t - i0) as f64 / (i1 - i0) as f64;
                    log_f0[i0] * (1.0 - alpha) + log_f0[i1] * alpha
                };
            }
        }
    }

    let f0_mel_min = 1127.0 * (1.0 + COARSE_F0_MIN / 700.0).ln();
    let f0_mel_max = 1127.0 * (1.0 + COARSE_F0_MAX / 700.0).ln();

    let mut pitch_coarse = vec![1i64; padded_len];
    let mut uv_out = vec![0i64; padded_len];
    for t in 0..padded_len {
        let is_uv = t < real_len && uv_bool[t];
        uv_out[t] = i64::from(is_uv);
        let denorm = if is_uv {
            0.0
        } else if t < real_len {
            2.0f64.powf(log_f0[t]).clamp(COARSE_F0_MIN, COARSE_F0_MAX)
        } else {
            // Zero-padded tail: 2^0 = 1.0 clamped to COARSE_F0_MIN -> coarse bin 1.
            COARSE_F0_MIN
        };
        let mut mel = 1127.0 * (1.0 + denorm / 700.0).ln();
        if mel > 0.0 {
            mel = (mel - f0_mel_min) * (COARSE_F0_BIN - 2.0) / (f0_mel_max - f0_mel_min) + 1.0;
        }
        mel = mel.clamp(1.0, COARSE_F0_BIN - 1.0);
        pitch_coarse[t] = (mel + 0.5).floor() as i64;
    }
    (pitch_coarse, uv_out)
}

/// Exact port of `modules/rosvot/rosvot.py::regulate_boundary` for batch size 1.
pub(super) fn regulate_boundary(
    bd_logits: &[f32],
    threshold: f32,
    min_gap: usize,
    ref_bd: Option<&[i64]>,
    ref_bd_min_gap: usize,
    valid_len: usize,
) -> Vec<i64> {
    let n = bd_logits.len();
    let probs: Vec<f32> = bd_logits
        .iter()
        .map(|&x| 1.0 / (1.0 + (-x).exp()))
        .collect();
    let mut bd_res = vec![0i64; n];

    let mut last_bd_idx: isize = -1;
    let mut start: isize = -1;
    for j in 0..n {
        if probs[j] > threshold {
            if start < 0 {
                start = j as isize;
            }
        } else if start >= 0 && (start as usize) < j {
            let s = start as usize;
            let mut bd_idx = s;
            if j - 1 > s {
                let mut best = probs[s];
                for (offset, &p) in probs[s..j].iter().enumerate() {
                    if p > best {
                        best = p;
                        bd_idx = s + offset;
                    }
                }
            }
            if last_bd_idx > 0 && (bd_idx as isize - last_bd_idx) < min_gap as isize {
                // Match Python `round((bd_idx + last_bd_idx) / 2)` (banker's rounding on .5).
                let sum = bd_idx + last_bd_idx as usize;
                bd_res[last_bd_idx as usize] = 0;
                bd_idx = if sum.is_multiple_of(2) {
                    sum / 2
                } else {
                    let half = sum / 2;
                    if half.is_multiple_of(2) {
                        half
                    } else {
                        half + 1
                    }
                };
            }
            bd_res[bd_idx] = 1;
            last_bd_idx = bd_idx as isize;
            start = -1;
        }
    }

    if let Some(ref_bd) = ref_bd {
        if ref_bd_min_gap > 0 {
            for j in 0..ref_bd.len().min(n) {
                if ref_bd[j] == 1 {
                    let lo = j.saturating_sub(ref_bd_min_gap);
                    let hi = (j + ref_bd_min_gap).min(n);
                    let seg_sum: i64 = bd_res[lo..hi].iter().sum();
                    if seg_sum == 0 {
                        bd_res[j] = 1;
                    } else if seg_sum == 1 && bd_res[j] != 1 {
                        bd_res[lo..hi].copy_from_slice(&ref_bd[lo..hi]);
                    } else if seg_sum > 1 {
                        for k in 1..=ref_bd_min_gap {
                            let left = j.saturating_sub(k);
                            if bd_res[left] == 1 && ref_bd[left] != 1 {
                                bd_res[left] = 0;
                                break;
                            }
                            let right = (j + k).min(n - 1);
                            if bd_res[right] == 1 && ref_bd[right] != 1 {
                                bd_res[right] = 0;
                                break;
                            }
                        }
                        bd_res[j] = 1;
                    }
                }
            }
        }
    }

    if n > 0 {
        bd_res[0] = 0;
        let tail_start = valid_len.saturating_sub(1).min(n - 1);
        for v in &mut bd_res[tail_start..] {
            *v = 0;
        }
    }
    bd_res
}

/// Exact port of `PitchDecoder`'s attention-weighted segment scatter-add (`[1, N, C]`).
pub(super) fn aggregate_note_features(
    feat: &[f32],
    attn: &[f32],
    note_bd: &[i64],
    n_frames: usize,
    hidden_size: usize,
    n_heads: usize,
) -> (Vec<f32>, usize) {
    let mut mel2note = Vec::with_capacity(n_frames);
    let mut cur = 0usize;
    for &b in note_bd.iter().take(n_frames) {
        if b > 0 {
            cur += b as usize;
        }
        mel2note.push(cur);
    }
    let n_notes = cur + 1;
    let mut agg = vec![0.0f32; n_notes * hidden_size];
    let mut denom = vec![0.0f32; n_notes];
    let inv_heads = 1.0 / n_heads as f32;

    for t in 0..n_frames {
        let note_idx = mel2note[t];
        let a_row = &attn[t * n_heads..(t + 1) * n_heads];
        let mean_attn: f32 = a_row.iter().sum::<f32>() * inv_heads;
        denom[note_idx] += mean_attn;
        let f_row = &feat[t * hidden_size..(t + 1) * hidden_size];
        let dst = &mut agg[note_idx * hidden_size..(note_idx + 1) * hidden_size];
        for c in 0..hidden_size {
            dst[c] += f_row[c] * mean_attn;
        }
    }
    for n in 0..n_notes {
        let d = denom[n] + 1e-5;
        let dst = &mut agg[n * hidden_size..(n + 1) * hidden_size];
        for v in dst {
            *v /= d;
        }
    }
    (agg, n_notes)
}

/// Convert `note_bd` and `note_logits [N, C]` into discrete MIDI notes in seconds.
pub(super) fn assemble_notes(
    note_bd: &[i64],
    note_logits: &[f32],
    n_notes: usize,
    n_classes: usize,
    hop_size: usize,
    sample_rate: u32,
) -> Vec<Note> {
    if note_bd.len() < 2 {
        return Vec::new();
    }
    let mut intervals = Vec::new();
    let mut start = 0usize;
    for (i, &u) in note_bd.iter().enumerate().skip(1) {
        if u == 1 {
            intervals.push((start, i));
            start = i;
        }
    }
    intervals.push((start, note_bd.len() - 1));

    let sec_per_frame = hop_size as f64 / f64::from(sample_rate);
    let mut notes = Vec::new();
    for (idx, &(s, e)) in intervals.iter().take(n_notes).enumerate() {
        if e <= s {
            continue;
        }
        let row = &note_logits[idx * n_classes..(idx + 1) * n_classes];
        let mut best_cls = 0usize;
        let mut best_val = f32::NEG_INFINITY;
        for (c, &v) in row.iter().enumerate() {
            if v > best_val {
                best_val = v;
                best_cls = c;
            }
        }
        if !(NOTE_START..=NOTE_NUM).contains(&best_cls) {
            continue;
        }
        notes.push(Note {
            start: s as f64 * sec_per_frame,
            end: e as f64 * sec_per_frame,
            pitch: best_cls as u8,
            velocity: DEFAULT_VELOCITY,
        });
    }
    notes
}

/// Sort notes chronologically and trim any overlap at chunk boundaries (monophonic vocal line).
pub(super) fn resolve_overlaps(notes: &mut Vec<Note>) {
    notes.sort_by(|a, b| {
        a.start
            .total_cmp(&b.start)
            .then_with(|| a.end.total_cmp(&b.end))
    });
    let mut kept: Vec<Note> = Vec::with_capacity(notes.len());
    for note in notes.drain(..) {
        if let Some(prev) = kept.last_mut() {
            if prev.end > note.start {
                if prev.pitch == note.pitch && (note.start - prev.start).abs() < 0.02 {
                    prev.end = prev.end.max(note.end);
                    continue;
                }
                prev.end = note.start;
            }
        }
        if note.end > note.start {
            kept.push(note);
        }
    }
    kept.retain(|n| n.end > n.start);
    *notes = kept;
}
