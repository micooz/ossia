//! Per-score playback metadata and a shared, content-addressed recording store.
mod cache;
mod mapping;
mod sounds;
use crate::{
    error::Error,
    source::{Link, MIB, Snapshot, private_revision},
};
use cache::{read, store};
use ossia_types::{ContentHash, SampleInstrument, ScorePlayback};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::Path,
    sync::{LazyLock, Mutex},
    thread,
    time::Duration,
};

/// Why a score or one of its required instrument banks cannot play.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Reason {
    Missing,
    Disabled,
    Damaged,
    Timeline,
    Interrupted,
    SourceChanged,
    Storage,
    NoSpace,
}

/// One reason a readable score is not ready for offline playback.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct Issue {
    pub instrument: Option<SampleInstrument>,
    pub reason: Reason,
}

impl Issue {
    fn new(instrument: impl Into<Option<SampleInstrument>>, reason: Reason) -> Self {
        Self {
            instrument: instrument.into(),
            reason,
        }
    }
}

fn reason(error: Error, invalid: Reason) -> Reason {
    match error {
        Error::Unavailable | Error::Interrupted => Reason::Interrupted,
        Error::Storage => Reason::Storage,
        Error::NoSpace => Reason::NoSpace,
        Error::SourceChanged => Reason::SourceChanged,
        _ => invalid,
    }
}

fn failure(error: Error, invalid: Reason) -> Vec<Issue> {
    vec![Issue::new(None, reason(error, invalid))]
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Recording {
    instrument: SampleInstrument,
    hash: ContentHash,
}

/// Only verified metadata and the recordings referenced by that metadata
/// can be served through the current score's resource namespace.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Audio {
    playback: ContentHash,
    catalog: ContentHash,
    samples: Vec<Recording>,
}

#[derive(Deserialize)]
struct Pin {
    sha256: ContentHash,
    bytes: u64,
}

#[derive(Deserialize)]
struct Bank {
    mapping: ContentHash,
    revision: Option<String>,
    files: BTreeMap<String, Pin>,
}

static BANKS: LazyLock<BTreeMap<String, Bank>> = LazyLock::new(|| {
    serde_json::from_slice(include_bytes!(concat!(
        env!("OUT_DIR"),
        "/sample-pins.json"
    )))
    .expect("generated sample pins")
});

struct Download {
    sample: Recording,
    url: String,
    size: u64,
}

impl Link {
    /// Download playback from this score's origin only. The caller promotes
    /// the result together with the matching render after every file succeeds.
    pub(crate) fn prepare_audio(
        &self,
        snapshot: &Snapshot,
        root: &Path,
        progress: impl Fn(usize, usize) + Sync,
    ) -> Result<Audio, Vec<Issue>> {
        let get = self
            .requests(Duration::from_secs(300))
            .map_err(|e| failure(e, Reason::Damaged))?;
        self.prepare_audio_with(snapshot, root, progress, get)
    }

