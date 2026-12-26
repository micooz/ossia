use crate::*;
use ossia_score::{ScoreIndex, SvgPage};
use std::ops::Range;

impl Library {
    pub(crate) fn audio_render(
        &self,
        engine: &dyn EngineBackend,
        snapshot: &SourceSnapshot,
        checked: Option<&RenderManifest>,
        context: &RunContext,
    ) -> Result<RenderManifest> {
        if let Some(render) = checked {
            if !render.pages.is_empty()
                && render.midi.is_some()
                && render.engine_build_id == engine.build_id()
                && render.source_hash == *snapshot.source_hash()
                && render.options_hash == ossia_engine::render_options_hash(true)
            {
                return Ok(render.clone());
            }
        }
        let render = engine.compile(
            snapshot,
            &CompileOptions {
                formats: vec![RenderFormat::Svg, RenderFormat::Midi],
                point_and_click: true,
            },
            &self.artifact_root()?,
            context,
        )?;
        if render.source_hash != *snapshot.source_hash()
            || render.engine_build_id != engine.build_id()
        {
            return Err(storage_error("audio render does not match its snapshot"));
        }
        if render.pages.is_empty() {
            return Err(render
                .format_errors
                .iter()
                .find(|error| error.format == RenderFormat::Svg)
                .map(|error| error.error.clone())
                .unwrap_or_else(|| compile_error(&render)));
        }
        if render.midi.is_none() {
            return Err(render
                .format_errors
                .iter()
                .find(|error| error.format == RenderFormat::Midi)
                .map(|error| error.error.clone())
                .unwrap_or_else(|| compile_error(&render)));
        }
        Ok(render)
    }

    pub(crate) fn render_audio_output(
        &self,
        engine: &dyn EngineBackend,
        snapshot: &SourceSnapshot,
        render: &RenderManifest,
        range: Option<MeasureRange>,
        settings: Option<&ScoreSettings>,
        context: &RunContext,
    ) -> Result<Vec<u8>> {
        let playback = self.audio_playback(snapshot, render, range, settings)?;
        let mut context = context.clone();
        context.audio_excerpt = range.is_some();
        engine.render_wav(&playback, &context)
    }

    pub(crate) fn audio_layout(
        &self,
        snapshot: &SourceSnapshot,
        render: &RenderManifest,
    ) -> Result<(ScoreIndex, ossia_score::ScoreLayout)> {
        let index: ScoreIndex = ossia_score::build_index(snapshot.source());
        let mut sources = Vec::with_capacity(render.pages.len());
        for page in &render.pages {
            sources.push((
                page.page,
                String::from_utf8(self.read_artifact(&page.artifact)?).map_err(storage_error)?,
            ));
        }
        let pages = sources
            .iter()
            .map(|(page, svg)| SvgPage { page: *page, svg })
            .collect::<Vec<_>>();
        let layout = ossia_score::build_layout(&index, &pages)?;
        Ok((index, layout))
    }

    fn audio_playback(
        &self,
        snapshot: &SourceSnapshot,
        render: &RenderManifest,
        range: Option<MeasureRange>,
        settings: Option<&ScoreSettings>,
    ) -> Result<ScorePlayback> {
        let (index, layout) = self.audio_layout(snapshot, render)?;
        let midi_asset = render
            .midi
            .as_ref()
            .ok_or_else(|| storage_error("audio render has no MIDI artifact"))?;
        let midi = ossia_score::parse_midi(&self.read_artifact(midi_asset)?)?;
        let build = if range.is_some() {
            ossia_score::build_excerpt_playback
        } else {
            ossia_score::build_playback
        };
        let mut playback = build(
            &index,
            &layout,
            &midi,
            render_key(snapshot.document_id(), render),
        )?;
        // The selected bank determines whether an inferred pedal tail
        // reaches into the excerpt. Resolve it before dropping earlier notes.
        if let Some(settings) = settings {
            apply_instruments(&mut playback.notes, settings);
        }
        let Some(range) = range else {
            return Ok(playback);
        };
        let bounds = ossia_score::playback_measure_bounds(&index, &layout, &midi, range)?;
        clip_playback(playback, bounds, range.end)
    }
}

fn clip_playback(
    playback: ScorePlayback,
    bounds: Range<f64>,
    end_measure: u32,
) -> Result<ScorePlayback> {
    let last_measure = playback
        .systems
        .iter()
        .map(|system| system.measure_end)
        .max()
        .unwrap_or(0);
    if last_measure == 0 || end_measure > last_measure {
        return Err(AppError::invalid(format!(
            "measure range exceeds the score's {last_measure} measures"
        )));
    }
    let notes = playback
        .notes
        .into_iter()
        .filter_map(|note| {
            let start = note.start_seconds.max(bounds.start);
            let end = (note.start_seconds + note.sounding_duration_seconds()).min(bounds.end);
            (start < end).then_some(PlaybackNote {
                // Preserve an earlier onset so the renderer can suppress one-shot
                // attacks after applying the user's actual sample-bank overrides.
                start_seconds: note.start_seconds - bounds.start,
                duration_seconds: end - start,
                // The clipped duration already includes any slur overlap. A
                // right-edge cut must not compress the remaining crescendo.
                expression: note.expression.map(|mut expression| {
                    let progress = (end - note.start_seconds) / note.sounding_duration_seconds();
                    expression.end_gain = 1. + (expression.end_gain - 1.) * progress;
                    expression.legato = false;
                    expression
                }),
                piano_sustain_seconds: None,
                ..note
            })
        })
        .collect();
    Ok(ScorePlayback {
        columns: None,
        beats: None,
        render_key: playback.render_key,
        source_hash: playback.source_hash,
        duration_seconds: bounds.end - bounds.start,
        parts: playback.parts,
        notes,
        groups: Vec::new(),
        systems: Vec::new(),
    })
}

fn apply_instruments(notes: &mut [PlaybackNote], settings: &ScoreSettings) {
    // Part IDs can be reused after edits. Preserve the meaning of each key.
    for note in notes {
        if let Some(&instrument) = settings.instruments.get(&note.part_id) {
            if note.instrument.compatible_with(instrument) {
                note.instrument = instrument;
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/output/audio_output.rs"]
mod tests;
