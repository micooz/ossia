use super::RunContext;
use ossia_types::{AppError, ErrorCode, ScorePlayback};
use serde::Deserialize;
use std::{
    collections::{BTreeSet, HashMap},
    fs,
    io::Cursor,
    path::{Component, Path},
};

const OUTPUT_RATE: u32 = 44_100;
const OUTPUT_CHANNELS: u16 = 2;
const MASTER_GAIN: f32 = 0.82;
const RELEASE_SECONDS: f32 = 0.35;
const STOP_TAIL_SECONDS: f32 = 0.02;
const MIN_NOTE_SECONDS: f32 = 0.05;
const CHUNK_FRAMES: usize = 4_096;

#[derive(Deserialize)]
struct Catalog {
    instruments: HashMap<String, Instrument>,
}
#[derive(Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mapping {
    #[default]
    Nearest,
    Exact,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChokeGroup {
    targets: Vec<u8>,
    triggers: Vec<u8>,
    fade_ms: u16,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Instrument {
    #[serde(default)]
    mapping: Mapping,
    #[serde(default)]
    one_shot: bool,
    release_ms: Option<u16>,
    #[serde(default)]
    choke_groups: Vec<ChokeGroup>,
    #[serde(default = "default_gain")]
    gain: f32,
    samples: Vec<Sample>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sample {
    min_velocity: Option<u8>,
    max_velocity: Option<u8>,
    pitch: u8,
    ogg: String,
}

struct DecodedSample {
    rate: u32,
    channels: usize,
    samples: Vec<i16>,
}

struct NotePlan {
    gain: f32,
    sample: usize,
    start_frame: usize,
    elapsed_frames: usize,
    hold_frames: usize,
    stop_frames: usize,
    pitch_step: f64,
    release: Option<f32>,
    choke: Option<(usize, usize)>,
}

impl Instrument {
    // Choose the root first. An absent layer must not redirect a note to a
    // different root. Equal-distance ties and repeated takes use catalog order.
    fn select(
        &self,
        pitch: u8,
        velocity: u8,
        rotations: &mut HashMap<usize, usize>,
    ) -> Result<&Sample, AppError> {
        let root = match self.mapping {
            Mapping::Exact => pitch,
            Mapping::Nearest => {
                self.samples
                    .iter()
                    .min_by_key(|s| pitch.abs_diff(s.pitch))
                    .unwrap()
                    .pitch
            }
        };
        let matches = self
            .samples
            .iter()
            .enumerate()
            .filter(|(_, sample)| {
                sample.pitch == root
                    && match (sample.min_velocity, sample.max_velocity) {
                        (None, None) => true,
                        (Some(low), Some(high)) => {
                            low > 0 && high <= 127 && (low..=high).contains(&velocity)
                        }
                        _ => false,
                    }
            })
            .collect::<Vec<_>>();
        let Some(&(first, _)) = matches.first() else {
            return Err(audio_error(format!(
                "missing sample for MIDI key {pitch}, velocity {velocity}"
            )));
        };
        if matches.len() == 1 {
            return Ok(&self.samples[first]);
        }
        let counter = rotations.entry(first).or_default();
        let take = matches[*counter % matches.len()].1;
        *counter += 1;
        Ok(take)
    }
}

fn read_catalog(audio_root: &Path) -> Result<Catalog, AppError> {
    let manifest_path = audio_root.join("manifest.json");
    let bytes = fs::read(&manifest_path).map_err(|e| {
        audio_error(format!(
            "cannot read audio catalog {}: {e}",
            manifest_path.display()
        ))
    })?;
    serde_json::from_slice(&bytes).map_err(|e| {
        audio_error(format!(
            "invalid audio catalog {}: {e}",
            manifest_path.display()
        ))
    })
}

// A compatible installed revision may have different key mappings than the
// current target, so use the installed mapping for both notation and rendering.
fn effective_catalog(
    root: &Path,
    context: &RunContext,
    required: &BTreeSet<&str>,
) -> Result<Catalog, AppError> {
    let mut catalog = read_catalog(root)?;
    if let Some(banks) = &context.sound_banks {
        for &key in required {
            if let Some(Ok(dir)) = banks.get(key) {
                let bank = read_catalog(dir)?
                    .instruments
                    .remove(key)
                    .ok_or_else(|| audio_error(format!("Invalid {key} catalog")))?;
                catalog.instruments.insert(key.to_owned(), bank);
            }
        }
    }
    Ok(catalog)
}

/// Report unrecorded trigger keys without changing the score or transposing a sample.
pub(crate) fn missing_keys(
    audio_root: &Path,
    context: &RunContext,
    mut keys: BTreeSet<(&'static str, u8)>,
) -> Result<BTreeSet<(&'static str, u8)>, AppError> {
    // MIDI-only notation does not require an installed audio catalog.
    if !keys.is_empty()
        && audio_root
            .join("manifest.json")
            .try_exists()
            .map_err(crate::io_error)?
    {
        let required = keys.iter().map(|(key, _)| *key).collect::<BTreeSet<_>>();
        let catalog = effective_catalog(audio_root, context, &required)?;
        keys.retain(|(name, key)| {
            catalog.instruments.get(*name).is_none_or(|bank| {
                matches!(bank.mapping, Mapping::Exact)
                    && !bank.samples.iter().any(|s| s.pitch == *key)
            })
        });
    }
    Ok(keys)
}

pub(crate) fn unavailable(context: &RunContext, required: &BTreeSet<&str>) -> Option<AppError> {
    let banks = context.sound_banks.as_ref()?;
    let missing = required
        .iter()
        .filter_map(|&key| match banks.get(key) {
            Some(Err(reason)) => Some((key, *reason)),
            None if key != "piano" => Some((key, "download")),
            _ => None,
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    if missing.is_empty() {
        return None;
    }
    let actions = missing
        .iter()
        .map(|(id, action)| format!("{action} {id}"))
        .collect::<Vec<_>>()
        .join(", ");
    let mut error = AppError::new(
        ErrorCode::RuntimeUnavailable,
        format!("Open Ossia → Sounds to {actions}"),
    );
    error.detail = Some(serde_json::json!({"reason":"sounds-unavailable","sounds":missing}));
    Some(error)
}

fn default_gain() -> f32 {
    1.0
}

fn audio_error(message: impl Into<String>) -> AppError {
    AppError::new(ErrorCode::CompileFailed, message)
}

fn pitch_step(pitch: u8, sample_pitch: u8) -> f64 {
    2f64.powf((f64::from(pitch) - f64::from(sample_pitch)) / 12.0)
}

fn decode_sample(name: &str, bytes: &[u8]) -> Result<DecodedSample, AppError> {
    let mut reader = lewton::inside_ogg::OggStreamReader::new(Cursor::new(bytes))
        .map_err(|error| audio_error(format!("cannot decode sample {name}: {error}")))?;
    let rate = reader.ident_hdr.audio_sample_rate;
    let channels = usize::from(reader.ident_hdr.audio_channels);
    if rate == 0 || channels == 0 {
        return Err(audio_error(format!("invalid sample {name}")));
    }
    let mut samples = Vec::new();
    while let Some(packet) = reader
        .read_dec_packet_itl()
        .map_err(|error| audio_error(format!("cannot decode sample {name}: {error}")))?
    {
        samples.try_reserve(packet.len()).map_err(|_| {
            AppError::new(
                ErrorCode::StorageError,
                format!("not enough memory to decode sample {name}"),
            )
        })?;
        samples.extend_from_slice(&packet);
    }
    if samples.len() < channels {
        return Err(audio_error(format!("sample {name} is empty")));
    }
    Ok(DecodedSample {
        rate,
        channels,
        samples,
    })
}

fn seconds_to_frames(seconds: f64) -> Result<usize, AppError> {
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(AppError::invalid(
            "audio duration must be finite and non-negative",
        ));
    }
    let frames = (seconds * f64::from(OUTPUT_RATE)).ceil();
    if frames > usize::MAX as f64 {
        return Err(AppError::new(
            ErrorCode::StorageError,
            "WAV output is too large",
        ));
    }
    Ok(frames as usize)
}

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

/// Render the browser playback timeline to a 44.1 kHz stereo 16-bit PCM WAV.
pub fn render_wav(
    playback: &ScorePlayback,
    audio_root: &Path,
    context: &RunContext,
) -> Result<Vec<u8>, AppError> {
    render_wav_with_gains(playback, audio_root, context, None)
}

pub(crate) fn render_wav_with_gains(
    playback: &ScorePlayback,
    audio_root: &Path,
    context: &RunContext,
    velocity_gains: Option<&[f32]>,
) -> Result<Vec<u8>, AppError> {
    if playback.notes.is_empty() {
        return Err(AppError::unsupported(
            "audio output requires at least one sounding note",
        ));
    }
    if velocity_gains.is_some_and(|gains| {
        gains.len() != playback.notes.len()
            || gains
                .iter()
                .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
    }) {
        return Err(AppError::invalid("invalid note gains"));
    }

    context.check()?;
    let required = playback
        .notes
        .iter()
        .filter(|note| {
            !(context.audio_excerpt && note.start_seconds < 0.0 && note.instrument.is_keyed())
        })
        .map(|note| note.instrument.catalog_key())
        .collect::<BTreeSet<_>>();
    if let Some(error) = unavailable(context, &required) {
        return Err(error);
    }
    let catalog = effective_catalog(audio_root, context, &required)?;
    let mut sample_names = Vec::<&str>::new();
    let mut plans = Vec::<NotePlan>::with_capacity(playback.notes.len());
    let mut rotations = HashMap::new();
    let mut ringing = HashMap::<(&str, &str, usize), Vec<usize>>::new();
    for (index, note) in playback.notes.iter().enumerate() {
        let instrument = note.instrument.catalog_key();
        let bank = catalog
            .instruments
            .get(instrument)
            .filter(|i| !i.samples.is_empty())
            .ok_or_else(|| {
                audio_error(format!(
                    "{instrument} samples missing in {}",
                    audio_root.join("manifest.json").display()
                ))
            })?;
        if !bank.gain.is_finite() || bank.gain <= 0.0 {
            return Err(audio_error(format!("invalid {instrument} sample gain")));
        }
        // The left edge of a measure excerpt may intersect an earlier note.
        // Skip previous one-shots before they can consume a take or mute another voice.
        if context.audio_excerpt && note.start_seconds < 0.0 && bank.one_shot {
            continue;
        }
        let velocity = note.velocity.unwrap_or(80);
        if !(1..=127).contains(&velocity) {
            return Err(audio_error(format!("invalid velocity {velocity}")));
        }
        let part = note.part_id.as_str();
        let entry = bank.select(
            note.pitch,
            velocity,
            rotations.entry((part, instrument)).or_default(),
        )?;
        let name = entry.ogg.as_str();
        let sample_pitch = entry.pitch;
        let sample =
            if let Some(index) = sample_names.iter().position(|candidate| *candidate == name) {
                index
            } else {
                sample_names.push(name);
                sample_names.len() - 1
            };
        let start_frame = seconds_to_frames(note.start_seconds.max(0.0))?;
        let hold_seconds = if note.ornament_anchor.is_some() {
            note.duration_seconds
        } else {
            note.duration_seconds.max(f64::from(MIN_NOTE_SECONDS))
        } as f32;
        let hold_frames = seconds_to_frames(f64::from(hold_seconds))?;
        let release = bank
            .release_ms
            .map_or(RELEASE_SECONDS, |ms| f32::from(ms) / 1000.0);
        let stop_frames = seconds_to_frames(f64::from(hold_seconds + release + STOP_TAIL_SECONDS))?;
        for (group_id, group) in bank.choke_groups.iter().enumerate() {
            let key = (part, instrument, group_id);
            if group.triggers.contains(&sample_pitch) {
                let fade = seconds_to_frames(f64::from(group.fade_ms) / 1000.0)?;
                if let Some(active) = ringing.remove(&key) {
                    for previous in active {
                        plans[previous].choke = Some((start_frame, fade));
                    }
                }
            }
            if group.targets.contains(&sample_pitch) {
                ringing.entry(key).or_default().push(plans.len());
            }
        }
        // Ordinary playback uses the same curve for every bank. Beat analysis
        // supplies its own gain for plain recordings and must apply it only once.
        let dynamics = match (velocity_gains, entry.min_velocity) {
            (Some(gains), None) => gains[index],
            _ => (f32::from(velocity) / 127.0).sqrt(),
        };
        // Range exports retain the original attack time and the remaining
        // duration. Resume within a held sample as the browser does on seek.
        let elapsed_frames = if context.audio_excerpt && note.start_seconds < 0.0 {
            seconds_to_frames(-note.start_seconds)?
        } else {
            0
        };
        plans.push(NotePlan {
            release: (!bank.one_shot).then_some(release),
            choke: None,
            gain: bank.gain * dynamics,
            sample,
            start_frame,
            elapsed_frames,
            hold_frames,
            stop_frames,
            pitch_step: pitch_step(note.pitch, sample_pitch),
        });
    }

    let mut samples = Vec::with_capacity(sample_names.len());
    for name in sample_names {
        context.check()?;
        let relative = Path::new(name);
        if !relative
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
        {
            return Err(audio_error(format!("invalid sample path {name}")));
        }
        let root = relative
            .components()
            .next()
            .and_then(|c| c.as_os_str().to_str())
            .and_then(|key| context.sound_banks.as_ref()?.get(key)?.as_ref().ok())
            .map_or(audio_root, |dir| dir.as_path());
        let path = root.join(relative);
        let bytes = fs::read(&path)
            .map_err(|e| audio_error(format!("cannot read sample {}: {e}", path.display())))?;
        samples.push(decode_sample(&path.display().to_string(), &bytes)?);
    }
    let note_end_seconds = playback
        .notes
        .iter()
        .map(|note| note.start_seconds.max(0.0) + note.duration_seconds.max(0.0))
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
    let mut start = 0usize;
    while start < frames {
        context.check()?;
        let count = CHUNK_FRAMES.min(frames - start);
        mixed[..count * 2].fill(0.0);
        for plan in &plans {
            let overlap_start = plan.start_frame.max(start);
            let overlap_end = (plan.start_frame + plan.stop_frames).min(start + count);
            if overlap_start >= overlap_end {
                continue;
            }
            let sample = &samples[plan.sample];
            let sample_frames = sample.samples.len() / sample.channels;
            let step = plan.pitch_step * f64::from(sample.rate) / f64::from(OUTPUT_RATE);
            for frame in overlap_start..overlap_end {
                let local = frame - plan.start_frame;
                let source_position = (local as f64 + plan.elapsed_frames as f64) * step;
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
                let gain = gain * plan.gain;
                let offset = (frame - start) * 2;
                mixed[offset] += left * gain;
                mixed[offset + 1] += right * gain;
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

#[cfg(test)]
mod tests {
    use super::pitch_step;

    #[test]
    fn pitch_step_matches_equal_temperament() {
        assert_eq!(pitch_step(69, 69), 1.0);
        assert!((pitch_step(70, 69) - 2f64.powf(1.0 / 12.0)).abs() < 1e-12);
        assert!((pitch_step(81, 69) - 2.0).abs() < 1e-12);
        assert!((pitch_step(57, 69) - 0.5).abs() < 1e-12);
    }
}
