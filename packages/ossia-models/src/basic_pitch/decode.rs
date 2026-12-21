//! Polyphonic note decoding matching Spotify Basic Pitch `note_creation.py`.

const N_PITCHES: usize = 88;
const MAX_FREQ_IDX: usize = N_PITCHES - 1;
const MIDI_OFFSET: u8 = 21;
const ONSET_THRESH: f32 = 0.5;
const FRAME_THRESH: f32 = 0.3;
const MIN_NOTE_LEN: usize = 11; // round(127.7 / 1000 * (22050 / 256))
const ENERGY_TOL: usize = 11;
const N_DIFF: usize = 2;

const SAMPLE_RATE: f64 = 22_050.0;
const FFT_HOP: f64 = 256.0;
const ANNOT_N_FRAMES: usize = 172;
const AUDIO_N_SAMPLES: f64 = 43_844.0;
const MAGIC_ALIGNMENT_OFFSET: f64 = 0.0018;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Note {
    pub start: f64,
    pub end: f64,
    pub pitch: u8,
    pub velocity: u8,
}

/// Convert Basic Pitch frame index to wall-clock seconds (exact match with `model_frames_to_time`).
pub(super) fn frame_to_time(frame: usize) -> f64 {
    let original = frame as f64 * FFT_HOP / SAMPLE_RATE;
    let window_num = (frame / ANNOT_N_FRAMES) as f64;
    let window_offset = (FFT_HOP / SAMPLE_RATE)
        * (ANNOT_N_FRAMES as f64 - (AUDIO_N_SAMPLES / FFT_HOP))
        + MAGIC_ALIGNMENT_OFFSET;
    (original - window_offset * window_num).max(0.0)
}

/// Combine predicted onsets with positive frame-energy differences (`get_infered_onsets`).
pub(super) fn infer_onsets(onsets: &[f32], frames: &[f32], n_frames: usize) -> Vec<f32> {
    let mut diffs = vec![0.0f32; n_frames * N_PITCHES];
    let mut max_diff = 0.0f32;
    for t in N_DIFF..n_frames {
        for f in 0..N_PITCHES {
            let cur = frames[t * N_PITCHES + f];
            let mut min_d = f32::INFINITY;
            for n in 1..=N_DIFF {
                let prev = frames[(t - n) * N_PITCHES + f];
                min_d = min_d.min(cur - prev);
            }
            let v = min_d.max(0.0);
            diffs[t * N_PITCHES + f] = v;
            if v > max_diff {
                max_diff = v;
            }
        }
    }
    let max_onset = onsets.iter().copied().fold(0.0f32, f32::max);
    let scale = if max_diff > 0.0 && max_onset > 0.0 {
        max_onset / max_diff
    } else {
        0.0
    };
    onsets
        .iter()
        .zip(diffs.iter())
        .map(|(&o, &d)| o.max(d * scale))
        .collect()
}

