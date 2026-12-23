use super::*;
use ossia_score::{ScoreIndex, ScoreLayout, SelectionGeometry};
use ossia_types::ScorePlayback;
use std::sync::OnceLock;

const CACHE_ENTRIES: usize = 8;

#[derive(Default)]
pub(super) struct AnalysisCache {
    indexes: VecDeque<(ContentHash, Arc<ScoreIndex>)>,
    layouts: VecDeque<(ContentHash, Arc<CachedLayout>)>,
    playbacks: VecDeque<(ContentHash, Arc<ScorePlayback>)>,
}

struct CachedLayout {
    index: Arc<ScoreIndex>,
    layout: Arc<ScoreLayout>,
    geometry: OnceLock<Result<Arc<SelectionGeometry>>>,
}

impl CachedLayout {
    fn geometry(&self) -> Result<Arc<SelectionGeometry>> {
        // Concurrent playback and selection requests wait only on this render.
        self.geometry
            .get_or_init(|| {
                ossia_score::selection_geometry(&self.index, &self.layout).map(Arc::new)
            })
            .clone()
    }

    fn playback(&self, midi: &ossia_score::MidiFile, key: ContentHash) -> Result<ScorePlayback> {
        let geometry = self.geometry()?;
        ossia_score::build_playback_with_geometry(&self.index, &self.layout, &geometry, midi, key)
    }
}

impl AnalysisCache {
    fn score_index(&mut self, snapshot: &SourceSnapshot) -> Arc<ScoreIndex> {
        let entry = self
            .indexes
            .iter()
            .position(|(hash, _)| hash == snapshot.source_hash())
            .and_then(|position| self.indexes.remove(position))
            .unwrap_or_else(|| {
                (
                    snapshot.source_hash().clone(),
                    Arc::new(ossia_score::build_index(snapshot.source())),
                )
            });
        let index = entry.1.clone();
        self.indexes.push_back(entry);
        if self.indexes.len() > CACHE_ENTRIES {
            self.indexes.pop_front();
        }
        index
    }
}

impl Runtime {
    pub(crate) fn score_geometry(
        &self,
        snapshot: &SourceSnapshot,
        manifest: &RenderManifest,
    ) -> Result<Arc<SelectionGeometry>> {
        self.cached_layout(snapshot, manifest)?.geometry()
    }

    pub(crate) fn score_index(&self, snapshot: &SourceSnapshot) -> Arc<ScoreIndex> {
        self.analysis
            .lock()
            .expect("analysis cache poisoned")
            .score_index(snapshot)
    }

    pub(crate) fn score_layout(
        &self,
        snapshot: &SourceSnapshot,
        manifest: &RenderManifest,
    ) -> Result<Arc<ScoreLayout>> {
        Ok(self.cached_layout(snapshot, manifest)?.layout.clone())
    }

    fn cached_layout(
        &self,
        snapshot: &SourceSnapshot,
        manifest: &RenderManifest,
    ) -> Result<Arc<CachedLayout>> {
        if snapshot.source_hash() != &manifest.source_hash {
            return Err(stale());
        }
        let key = ossia_library::render_key(snapshot.document_id(), manifest);
        let mut cache = self.analysis.lock().expect("analysis cache poisoned");
        if let Some(position) = cache.layouts.iter().position(|(hash, _)| hash == &key) {
            let entry = cache.layouts.remove(position).expect("cached layout");
            let layout = entry.1.clone();
            cache.layouts.push_back(entry);
            return Ok(layout);
        }
        let index = cache.score_index(snapshot);
        // Render artifacts are immutable; parse once for each document/render identity.
        let sources = manifest
            .pages
            .iter()
            .map(|page| {
                Ok((
                    page.page,
                    String::from_utf8(self.library.read_artifact(&page.artifact)?)
                        .map_err(storage)?,
                ))
            })
            .collect::<Result<Vec<_>>>()?;
        let pages = sources
            .iter()
            .map(|(page, svg)| ossia_score::SvgPage { page: *page, svg })
            .collect::<Vec<_>>();
        let layout = Arc::new(CachedLayout {
            layout: Arc::new(ossia_score::build_layout(&index, &pages)?),
            index,
            geometry: OnceLock::new(),
        });
        cache.layouts.push_back((key, layout.clone()));
        if cache.layouts.len() > CACHE_ENTRIES {
            cache.layouts.pop_front();
        }
        Ok(layout)
    }

    pub(crate) fn cached_playback(&self, key: &ContentHash) -> Result<Arc<ScorePlayback>> {
        {
            let mut cache = self.analysis.lock().expect("analysis cache poisoned");
            if let Some(position) = cache.playbacks.iter().position(|(hash, _)| hash == key) {
                let entry = cache.playbacks.remove(position).expect("cached playback");
                let playback = entry.1.clone();
                cache.playbacks.push_back(entry);
                return Ok(playback);
            }
        }
        let (_, manifest) = self.library.render(key)?;
        let snapshot = self.library.render_snapshot(key)?;
        let midi_asset = match manifest.midi.as_ref() {
            Some(asset) => asset.clone(),
            None => {
                let generated = self.engine.compile(
                    &snapshot,
                    &ossia_engine::CompileOptions {
                        formats: vec![RenderFormat::Midi],
                        point_and_click: true,
                    },
                    &self.library.artifact_root()?,
                    &ossia_engine::RunContext::default(),
                )?;
                generated.midi.ok_or_else(|| {
                    generated
                        .format_errors
                        .iter()
                        .find(|error| error.format == RenderFormat::Midi)
                        .map(|error| error.error.clone())
                        .unwrap_or_else(|| {
                            AppError::new(
                                ErrorCode::UnsupportedSource,
                                "playback MIDI could not be generated",
                            )
                        })
                })?
            }
        };
        let midi = ossia_score::parse_midi(&self.library.read_artifact(&midi_asset)?)?;
        let analysis = self.cached_layout(&snapshot, &manifest)?;
        let playback = Arc::new(analysis.playback(&midi, key.clone())?);
        let mut cache = self.analysis.lock().expect("analysis cache poisoned");
        cache.playbacks.push_back((key.clone(), playback.clone()));
        if cache.playbacks.len() > CACHE_ENTRIES {
            cache.playbacks.pop_front();
        }
        Ok(playback)
    }
}

#[cfg(test)]
#[path = "../../tests/core/analysis.rs"]
mod tests;
