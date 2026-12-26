mod layers;
mod mixer;
mod piano_space;
mod stage;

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
const RELEASE_SECONDS: f32 = 0.35;
const STOP_TAIL_SECONDS: f32 = 0.02;
const MIN_NOTE_SECONDS: f32 = 0.05;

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
    piano_velocities: Option<[u8; 3]>,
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
    correlation_to_next: Option<f32>,
    #[serde(default = "default_gain")]
    gain: f32,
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
    piano_send: bool,
    room_send: bool,
    pan: f32,
    string: Option<piano_space::StringMode>,
    gain: f32,
    sample: usize,
    start_frame: usize,
    elapsed_frames: usize,
    sample_offset: usize,
    fade_frames: usize,
    end_gain: f32,
    hold_frames: usize,
    stop_frames: usize,
    pitch_step: f64,
    release: Option<f32>,
    choke: Option<(usize, usize)>,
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

/// Render the browser playback timeline to a 44.1 kHz stereo 16-bit PCM WAV.
pub fn render_wav(
    playback: &ScorePlayback,
    audio_root: &Path,
    context: &RunContext,
) -> Result<Vec<u8>, AppError> {
    render(playback, audio_root, context, Mix::Score)
}

/// Audition an instrument bank without the score's piano acoustics.
pub fn render_sound_preview(
    playback: &ScorePlayback,
    audio_root: &Path,
    context: &RunContext,
) -> Result<Vec<u8>, AppError> {
    render(playback, audio_root, context, Mix::Preview)
}

pub(crate) enum Mix<'a> {
    Score,
    Preview,
    BeatInput(&'a [f32]),
}

pub(crate) fn render(
    playback: &ScorePlayback,
    audio_root: &Path,
    context: &RunContext,
    mix: Mix<'_>,
) -> Result<Vec<u8>, AppError> {
    if playback.notes.is_empty() {
        return Err(AppError::unsupported(
            "audio output requires at least one sounding note",
        ));
    }
    let velocity_gains = match mix {
        Mix::BeatInput(gains) => Some(gains),
        Mix::Score | Mix::Preview => None,
    };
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
    let stages = matches!(mix, Mix::Score)
        .then(|| stage::arrange(&playback.notes, &catalog, context.audio_excerpt));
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
        let part = note.part_id.as_str();
        let layers = bank.layers(
            note,
            velocity_gains.map(|g| g[index]),
            rotations.entry((part, instrument)).or_default(),
        )?;
        let sample_pitch = layers[0].0.pitch;
        // The excerpt duration already excludes the elapsed part of a held note.
        let delay = if matches!(mix, Mix::Score) && instrument == "piano" {
            note.piano_delay_seconds.unwrap_or_default()
        } else {
            0.
        };
        let onset = note.start_seconds + delay;
        let start_frame = seconds_to_frames(onset.max(0.0))?;
        let duration =
            note.sounding_duration_seconds() - (onset.max(0.) - note.start_seconds.max(0.));
        let hold_seconds = if note.ornament_anchor.is_some() {
            duration
        } else {
            duration.max(f64::from(MIN_NOTE_SECONDS))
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
                ringing
                    .entry(key)
                    .or_default()
                    .extend(plans.len()..plans.len() + layers.len());
            }
        }
        let tremolo = note.tremolo.filter(|_| instrument == "piano");
        // Range exports retain the original attack time and the remaining
        // duration. Resume within a held sample as the browser does on seek.
        let elapsed_frames = if context.audio_excerpt && onset < 0.0 {
            seconds_to_frames(-onset)?
        } else {
            0
        };
        let sample_offset = seconds_to_frames(tremolo.map_or(0., |t| t.offset_seconds))?;
        let fade_frames = seconds_to_frames(tremolo.map_or(0., |t| t.fade_seconds))?
            .min(elapsed_frames + hold_frames);
        let stage = stages.as_ref().map(|s| s[index]).unwrap_or_default();
        let trim = (1. + 0.25 * stage.players.saturating_sub(1) as f32)
            .sqrt()
            .recip();
        for (entry, gain) in layers {
            let name = entry.ogg.as_str();
            let sample =
                if let Some(index) = sample_names.iter().position(|candidate| *candidate == name) {
                    index
                } else {
                    sample_names.push(name);
                    sample_names.len() - 1
                };
            plans.push(NotePlan {
                pan: stage.pan,
                room_send: stage.players > 1,
                string: stage.string.map(piano_space::StringMode::new),
                piano_send: matches!(mix, Mix::Score) && instrument == "piano",
                sample_offset,
                fade_frames,
                end_gain: note
                    .expression
                    .filter(|_| {
                        matches!(mix, Mix::Score)
                            && note.instrument.legato_seconds() > 0.
                            && note.ornament_anchor.is_none()
                    })
                    .map_or(1., |e| e.end_gain as f32),
                release: (!bank.one_shot).then_some(release),
                choke: None,
                gain: trim * bank.gain * gain * tremolo.map_or(1., |t| t.gain as f32),
                sample,
                start_frame,
                elapsed_frames,
                hold_frames,
                stop_frames,
                pitch_step: pitch_step(note.pitch, sample_pitch),
            });
        }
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

    mixer::render(playback, plans, &samples, context)
}

#[cfg(test)]
#[path = "../tests/audio.rs"]
mod tests;
