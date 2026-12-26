use super::{
    audio_error, piano_space::PianoSpace, seconds_to_frames, DecodedSample, NotePlan, OUTPUT_RATE,
    RELEASE_SECONDS, STOP_TAIL_SECONDS,
};
use crate::RunContext;
use ossia_types::{AppError, ErrorCode, ScorePlayback};
use std::io::Cursor;

const OUTPUT_CHANNELS: u16 = 2;
const MASTER_GAIN: f32 = 0.82;
const CHUNK_FRAMES: usize = 4_096;

fn release_gain(elapsed: f32, hold_seconds: f32, release_seconds: f32) -> f32 {
    if elapsed <= hold_seconds {
        return MASTER_GAIN;
    }
    let release = ((elapsed - hold_seconds) / release_seconds).min(1.0);
    MASTER_GAIN * (0.001 / MASTER_GAIN).powf(release)
}

fn pcm16(value: f32) -> i16 {
    let value = value.clamp(-1.0, 1.0);
    (value * if value < 0.0 { 32_768.0 } else { 32_767.0 }).round() as i16
}

pub(super) fn render(
    playback: &ScorePlayback,
    mut plans: Vec<NotePlan>,
    samples: &[DecodedSample],
    context: &RunContext,
) -> Result<Vec<u8>, AppError> {
    let note_end_seconds = playback
        .notes
        .iter()
        .map(|note| note.start_seconds.max(0.0) + note.sounding_duration_seconds().max(0.0))
        .fold(0.0f64, f64::max);
    let duration = playback.duration_seconds.max(note_end_seconds).max(0.0)
        + f64::from(RELEASE_SECONDS + STOP_TAIL_SECONDS);
    let mut frames = seconds_to_frames(duration)?;
    for plan in &mut plans {
        if plan.release.is_none() {
            let sample = &samples[plan.sample];
            plan.stop_frames = seconds_to_frames(
                (sample.samples.len() / sample.channels) as f64
                    / f64::from(sample.rate)
                    / plan.pitch_step,
            )?;
        }
        if let Some((choke, fade)) = plan.choke {
            plan.stop_frames = plan
                .stop_frames
                .min(choke.saturating_sub(plan.start_frame) + fade);
        }
        if plan.release.is_none_or(|seconds| seconds > RELEASE_SECONDS) {
            frames = frames.max(plan.start_frame.saturating_add(plan.stop_frames));
        }
    }
    // The library clips attacks to the selected measures. Fade their combined
    // tails at the right boundary, without truncating a full-score export.
    let excerpt_fade = if context.audio_excerpt {
        frames = seconds_to_frames(playback.duration_seconds)?;
        frames.min(OUTPUT_RATE as usize / 100)
    } else {
        0
    };
    let data_bytes = frames
        .checked_mul(usize::from(OUTPUT_CHANNELS))
        .and_then(|value| value.checked_mul(2))
        .ok_or_else(|| AppError::new(ErrorCode::StorageError, "WAV output is too large"))?;
    let capacity = 44usize
        .checked_add(data_bytes)
        .ok_or_else(|| AppError::new(ErrorCode::StorageError, "WAV output is too large"))?;
    let mut output = Vec::new();
    output.try_reserve(capacity).map_err(|_| {
        AppError::new(
            ErrorCode::StorageError,
            "not enough memory to allocate WAV output",
        )
    })?;

    let mut wav = Cursor::new(output);
    let spec = hound::WavSpec {
        channels: OUTPUT_CHANNELS,
        sample_rate: OUTPUT_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer =
        hound::WavWriter::new(&mut wav, spec).map_err(|error| audio_error(error.to_string()))?;
    context.report_progress("audio", Some((0, 100)));
    let mut mixed = vec![0.0f32; CHUNK_FRAMES * usize::from(OUTPUT_CHANNELS)];
    let mut piano = plans
        .iter()
        .any(|plan| plan.piano_send || plan.room_send)
        .then(|| (PianoSpace::new(), vec![[0.0f32; 2]; CHUNK_FRAMES]));
    let mut start = 0usize;
    while start < frames {
        context.check()?;
        let count = CHUNK_FRAMES.min(frames - start);
        mixed[..count * 2].fill(0.0);
        for plan in &mut plans {
            let overlap_start = plan.start_frame.max(start);
            let overlap_end = (plan.start_frame + plan.stop_frames).min(start + count);
            if overlap_start >= overlap_end {
                continue;
            }
            let sample = &samples[plan.sample];
            let sample_frames = sample.samples.len() / sample.channels;
            let step = plan.pitch_step * f64::from(sample.rate) / f64::from(OUTPUT_RATE);
            let mut send = piano.as_mut().filter(|_| plan.piano_send || plan.room_send);
            // StereoPannerNode with an explicit stereo input, including dual mono.
            let (cross, keep) = (plan.pan.abs() * std::f32::consts::FRAC_PI_2).sin_cos();
            for frame in overlap_start..overlap_end {
                let local = frame - plan.start_frame;
                let elapsed = local + plan.elapsed_frames;
                let source_position = (elapsed as f64 + plan.sample_offset as f64) * step;
                let source = source_position as usize;
                if source >= sample_frames - 1 {
                    break;
                }
                let fraction = source_position.fract() as f32;
                let left_index = source * sample.channels;
                let right_index = if sample.channels > 1 {
                    left_index + 1
                } else {
                    left_index
                };
                let next_index = (source + 1) * sample.channels;
                let next_right = if sample.channels > 1 {
                    next_index + 1
                } else {
                    next_index
                };
                let left = (f32::from(sample.samples[left_index]) * (1.0 - fraction)
                    + f32::from(sample.samples[next_index]) * fraction)
                    / 32_768.0;
                let right = (f32::from(sample.samples[right_index]) * (1.0 - fraction)
                    + f32::from(sample.samples[next_right]) * fraction)
                    / 32_768.0;
                let mut gain = plan.release.map_or(MASTER_GAIN, |release| {
                    release_gain(
                        local as f32 / OUTPUT_RATE as f32,
                        plan.hold_frames as f32 / OUTPUT_RATE as f32,
                        release,
                    )
                });
                if let Some((choke, fade)) = plan.choke {
                    if frame >= choke {
                        gain *= 1.0 - (frame - choke) as f32 / fade as f32;
                    }
                }
                if plan.end_gain != 1. {
                    let total = (plan.elapsed_frames + plan.hold_frames).max(1);
                    gain *= 1. + (plan.end_gain - 1.) * (elapsed.min(total) as f32 / total as f32);
                }
                if elapsed < plan.fade_frames {
                    gain *= elapsed as f32 / plan.fade_frames as f32;
                }
                let gain = gain * plan.gain;
                let offset = (frame - start) * 2;
                let resonance = plan
                    .string
                    .as_mut()
                    .map_or(0., |mode| mode.next((left + right) * 0.5, elapsed));
                let (left, right) = (left + resonance, right + resonance);
                if plan.pan < 0. {
                    mixed[offset] += (left + cross * right) * gain;
                    mixed[offset + 1] += right * keep * gain;
                } else {
                    mixed[offset] += left * keep * gain;
                    mixed[offset + 1] += (right + cross * left) * gain;
                }
                if let Some((_, bus)) = &mut send {
                    let mono = (left + right) * (0.5 * gain);
                    let frame = &mut bus[frame - start];
                    if plan.piano_send {
                        frame[0] += mono;
                    }
                    frame[1] += mono;
                }
            }
        }
        if let Some((space, bus)) = &mut piano {
            // Let reflections decay across chunks. Excerpts fade the complete
            // mix below. A full export keeps its existing duration and dry tail.
            for (i, input) in bus[..count].iter_mut().enumerate() {
                let [body, room] = std::mem::take(input);
                let wet = space.next(body, room);
                let remaining = frames - (start + i + 1);
                let fade = if excerpt_fade == 0 && remaining < OUTPUT_RATE as usize / 100 {
                    remaining as f32 / (OUTPUT_RATE / 100) as f32
                } else {
                    1.
                };
                mixed[i * 2] += wet[0] * fade;
                mixed[i * 2 + 1] += wet[1] * fade;
            }
        }
        if start + count > frames - excerpt_fade {
            for (index, frame) in mixed[..count * 2]
                .as_chunks_mut::<2>()
                .0
                .iter_mut()
                .enumerate()
            {
                let remaining = frames - (start + index + 1);
                if remaining < excerpt_fade {
                    let gain = remaining as f32 / excerpt_fade as f32;
                    frame[0] *= gain;
                    frame[1] *= gain;
                }
            }
        }
        for sample in &mixed[..count * 2] {
            writer
                .write_sample(pcm16(*sample))
                .map_err(|error| audio_error(error.to_string()))?;
        }
        start += count;
        let percent = ((start as u128 * 100) / frames as u128) as u32;
        context.report_progress("audio", Some((percent, 100)));
    }
    writer
        .finalize()
        .map_err(|error| audio_error(error.to_string()))?;
    Ok(wav.into_inner())
}
