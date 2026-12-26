//! Management-only installation and audition of optional sample libraries.
use crate::storage;
use ossia_backend::{
    preferences,
    server::Config,
    sounds::{self, Release},
    AppError, ContentHash, PlaybackNote, Result, SampleInstrument, ScorePlayback, SoundAction,
    SoundStatus,
};
use std::{
    collections::HashMap,
    fs,
    io::{Cursor, Read},
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::watch;

#[derive(Clone, Default)]
struct Task {
    cancel: Option<watch::Sender<bool>>,
    progress: u8,
    error: Option<String>,
}

#[derive(Clone, Default)]
pub(crate) struct Manager(Arc<Mutex<HashMap<&'static str, Task>>>);

fn audio(config: &Config) -> Result<std::path::PathBuf> {
    sounds::audio_root(config.static_dir.as_deref(), config.dev_origin.is_some())
        .ok_or_else(|| storage("Missing audio directory"))
}

impl Manager {
    pub fn list(&self, config: &Config) -> Result<Vec<SoundStatus>> {
        // If publication races this read, keep polling until a fresh read sees
        // both the final files and the persisted switch.
        let tasks = self.0.lock().unwrap().clone();
        let audio = audio(config)?;
        let prefs = preferences::load(&config.home)?;
        SampleInstrument::ALL
            .iter()
            .map(|&id| {
                let mut status =
                    sounds::status(&config.home, &audio, id, prefs.enabled_sounds.contains(&id))?;
                if let Some(task) = tasks.get(id.catalog_key()) {
                    status.downloading = task.cancel.is_some();
                    status.progress = task.progress;
                    status.error = task.error.clone();
                }
                Ok(status)
            })
            .collect()
    }

    pub fn change(&self, config: Config, id: SampleInstrument, action: SoundAction) -> Result<()> {
        let home = &config.home;
        let target = sounds::releases(id)
            .next()
            .ok_or_else(|| AppError::invalid("Built-in sound cannot be modified"))?;
        let mut tasks = self.0.lock().unwrap();
        let task = tasks.entry(id.catalog_key()).or_default();
        if action == SoundAction::Cancel {
            if let Some(cancel) = &task.cancel {
                let _ = cancel.send(true);
            }
            return Ok(());
        }
        if task.cancel.is_some() {
            return Err(storage("Sound download already in progress"));
        }
        task.error = None;
        match action {
            SoundAction::Disable => return set_enabled(home, id, false),
            SoundAction::Delete => {
                let _lease = sounds::exclusive(home, id)?;
                set_enabled(home, id, false)?;
                return remove_revisions(home, id, None);
            }
            SoundAction::Enable => {
                let _lease = sounds::lease(home, id)?;
                if sounds::installed(home, id).is_some_and(|r| r.verify(&r.root(home)).is_ok()) {
                    return set_enabled(home, id, true);
                }
            }
            SoundAction::Update => {}
            SoundAction::Cancel => unreachable!(),
        }
        let source = preferences::load(home)?.update_source;
        let url = crate::download_source::url(
            source,
            &format!(
                "https://github.com/micooz/ossia/releases/download/{}/{}",
                target.tag, target.file
            ),
            &format!(
                "sounds/{}/{}/{}",
                id.catalog_key(),
                target.revision,
                target.file
            ),
        );
        let request = crate::transfer::client()
            .https_only(true)
            .build()
            .map_err(storage)?
            .get(url);
        self.start(task, config, target, request, action == SoundAction::Enable);
        Ok(())
    }

    fn start(
        &self,
        task: &mut Task,
        config: Config,
        target: &'static Release,
        request: reqwest::RequestBuilder,
        enable: bool,
    ) {
        let (sender, mut cancel) = watch::channel(false);
        *task = Task {
            cancel: Some(sender),
            ..Task::default()
        };
        let manager = self.clone();
        tauri::async_runtime::spawn(async move {
            let started = std::time::Instant::now();
            ossia_backend::diagnostics::event(
                "info",
                "sound.install_started",
                serde_json::json!({"tool":target.id}),
            );
            let transfer = tokio::select! {
                _ = cancel.changed() => None,
                result = manager.download(&config.home, request, target) => Some(result),
            };
            let outcome = match transfer {
                None => Ok(()),
                Some(Err(error)) => Err(("download", error)),
                Some(Ok(bytes)) => {
                    let current = manager.clone();
                    let cancelled = cancel.clone();
                    tauri::async_runtime::spawn_blocking(move || {
                        let stage =
                            unpack(&config.home, target, &bytes).map_err(|e| ("unpack", e))?;
                        // Serialize cancellation with the short, final publication step.
                        let _tasks = current.0.lock().unwrap();
                        if *cancelled.borrow() {
                            return Ok(());
                        }
                        publish(&config.home, target, stage, enable).map_err(|e| ("publish", e))
                    })
                    .await
                    .map_err(|e| ("worker", storage(e)))
                    .and_then(|r| r)
                }
            };
            let mut tasks = manager.0.lock().unwrap();
            let task = tasks.get_mut(target.id.catalog_key()).unwrap();
            task.cancel = None;
            let cancelled = *cancel.borrow();
            let failure = outcome.as_ref().err();
            ossia_backend::diagnostics::event(
                if cancelled || failure.is_none() {
                    "info"
                } else {
                    "warn"
                },
                "sound.install_finished",
                serde_json::json!({
                    "tool":target.id,"durationMs":started.elapsed().as_millis() as u64,
                    "phase":failure.map(|(phase,_)|phase),
                    "state":if cancelled {"cancelled"} else if failure.is_some() {"error"} else {"done"},
                    "errorCode":failure.map(|(_,e)|e.code)
                }),
            );
            if !cancelled {
                task.error = outcome.err().map(|(_, e)| e.message);
            }
        });
    }

    async fn download(
        &self,
        home: &Path,
        request: reqwest::RequestBuilder,
        target: &Release,
    ) -> Result<Vec<u8>> {
        let size = u64::from(target.size);
        let mut bytes = Vec::with_capacity(target.size as usize);
        crate::transfer::Asset {
            kind: "sound",
            tool: target.id.catalog_key(),
            home,
            size,
            hash: &target.sha256,
        }
        .download(request, &mut bytes, |done| {
            self.0
                .lock()
                .unwrap()
                .get_mut(target.id.catalog_key())
                .unwrap()
                .progress = (done * 99 / size) as u8;
        })
        .await
        .map_err(storage)?;
        Ok(bytes)
    }
}

fn set_enabled(home: &Path, id: SampleInstrument, enabled: bool) -> Result<()> {
    let _lock = preferences::lock(home)?;
    let mut prefs = preferences::load(home)?;
    prefs.enabled_sounds.retain(|s| *s != id);
    if enabled {
        prefs.enabled_sounds.push(id);
    }
    preferences::save(home, &prefs)
}

fn remove_revisions(home: &Path, id: SampleInstrument, keep: Option<&str>) -> Result<()> {
    for r in sounds::releases(id) {
        let root = r.root(home);
        if Some(r.revision.as_str()) != keep && root.try_exists().map_err(storage)? {
            fs::remove_dir_all(root).map_err(storage)?;
        }
    }
    Ok(())
}

fn unpack(home: &Path, target: &Release, bytes: &[u8]) -> Result<tempfile::TempDir> {
    if bytes.len() != target.size as usize || ContentHash::of(bytes).as_str() != target.sha256 {
        return Err(storage("Sound archive checksum mismatch"));
    }
    let parent = home.join("sounds").join(target.id.catalog_key());
    fs::create_dir_all(&parent).map_err(storage)?;
    let stage = tempfile::tempdir_in(parent).map_err(storage)?;
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(storage)?;
    let mut remaining = target.unpacked;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(storage)?;
        let name = entry
            .enclosed_name()
            .ok_or_else(|| storage("Invalid sound archive path"))?;
        if !entry.is_file()
            || entry.is_symlink()
            || entry.size() > remaining
            || (name != Path::new("manifest.json") && !name.starts_with(target.id.catalog_key()))
        {
            return Err(storage("Invalid sound archive entry"));
        }
        let path = stage.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).map_err(storage)?;
        let mut file = fs::File::create_new(path).map_err(storage)?;
        let count = std::io::copy(&mut entry.take(remaining + 1), &mut file).map_err(storage)?;
        remaining = remaining
            .checked_sub(count)
            .ok_or_else(|| storage("Oversized sound archive"))?;
    }
    target.verify(stage.path())?;
    Ok(stage)
}