/// Decode `[n_frames, 88]` frame and onset probability matrices into sorted, non-overlapping notes.
pub(super) fn decode(frames: &[f32], onsets: &[f32], n_frames: usize) -> Vec<Note> {
    if n_frames <= MIN_NOTE_LEN {
        return Vec::new();
    }
    let merged_onsets = infer_onsets(onsets, frames, n_frames);

    // Find strict local maxima along the time axis (`scipy.signal.argrelmax(..., axis=0)`).
    // Collect in reverse row-major order to match `onset_idx[0][::-1], onset_idx[1][::-1]`.
    let mut peaks = Vec::new();
    for t in (1..n_frames.saturating_sub(1)).rev() {
        for f in (0..N_PITCHES).rev() {
            let v = merged_onsets[t * N_PITCHES + f];
            if v >= ONSET_THRESH
                && v > merged_onsets[(t - 1) * N_PITCHES + f]
                && v > merged_onsets[(t + 1) * N_PITCHES + f]
            {
                peaks.push((t, f));
            }
        }
    }

    let mut remaining = frames.to_vec();
    let mut raw_notes: Vec<(usize, usize, u8, f32)> = Vec::new();

    for (start, f) in peaks {
        if start >= n_frames - 1 {
            continue;
        }
        let mut i = start + 1;
        let mut k = 0usize;
        while i < n_frames - 1 && k < ENERGY_TOL {
            if remaining[i * N_PITCHES + f] < FRAME_THRESH {
                k += 1;
            } else {
                k = 0;
            }
            i += 1;
        }
        i -= k;
        if i <= start + MIN_NOTE_LEN {
            continue;
        }
        clear_band(&mut remaining, start, i, f);
        let amp = mean_energy(frames, start, i, f);
        raw_notes.push((start, i, f as u8 + MIDI_OFFSET, amp));
    }

    // Melodia trick: recover sustained notes whose onset was missed.
    loop {
        let Some((best_idx, &best_val)) = remaining
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
        else {
            break;
        };
        if best_val <= FRAME_THRESH {
            break;
        }
        let i_mid = best_idx / N_PITCHES;
        let f = best_idx % N_PITCHES;
        remaining[best_idx] = 0.0;

        // Forward pass.
        let mut i = i_mid + 1;
        let mut k = 0usize;
        while i < n_frames - 1 && k < ENERGY_TOL {
            if remaining[i * N_PITCHES + f] < FRAME_THRESH {
                k += 1;
            } else {
                k = 0;
            }
            clear_frame_band(&mut remaining, i, f);
            i += 1;
        }
        let i_end = i.saturating_sub(1 + k);

        // Backward pass.
        let i_start = if i_mid == 0 {
            0
        } else {
            let mut bi = i_mid - 1;
            let mut bk = 0usize;
            while bi > 0 && bk < ENERGY_TOL {
                if remaining[bi * N_PITCHES + f] < FRAME_THRESH {
                    bk += 1;
                } else {
                    bk = 0;
                }
                clear_frame_band(&mut remaining, bi, f);
                bi -= 1;
            }
            bi + 1 + bk
        };

        if i_end <= i_start + MIN_NOTE_LEN {
            continue;
        }
        let amp = mean_energy(frames, i_start, i_end, f);
        raw_notes.push((i_start, i_end, f as u8 + MIDI_OFFSET, amp));
    }

    let mut notes: Vec<Note> = raw_notes
        .into_iter()
        .map(|(s, e, pitch, amp)| {
            let start = frame_to_time(s);
            let end = frame_to_time(e).max(start + 1.0 / 768.0);
            let velocity = (amp * 127.0).round().clamp(1.0, 127.0) as u8;
            Note {
                start,
                end,
                pitch,
                velocity,
            }
        })
        .collect();

    resolve_same_pitch_overlaps(&mut notes);
    notes
}

fn clear_frame_band(remaining: &mut [f32], t: usize, f: usize) {
    let row = t * N_PITCHES;
    remaining[row + f] = 0.0;
    if f < MAX_FREQ_IDX {
        remaining[row + f + 1] = 0.0;
    }
    if f > 0 {
        remaining[row + f - 1] = 0.0;
    }
}

fn clear_band(remaining: &mut [f32], start: usize, end: usize, f: usize) {
    for t in start..end {
        clear_frame_band(remaining, t, f);
    }
}

fn mean_energy(frames: &[f32], start: usize, end: usize, f: usize) -> f32 {
    let count = end.saturating_sub(start);
    if count == 0 {
        return 0.0;
    }
    let sum: f32 = (start..end).map(|t| frames[t * N_PITCHES + f]).sum();
    sum / count as f32
}

/// Sort notes chronologically and trim same-pitch overlaps so MIDI note-on/off pairs stay clean.
fn resolve_same_pitch_overlaps(notes: &mut Vec<Note>) {
    notes.sort_by(|a, b| {
        a.start
            .total_cmp(&b.start)
            .then_with(|| a.pitch.cmp(&b.pitch))
            .then_with(|| a.end.total_cmp(&b.end))
    });
    let mut last_idx_by_pitch: [Option<usize>; 128] = [None; 128];
    let mut kept: Vec<Note> = Vec::with_capacity(notes.len());
    for note in notes.drain(..) {
        if let Some(prev_idx) = last_idx_by_pitch[usize::from(note.pitch)] {
            let prev = &mut kept[prev_idx];
            if (note.start - prev.start).abs() < 1e-4 {
                prev.end = prev.end.max(note.end);
                prev.velocity = prev.velocity.max(note.velocity);
                continue;
            }
            if prev.end > note.start {
                prev.end = note.start;
            }
        }
        let idx = kept.len();
        last_idx_by_pitch[usize::from(note.pitch)] = Some(idx);
        kept.push(note);
    }
    kept.retain(|n| n.end > n.start);
    *notes = kept;
}
