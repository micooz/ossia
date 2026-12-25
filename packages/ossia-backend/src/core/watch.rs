use super::*;
use notify::{RecursiveMode, Watcher};
use serde_json::json;
use std::{
    collections::HashMap,
    fs, io,
    path::Path,
    time::{Duration, Instant},
};

impl Runtime {
    pub async fn watch(self: Arc<Self>) -> Result<()> {
        let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
        let root = self.library.home().join("documents");
        std::fs::create_dir_all(&root).map_err(storage)?;
        let _native = self.start_native_watcher(&root, sender.clone())?;
        // Keep polling even with native events: saves can be missed or preserve timestamps.
        let mut poll = tokio::time::interval(Duration::from_secs(1));
        poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut previous: Option<SourceScan> = None;
        let mut saves: HashMap<DocumentId, Instant> = HashMap::new();
        loop {
            tokio::select! {
                _ = poll.tick() => {
                    let root = root.clone();
                    match tokio::task::spawn_blocking(move || scan_sources(&root)).await.map_err(storage)? {
                        Ok(current) => {
                            if let Some(mut old) = previous.take() {
                                let now = Instant::now();
                                for (id, hash) in &current {
                                    if old.remove(id).as_ref() != Some(hash) {
                                        saves.insert(*id, now);
                                    }
                                }
                                saves.extend(old.into_keys().map(|id| (id, now)));
                            }
                            previous = Some(current);
                        }
                        Err(error) => {
                            crate::diagnostics::event("warn", "watch.error", json!({"phase":"poll"}));
                            self.emit("watch-error", None, None, json!({"message": error.to_string()}));
                        }
                    }
                }
                event = receiver.recv() => {
                    if let Some(event) = event {
                        match event {
                            Ok(event) if !matches!(event.kind, notify::EventKind::Access(_)) => {
                                for path in event.paths {
                                    if let Some(id) = watched_document(&root, &path) {
                                        saves.insert(id, Instant::now());
                                    }
                                }
                            }
                            Ok(_) => {}
                            Err(error) => {
                                crate::diagnostics::event("warn", "watch.error", json!({}));
                                self.emit("watch-error", None, None, json!({"message": error.to_string()}));
                            },
                        }
                    }
                }
                _ = tokio::time::sleep(Duration::from_millis(50)) => {}
            }
            if self.stopping.load(Ordering::Acquire) {
                break;
            }
            let ready: Vec<_> = saves
                .iter()
                .filter(|(_, time)| time.elapsed() >= Duration::from_millis(300))
                .map(|(id, _)| *id)
                .collect();
            for id in ready {
                saves.remove(&id);
                if self.library.is_trashed(id)? || !self.library.document_exists(id)? {
                    continue;
                }
                self.reconcile_document(id)?;
            }
        }
        Ok(())
    }

    fn start_native_watcher(
        &self,
        root: &Path,
        sender: tokio::sync::mpsc::UnboundedSender<notify::Result<notify::Event>>,
    ) -> Result<Option<notify::RecommendedWatcher>> {
        let watcher = notify::recommended_watcher(move |event| {
            let _ = sender.send(event);
        });
        let mut watcher = match watcher {
            Ok(watcher) => watcher,
            Err(error) => {
                crate::diagnostics::event("warn", "watch.fallback", json!({"mode":"content-poll"}));
                self.emit(
                    "watch-fallback",
                    None,
                    None,
                    json!({"message": error.to_string(), "mode": "content-poll"}),
                );
                return Ok(None);
            }
        };
        if let Err(error) = watcher.watch(root, RecursiveMode::Recursive) {
            crate::diagnostics::event("warn", "watch.fallback", json!({"mode":"content-poll"}));
            self.emit(
                "watch-fallback",
                None,
                None,
                json!({"message": error.to_string(), "mode": "content-poll"}),
            );
            return Ok(None);
        }
        Ok(Some(watcher))
    }

    fn reconcile_document(&self, id: DocumentId) -> Result<()> {
        let doc = match self.observe(id) {
            Ok(doc) => doc,
            Err(error) => {
                crate::diagnostics::event(
                    "warn",
                    "watch.reconcile_failed",
                    json!({"documentId":id,"phase":"observe","errorCode":error.code}),
                );
                self.emit("source-error", Some(id), None, json!({"error": error}));
                return Ok(());
            }
        };
        {
            let mut state = self.state();
            if state.suppressed_previews.get(&id) == Some(&doc.source_hash) {
                return Ok(());
            }
            state.suppressed_previews.remove(&id);
        }
        let (pending_match, running) = {
            let state = self.state();
            (
                state.pending.iter().any(|p| {
                    p.job.document_id == Some(id)
                        && p.job.source_hash.as_ref() == Some(&doc.source_hash)
                }),
                state.running.keys().copied().collect::<Vec<_>>(),
            )
        };
        let running_match = running.iter().any(|job| {
            self.library.get_job(*job).ok().is_some_and(|job| {
                job.document_id == Some(id) && job.source_hash.as_ref() == Some(&doc.source_hash)
            })
        });
        let has_current_render = doc
            .last_successful_render
            .as_ref()
            .is_some_and(|render| render.source_hash == doc.source_hash);
        if !pending_match && !running_match && !has_current_render {
            let result = self.check(
                CheckArgs {
                    expect: None,
                    reference: None,
                    document_id: Some(id),
                    edit_id: None,
                    expected_source_hash: doc.source_hash,
                    wait_ms: None,
                },
                true,
            );
            match result {
                Ok(job) => crate::diagnostics::event(
                    "info",
                    "watch.preview",
                    json!({"documentId":id,"jobId":job.job_id,"source":"watch"}),
                ),
                Err(error) => crate::diagnostics::event(
                    "warn",
                    "watch.reconcile_failed",
                    json!({"documentId":id,"phase":"preview","errorCode":error.code}),
                ),
            }
        }
        Ok(())
    }
}

fn watched_document(root: &Path, path: &Path) -> Option<DocumentId> {
    let relative = path.strip_prefix(root).ok()?;
    let mut parts = relative.components();
    let id = parts.next()?.as_os_str().to_str()?.parse().ok()?;
    let rest = parts.as_path();
    (rest.as_os_str().is_empty() || rest == Path::new("score.ly")).then_some(id)
}

type SourceScan = HashMap<DocumentId, std::result::Result<ContentHash, io::ErrorKind>>;

// Imported originals can be hundreds of MB. Never walk their directories or hash them.
fn scan_sources(root: &Path) -> io::Result<SourceScan> {
    let mut sources = HashMap::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let Some(id) = watched_document(root, &entry.path()) else {
            continue;
        };
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let path = entry.path().join("score.ly");
        // Track unreadable and missing sources independently so one cannot mask other edits.
        let hash = fs::symlink_metadata(&path).and_then(|meta| {
            if !meta.is_file() {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            fs::read(&path).map(|bytes| ContentHash::of(&bytes))
        });
        sources.insert(id, hash.map_err(|error| error.kind()));
    }
    Ok(sources)
}

#[cfg(test)]
#[path = "../../tests/core/watch.rs"]
mod tests;
