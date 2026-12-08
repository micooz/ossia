//! In-memory features for DuET's 50 Hz performance representation.

use ossia_types::AppError;

/// One performance note, in seconds.
#[derive(Debug, Clone, Copy)]
pub struct DuetNote {
    pub pitch: u8,
    pub velocity: u8,
    pub start_seconds: f64,
    pub end_seconds: f64,
}

/// Sustain pedal value on a MIDI channel.
#[derive(Debug, Clone, Copy)]
pub struct DuetPedal {
    pub seconds: f64,
    pub value: u8,
    pub channel: u8,
}

/// Input notes and time-ordered sustain events.
#[derive(Debug)]
pub struct DuetPerformance {
    pub notes: Vec<DuetNote>,
    pub pedal: Vec<DuetPedal>,
}

const FPS: f64 = 50.0;
const CORE: f64 = 32.0;
const HISTORY: f64 = 8.0;
const PITCHES: usize = 88;
const CHANNELS: usize = PITCHES * 4 + 2;

/// A DuET input window. Roll is channel-major, with 354 channels by `frames`.
#[derive(Debug)]
pub struct DuetWindow {
    pub frames: usize,
    pub roll: Vec<f32>,
    pub frame_times: Vec<f32>,
    pub frame_valid: Vec<bool>,
    pub frame_context: Vec<bool>,
    pub note_ids: Vec<usize>,
    pub notes: Vec<DuetNote>,
    pub note_times: Vec<f32>,
    pub note_durations: Vec<f32>,
    pub note_velocities: Vec<f32>,
    pub note_context: Vec<bool>,
}