    fn prepare_audio_with(
        &self,
        snapshot: &Snapshot,
        root: &Path,
        progress: impl Fn(usize, usize) + Sync,
        get: impl Fn(String, u64) -> Result<Vec<u8>, Error> + Sync,
    ) -> Result<Audio, Vec<Issue>> {
        let timeline = self
            .timeline(snapshot, &get)
            .map_err(|e| failure(e, Reason::Timeline))?;
        let base = self.audio_base();
        let data = get(format!("{base}manifest.json"), 4 * MIB)
            .map_err(|e| failure(e, Reason::Damaged))?;
        let mut remote: Value =
            serde_json::from_slice(&data).map_err(|_| vec![Issue::new(None, Reason::Damaged)])?;
        if remote["version"] != 1 || !remote["instruments"].is_object() {
            return Err(vec![Issue::new(None, Reason::Damaged)]);
        }
        let mut catalog = json!({"version": 1, "instruments": {}});
        let mut downloads = Vec::new();
        let mut issues = Vec::new();
        for &id in SampleInstrument::ALL {
            if !timeline.notes.iter().any(|note| note.instrument == id) {
                continue;
            }
            let key = id.catalog_key();
            let bank = remote["instruments"][key].take();
            match self.bank(bank, id, &timeline, &base, &mut downloads) {
                Ok(local) => catalog["instruments"][key] = local,
                Err(reason) => issues.push(Issue::new(id, reason)),
            }
        }
        let dir = root.join("audio");
        fs::create_dir_all(&dir).map_err(|e| failure(e.into(), Reason::Storage))?;
        // A missing bank blocks playback, but the enabled banks can still
        // finish now and be reused when the user repairs the missing one.
        if !downloads.is_empty()
            && let Err(issue) = download_samples(root, &downloads, progress, get)
        {
            issues.push(issue);
        }
        if !issues.is_empty() {
            return Err(issues);
        }
        let save = |bytes: Vec<u8>| {
            let hash = ContentHash::of(&bytes);
            store(&dir, &bytes, &hash).map_err(|e| failure(e, Reason::Storage))?;
            Ok::<_, Vec<Issue>>(hash)
        };
        Ok(Audio {
            playback: save(
                serde_json::to_vec(&timeline)
                    .map_err(|_| vec![Issue::new(None, Reason::Timeline)])?,
            )?,
            catalog: save(
                serde_json::to_vec(&catalog)
                    .map_err(|_| vec![Issue::new(None, Reason::Damaged)])?,
            )?,
            samples: downloads.into_iter().map(|d| d.sample).collect(),
        })
    }

    fn timeline(
        &self,
        snapshot: &Snapshot,
        get: impl Fn(String, u64) -> Result<Vec<u8>, Error>,
    ) -> Result<ScorePlayback, Error> {
        let render = &snapshot.render;
        let mut timeline: ScorePlayback =
            serde_json::from_slice(&get(self.playback_url(snapshot), 32 * MIB)?)
                .map_err(|_| Error::Corrupt)?;
        if timeline.render_key != render.render_key
            || timeline.source_hash != render.manifest.source_hash
            || timeline.duration_seconds <= 0.
            || timeline.notes.is_empty()
            || timeline
                .notes
                .windows(2)
                .any(|pair| pair[0].start_seconds > pair[1].start_seconds)
            || timeline.notes.iter().any(|note| {
                note.pitch > 127
                    || note.velocity.is_some_and(|v| !(1..=127).contains(&v))
                    || note.start_seconds < 0.
                    || note.duration_seconds <= 0.
                    || note.start_seconds >= timeline.duration_seconds
            })
            || timeline
                .systems
                .iter()
                .any(|span| span.page == 0 || span.page as usize > render.manifest.pages.len())
        {
            return Err(Error::Corrupt);
        }
        if let Some(settings) = self.playback_settings(get)? {
            // Mirror playbackInstrument in the shared reader. Score settings
            // apply per part and never turn a percussion key into a pitched note.

            if private_revision(&render.render_key, &settings)? != snapshot.revision {
                // The user changed the arrangement while this edition was being prepared.
                return Err(Error::Interrupted);
            }
            let apply = |part: &str, instrument: &mut SampleInstrument| {
                if let Some(&selected) = settings.instruments.get(part)
                    && instrument.compatible_with(selected)
                {
                    *instrument = selected;
                }
            };
            for part in &mut timeline.parts {
                apply(&part.id, &mut part.instrument);
            }
            for note in &mut timeline.notes {
                apply(&note.part_id, &mut note.instrument);
            }
        }
        Ok(timeline)
    }

