//! Render input for beat detection using the sample banks available for playback.
use crate::{
    audio, AppError, ContentHash, PlaybackNote, RunContext, SampleInstrument, ScorePlayback,
};
use ossia_midi2xml::Performance;
use std::path::Path;

/// Render the velocity-weighted performance used by MIDI beat detection.
pub fn synthesize(
    performance: &Performance,
    midi: &[u8],
    samples: Option<&Path>,
    context: &RunContext,
) -> Result<Vec<u8>, AppError> {
    let samples = samples.ok_or_else(|| {
        AppError::invalid("automatic MIDI notation requires the Ossia playback samples")
    })?;
    let duration_seconds = performance
        .notes
        .iter()
        .map(|note| note.end_seconds)
        .fold(0.0, f64::max);
    if duration_seconds > 20.0 * 60.0 {
        return Err(AppError::invalid(
            "automatic notation supports at most 20 minutes of audio",
        ));
    }
    if performance.notes.len() != performance.note_sources.len() {
        return Err(AppError::invalid("missing MIDI note sources"));
    }
    let mut notes = Vec::with_capacity(performance.notes.len());
    let mut gains = Vec::with_capacity(performance.notes.len());
    for (note, source) in performance.notes.iter().zip(&performance.note_sources) {
        let identity = source.instrument()?;
        let instrument = identity.sample().unwrap_or(SampleInstrument::Piano);
        gains.push(f32::from(note.velocity) / 127.0);
        let part = source.part_key();
        notes.push(PlaybackNote {
            pitch: note.pitch,
            start_seconds: note.start_seconds,
            duration_seconds: note.end_seconds - note.start_seconds,
            part_id: format!(
                "{}:{}:{}",
                part.track,
                part.channel,
                part.program.unwrap_or(0)
            ),
            instrument,
            velocity: Some(note.velocity),
            unpitched: identity.unpitched(note.pitch)?,
            piano_sustain_seconds: None,
            expression: None,
            piano_delay_seconds: None,
            piano_balance_gain: None,
            tremolo: None,
            ornament_anchor: None,
        });
    }
    let hash = ContentHash::of(midi);
    let playback = ScorePlayback {
        columns: None,
        beats: None,
        render_key: hash.clone(),
        source_hash: hash,
        duration_seconds,
        parts: Vec::new(),
        notes,
        groups: Vec::new(),
        systems: Vec::new(),
    };
    audio::render(&playback, samples, context, audio::Mix::BeatInput(&gains))
}

#[cfg(test)]
#[path = "../../tests/ossia_notation/synthesis.rs"]
mod tests;