/// Build one 32-second inference window with up to eight seconds of context.
pub fn duet_window(performance: &DuetPerformance, start: f64) -> Result<DuetWindow, AppError> {
    if !start.is_finite()
        || start < 0.0
        || performance.notes.is_empty()
        || performance.notes.iter().any(|n| {
            !n.start_seconds.is_finite()
                || !n.end_seconds.is_finite()
                || n.start_seconds < 0.0
                || n.end_seconds <= n.start_seconds
                || n.pitch > 127
                || n.velocity == 0
                || n.velocity > 127
        })
        || performance
            .pedal
            .iter()
            .any(|p| p.channel > 15 || !p.seconds.is_finite() || p.seconds < 0.0)
        || performance
            .pedal
            .windows(2)
            .any(|p| p[0].seconds > p[1].seconds)
    {
        return Err(AppError::invalid("invalid DuET performance window"));
    }
    let left = (start - HISTORY).max(0.0);
    let end = start + CORE;
    let frames = ((end - left) * FPS).round_ties_even() as usize;
    let mut pedal = Vec::with_capacity(performance.pedal.len());
    let mut states = [false; 16];
    for event in &performance.pedal {
        states[event.channel as usize] = event.value >= 64;
        pedal.push((event.seconds, states.iter().any(|state| *state)));
    }
    let duration = performance
        .notes
        .iter()
        .map(|note| note.end_seconds)
        .chain(pedal.iter().map(|event| event.0))
        .fold(0.0, f64::max);
    let mut release: Vec<_> = performance
        .notes
        .iter()
        .map(|note| note.end_seconds)
        .collect();
    if !pedal.is_empty() {
        for (i, note) in performance.notes.iter().enumerate() {
            let at = pedal.partition_point(|event| event.0 <= note.end_seconds);
            if at > 0 && pedal[at - 1].1 {
                release[i] = pedal[at..]
                    .iter()
                    .find(|event| !event.1)
                    .map_or(end, |event| event.0)
                    .max(note.end_seconds);
            }
        }
        for pitch in 0..128 {
            let mut ids: Vec<_> = performance
                .notes
                .iter()
                .enumerate()
                .filter(|(_, n)| n.pitch == pitch)
                .map(|(i, _)| i)
                .collect();
            ids.sort_by(|&a, &b| {
                performance.notes[a]
                    .start_seconds
                    .total_cmp(&performance.notes[b].start_seconds)
            });
            for pair in ids.windows(2) {
                let i = pair[0];
                release[i] = release[i]
                    .min(performance.notes[pair[1]].start_seconds)
                    .max(performance.notes[i].end_seconds);
            }
        }
    }
    let times: Vec<f64> = (0..frames).map(|i| left + i as f64 / FPS).collect();
    let frame_step = times.get(1).map_or(1.0 / FPS, |time| *time - times[0]);
    let tolerance = 8.0 * f64::EPSILON * times.last().copied().unwrap_or(0.0).abs().max(1.0);
    let frame_valid: Vec<_> = times.iter().map(|&time| time < duration).collect();
    let frame_context: Vec<_> = times
        .iter()
        .zip(&frame_valid)
        .map(|(&time, &valid)| !(time >= start && time < end && valid))
        .collect();
    let mut roll = vec![0.0_f32; CHANNELS * frames];
    for (i, note) in performance.notes.iter().enumerate() {
        if note.start_seconds >= end || release[i] <= left || !(21..=108).contains(&note.pitch) {
            continue;
        }
        let pitch = usize::from(note.pitch - 21);
        let first = times.partition_point(|&time| time + tolerance < note.start_seconds);
        let last = times.partition_point(|&time| time + tolerance < note.end_seconds);
        let sustained = times.partition_point(|&time| time + tolerance < release[i]);
        for frame in first..last {
            roll[pitch * frames + frame] = 1.0;
        }
        for frame in first..sustained {
            roll[(PITCHES + pitch) * frames + frame] = 1.0;
        }
        if note.start_seconds >= left {
            let frame = ((note.start_seconds - left) / frame_step).round_ties_even() as usize;
            if frame < frames {
                roll[(2 * PITCHES + pitch) * frames + frame] = 1.0;
                let cell = &mut roll[(3 * PITCHES + pitch) * frames + frame];
                *cell = (*cell).max((f64::from(note.velocity) / 127.0) as f32);
            }
        }
    }
    for (i, &time) in times.iter().enumerate() {
        let index = pedal.partition_point(|event| event.0 <= time);
        roll[4 * PITCHES * frames + i] = if index > 0 && pedal[index - 1].1 {
            1.0
        } else {
            0.0
        };
        roll[(4 * PITCHES + 1) * frames + i] = if !pedal.is_empty() { 1.0 } else { 0.0 };
        if !frame_valid[i] {
            for channel in 0..CHANNELS {
                roll[channel * frames + i] = 0.0;
            }
        }
    }
    let mut note_ids: Vec<_> = performance
        .notes
        .iter()
        .enumerate()
        .filter(|(i, n)| n.start_seconds < end && release[*i] > left && n.start_seconds >= left)
        .map(|(i, _)| i)
        .collect();
    note_ids.sort_by(|&a, &b| {
        performance.notes[a]
            .start_seconds
            .total_cmp(&performance.notes[b].start_seconds)
    });
    let notes: Vec<_> = note_ids.iter().map(|&i| performance.notes[i]).collect();
    Ok(DuetWindow {
        frames,
        roll,
        frame_times: (0..frames).map(|i| (i as f64 / FPS) as f32).collect(),
        frame_valid,
        frame_context,
        note_times: notes
            .iter()
            .map(|n| (n.start_seconds - left) as f32)
            .collect(),
        note_durations: notes
            .iter()
            .map(|n| (n.end_seconds - n.start_seconds) as f32)
            .collect(),
        note_velocities: notes
            .iter()
            .map(|n| (f64::from(n.velocity) / 127.0) as f32)
            .collect(),
        note_context: notes.iter().map(|n| n.start_seconds < start).collect(),
        note_ids,
        notes,
    })
}

#[cfg(test)]
#[path = "../../tests/duet/features.rs"]
mod tests;