    fn bank(
        &self,
        mut bank: Value,
        id: SampleInstrument,
        timeline: &ScorePlayback,
        base: &str,
        downloads: &mut Vec<Download>,
    ) -> Result<Value, Reason> {
        if bank.is_null() {
            return Err(Reason::Missing);
        }
        if let Some(reason) = bank.get("unavailable") {
            return Err(match reason.as_str() {
                Some("missing") => Reason::Missing,
                Some("disabled") => Reason::Disabled,
                _ => Reason::Damaged,
            });
        }
        let known = BANKS.get(id.catalog_key()).ok_or(Reason::Damaged)?;
        let revision = if self.is_public() {
            None
        } else {
            known.revision.as_deref()
        };
        let version = bank
            .as_object_mut()
            .ok_or(Reason::Damaged)?
            .remove("revision");
        mapping::canonicalize(&mut bank);
        let mapping = ContentHash::of(&serde_json::to_vec(&bank).map_err(|_| Reason::Damaged)?);
        if mapping != known.mapping || version != revision.map(Value::from) {
            return Err(Reason::Damaged);
        }
        let samples = bank["samples"].as_array_mut().ok_or(Reason::Damaged)?;
        if id.is_keyed()
            && timeline
                .notes
                .iter()
                .filter(|n| n.instrument == id)
                .any(|note| !samples.iter().any(|s| s["pitch"] == note.pitch))
        {
            return Err(Reason::Missing);
        }
        for sample in samples {
            let path = sample["mp3"].as_str().ok_or(Reason::Damaged)?;
            let pin = known.files.get(path).ok_or(Reason::Damaged)?;
            let mut url = format!("{base}{path}");
            if let Some(revision) = revision {
                url.push_str("?v=");
                url.push_str(revision);
            }
            downloads.push(Download {
                sample: Recording {
                    instrument: id,
                    hash: pin.sha256.clone(),
                },
                size: pin.bytes,
                url,
            });
            // The reader picks one field according to the WebView's Vorbis
            // support. Both resolve to the same local MP3, also after an OS update.
            let local = format!("{}.mp3", pin.sha256);
            sample["mp3"] = Value::String(local.clone());
            sample["ogg"] = Value::String(local);
        }
        Ok(bank)
    }
}

fn download_samples(
    root: &Path,
    jobs: &[Download],
    progress: impl Fn(usize, usize) + Sync,
    get: impl Fn(String, u64) -> Result<Vec<u8>, Error> + Sync,
) -> Result<(), Issue> {
    let load = |job: &Download| {
        let hash = &job.sample.hash;
        if read(root, hash).is_some() {
            return Ok(());
        }
        let bytes = get(job.url.clone(), job.size)?;
        if bytes.len() as u64 != job.size || ContentHash::of(&bytes) != *hash {
            return Err(Error::Corrupt);
        }
        store(&root.join("audio"), &bytes, hash)
    };
    progress(0, jobs.len());
    struct Queue<'a> {
        pending: std::slice::Iter<'a, Download>,
        completed: usize,
        issue: Option<Issue>,
    }
    let queue = Mutex::new(Queue {
        pending: jobs.iter(),
        completed: 0,
        issue: None,
    });
    thread::scope(|scope| {
        for _ in 0..jobs.len().min(4) {
            scope.spawn(|| {
                loop {
                    let job = {
                        let mut state = queue.lock().unwrap();
                        if state.issue.is_some() {
                            break;
                        }
                        let Some(job) = state.pending.next() else {
                            break;
                        };
                        job
                    };
                    let result = load(job);
                    let mut state = queue.lock().unwrap();
                    if let Err(error) = result {
                        state.issue.get_or_insert(Issue::new(
                            job.sample.instrument,
                            reason(error, Reason::Damaged),
                        ));
                        break;
                    }
                    state.completed += 1;
                    progress(state.completed, jobs.len());
                }
            });
        }
    });
    match queue.into_inner().unwrap().issue {
        Some(issue) => Err(issue),
        None => Ok(()),
    }
}

#[cfg(test)]
#[path = "../tests/playback.rs"]
mod tests;