fn publish(home: &Path, target: &Release, stage: tempfile::TempDir, enable: bool) -> Result<()> {
    let _lease = sounds::exclusive(home, target.id)?;
    let root = target.root(home);
    if root.exists() {
        if target.verify(&root).is_err() {
            fs::remove_dir_all(&root).map_err(storage)?;
        } else if enable {
            return set_enabled(home, target.id, true);
        } else {
            return Ok(());
        }
    }
    fs::rename(stage.path(), root).map_err(storage)?;
    if enable {
        set_enabled(home, target.id, true)?;
    }
    remove_revisions(home, target.id, Some(&target.revision))
}

/// Render a phrase through the same sample selection and mixer used for WAV exports.
pub(crate) fn preview(config: &Config, instrument: SampleInstrument) -> Result<Vec<u8>> {
    let mut context = ossia_engine::RunContext::new(Duration::from_secs(20));
    let _leases = sounds::attach(
        &config.home,
        &mut context,
        std::iter::once(instrument),
        true,
    )?;
    let mut notes = Vec::new();
    let mut note = |pitch, start_seconds, duration_seconds, velocity| {
        notes.push(PlaybackNote {
            pitch,
            start_seconds,
            duration_seconds,
            velocity: Some(velocity),
            part_id: "preview".into(),
            instrument,
            piano_sustain_seconds: None,
            expression: None,
            piano_delay_seconds: None,
            piano_balance_gain: None,
            tremolo: None,
            ornament_anchor: None,
            unpitched: None,
        })
    };
    if instrument.is_keyed() {
        for i in 0..16 {
            let start = i as f64 * 0.28;
            note(
                if i % 8 == 7 { 46 } else { 42 },
                start,
                0.18,
                if i % 2 == 0 { 90 } else { 55 },
            );
            if i % 2 == 0 {
                note(if i % 4 == 0 { 36 } else { 38 }, start, 0.25, 110);
            }
        }
    } else {
        let root = match instrument {
            SampleInstrument::Contrabass | SampleInstrument::Tuba => 36,
            SampleInstrument::Cello
            | SampleInstrument::Bassoon
            | SampleInstrument::Trombone
            | SampleInstrument::Horn => 48,
            SampleInstrument::Timpani => 41,
            SampleInstrument::Erhu | SampleInstrument::Guzheng => 62,
            SampleInstrument::Celesta | SampleInstrument::Xylophone | SampleInstrument::Flute => 72,
            SampleInstrument::Glockenspiel => 84,
            SampleInstrument::Piccolo => 84,
            _ => 60,
        };
        for (i, interval) in [0, 4, 7, 12, 11, 7, 4, 2, 0].into_iter().enumerate() {
            note(
                root + interval,
                i as f64 * 0.46,
                if i == 8 { 0.86 } else { 0.43 },
                90,
            );
        }
    }
    let hash = ContentHash::of(instrument.catalog_key().as_bytes());
    let playback = ScorePlayback {
        columns: None,
        beats: None,
        render_key: hash.clone(),
        source_hash: hash,
        duration_seconds: 4.6,
        notes,
        parts: vec![],
        groups: vec![],
        systems: vec![],
    };
    ossia_engine::render_sound_preview(&playback, &audio(config)?, &context)
}

#[cfg(test)]
#[path = "../tests/sounds.rs"]
mod tests;
