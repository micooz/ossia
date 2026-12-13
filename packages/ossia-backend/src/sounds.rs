//! Immutable sound revisions shared by the desktop, score server and rendering jobs.
use crate::ContentHash;
use crate::{
    model_lease, preferences, storage, AppError, ErrorCode, Result, SampleInstrument, SoundStatus,
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeSet, HashMap},
    fs::{self, File},
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
    time::SystemTime,
};

/// Resolve the shared catalog and built-in recordings for playback and rendering.
pub fn audio_root(static_dir: Option<&Path>, development: bool) -> Option<PathBuf> {
    let dir = static_dir?;
    // Both Vite launchers keep the HTML in ui/dist, which can outlive changes to public/audio.
    if development && dir.ends_with("ui/dist") {
        return Some(dir.with_file_name("public").join("audio"));
    }
    Some(dir.join("audio"))
}

/// A pinned archive and the fingerprint of its unpacked files.
#[derive(Deserialize)]
pub struct Release {
    pub id: SampleInstrument,
    pub revision: String,
    pub digest: String,
    pub unpacked: u64,
    pub size: u32,
    pub sha256: String,
    pub file: String,
    pub tag: String,
}

static RELEASES: LazyLock<Vec<Release>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../scripts/audio/sounds.json"))
        .expect("valid sound lock")
});

/// Known revisions in newest-first order.
pub fn releases(id: SampleInstrument) -> impl Iterator<Item = &'static Release> {
    RELEASES.iter().rev().filter(move |r| r.id == id)
}

// A long-lived backend can serve many short auditions. Rehash recordings only
// when the installed revision or one of its file stamps has changed.
#[derive(PartialEq)]
struct Verified {
    root: PathBuf,
    files: Vec<(String, u64, SystemTime)>,
}

static VERIFIED: LazyLock<Mutex<HashMap<&'static str, Verified>>> = LazyLock::new(Mutex::default);
impl Release {
    pub fn root(&self, home: &Path) -> PathBuf {
        home.join("sounds")
            .join(self.id.catalog_key())
            .join(&self.revision)
    }

    /// Verify the exact mapping, recordings and credits before use or publication.
    pub fn verify(&self, root: &Path) -> Result<()> {
        let bank = read_bank(root, self.id)?;
        let mut names = BTreeSet::from(["manifest.json"]);
        for sample in bank["samples"]
            .as_array()
            .ok_or_else(|| storage("Missing sound samples"))?
        {
            for key in ["ogg", "mp3"] {
                names.insert(
                    sample[key]
                        .as_str()
                        .ok_or_else(|| storage("Invalid sound file"))?,
                );
            }
        }
        if let Some(notice) = bank["notice"].as_str() {
            names.insert(notice);
        }
        if let Some(sources) = bank["sources"].as_array() {
            for source in sources {
                names.insert(
                    source["notice"]
                        .as_str()
                        .ok_or_else(|| storage("Missing sound notice"))?,
                );
            }
        }
        if !fs::symlink_metadata(root).map_err(storage)?.is_dir()
            || !fs::symlink_metadata(root.join(self.id.catalog_key()))
                .map_err(storage)?
                .is_dir()
        {
            return Err(storage("Invalid sound directory"));
        }
        let mut verified = Verified {
            root: root.to_owned(),
            files: Vec::with_capacity(names.len()),
        };
        let mut remaining = self.unpacked;
        for name in names {
            if name != "manifest.json" && !valid_name(self.id, name) {
                return Err(storage("Invalid sound path"));
            }
            let path = root.join(name);
            let meta = fs::symlink_metadata(&path).map_err(storage)?;
            if !meta.is_file() || meta.len() > remaining {
                return Err(storage("Invalid sound file size"));
            }
            remaining -= meta.len();
            verified.files.push((
                name.to_owned(),
                meta.len(),
                meta.modified().map_err(storage)?,
            ));
        }
        let key = self.id.catalog_key();
        let installed = root
            .file_name()
            .is_some_and(|name| name == self.revision.as_str());
        if installed && VERIFIED.lock().unwrap().get(key) == Some(&verified) {
            return Ok(());
        }
        let mut contents = Vec::new();
        for (name, _, _) in &verified.files {
            let bytes = fs::read(root.join(name)).map_err(storage)?;
            contents.extend(name.as_bytes());
            contents.push(0);
            contents.extend(ContentHash::of(&bytes).as_str().as_bytes());
        }
        if remaining != 0 || ContentHash::of(&contents).as_str() != self.digest {
            return Err(storage("Sound checksum mismatch"));
        }
        if installed {
            VERIFIED.lock().unwrap().insert(key, verified);
        }
        Ok(())
    }
}

fn valid_name(id: SampleInstrument, name: &str) -> bool {
    let prefix = if id == SampleInstrument::Piano {
        "salamander"
    } else {
        id.catalog_key()
    };
    name.split_once('/').is_some_and(|(dir, file)| {
        dir == prefix
            && !file.is_empty()
            && !file.contains(['/', '\\', ':'])
            && !file.contains("..")
    })
}

/// Read the mapping for one instrument from a bundled or installed catalog.
pub fn read_bank(root: &Path, id: SampleInstrument) -> Result<Value> {
    let file = root.join("manifest.json");
    let meta = fs::symlink_metadata(&file).map_err(storage)?;
    if !meta.is_file() || meta.len() > 4 * 1024 * 1024 {
        return Err(storage("Invalid sound manifest"));
    }
    let mut catalog: Value =
        serde_json::from_slice(&fs::read(file).map_err(storage)?).map_err(storage)?;
    let bank = catalog["instruments"][id.catalog_key()].take();
    if !bank.is_object() {
        return Err(storage(format!(
            "Missing sound mapping: {}",
            id.catalog_key()
        )));
    }
    Ok(bank)
}

/// Hold a revision stable while reading its mapping and samples.
pub fn lease(home: &Path, id: SampleInstrument) -> Result<File> {
    model_lease::shared(home, &format!("sound-{}", id.catalog_key())).map_err(storage)
}

/// Prevent removal or replacement while a render uses this instrument.
pub fn exclusive(home: &Path, id: SampleInstrument) -> Result<File> {
    model_lease::try_exclusive(home, &format!("sound-{}", id.catalog_key()))
        .map_err(storage)?
        .ok_or_else(|| {
            AppError::new(
                ErrorCode::Conflict,
                "Sound is in use. Try again after rendering finishes.",
            )
        })
}

/// First installed compatible revision, including a damaged installation needing repair.
pub fn installed(home: &Path, id: SampleInstrument) -> Option<&'static Release> {
    releases(id).find(|r| r.root(home).exists())
}

/// Persistent status independent of the desktop's current download tasks.
pub fn status(
    home: &Path,
    audio: &Path,
    id: SampleInstrument,
    enabled: bool,
) -> Result<SoundStatus> {
    let _lease = lease(home, id)?;
    let builtin = id == SampleInstrument::Piano;
    let target = releases(id).next();
    let local = installed(home, id);
    let damaged = local.is_some_and(|r| r.verify(&r.root(home)).is_err());
    let installed = builtin || (local.is_some() && !damaged);
    let bank = match local.filter(|_| !damaged) {
        Some(r) => read_bank(&r.root(home), id)?,
        None => read_bank(audio, id)?,
    };
    let sources = bank["source"]
        .as_str()
        .into_iter()
        .chain(
            bank["sources"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|s| s["source"].as_str()),
        )
        .map(String::from)
        .collect();
    Ok(SoundStatus {
        instrument: id,
        name: bank["name"]
            .as_str()
            .unwrap_or(id.catalog_key())
            .to_string(),
        sources,
        license: bank["license"].as_str().unwrap_or_default().into(),
        license_url: bank["licenseUrl"].as_str().unwrap_or_default().into(),
        download_bytes: target.map_or(0, |r| r.size),
        installed_bytes: local.map_or(0, |r| r.unpacked),
        installed,
        enabled: builtin || (enabled && installed),
        damaged,
        update_available: installed
            && local
                .zip(target)
                .is_some_and(|(a, b)| a.revision != b.revision),
        downloading: false,
        progress: 0,
        error: None,
    })
}

/// Attach only the required managed instruments to a job. Retain the returned leases for its lifetime.
pub fn attach(
    home: &Path,
    context: &mut ossia_engine::RunContext,
    ids: impl Iterator<Item = SampleInstrument>,
    preview: bool,
) -> Result<Vec<File>> {
    let enabled = preferences::load(home)?.enabled_sounds;
    let mut leases = Vec::new();
    let mut banks = HashMap::new();
    for id in ids {
        if id == SampleInstrument::Piano || banks.contains_key(id.catalog_key()) {
            continue;
        }
        leases.push(lease(home, id)?);
        let bank = match installed(home, id) {
            None => Err("download"),
            Some(r) if r.verify(&r.root(home)).is_err() => Err("repair"),
            Some(_) if !preview && !enabled.contains(&id) => Err("enable"),
            Some(r) => Ok(r.root(home)),
        };
        banks.insert(id.catalog_key(), bank);
    }
    context.sound_banks = Some(banks);
    Ok(leases)
}

/// Serve only explicitly mapped files from enabled libraries.
pub fn sample(home: &Path, audio: &Path, name: &str, revision: Option<&str>) -> Result<Vec<u8>> {
    let missing = || AppError::new(ErrorCode::NotFound, "Sound sample unavailable");
    let id = SampleInstrument::ALL
        .iter()
        .copied()
        .find(|id| valid_name(*id, name))
        .ok_or_else(missing)?;
    let _lease = lease(home, id)?;
    let root = if id == SampleInstrument::Piano {
        audio.to_owned()
    } else {
        let release = installed(home, id).ok_or_else(missing)?;
        if revision != Some(&release.revision)
            || !preferences::load(home)?.enabled_sounds.contains(&id)
        {
            return Err(missing());
        }
        release.root(home)
    };
    let bank = read_bank(&root, id)?;
    if !bank["samples"]
        .as_array()
        .is_some_and(|samples| samples.iter().any(|s| s["ogg"] == name || s["mp3"] == name))
    {
        return Err(missing());
    }
    let path = root.join(name);
    if !fs::symlink_metadata(&path).map_err(storage)?.is_file()
        || !path
            .canonicalize()
            .map_err(storage)?
            .starts_with(root.canonicalize().map_err(storage)?)
    {
        return Err(missing());
    }
    fs::read(path).map_err(storage)
}

/// Browser catalog includes the current revision and reason for each unavailable bank.
pub fn catalog(home: &Path, audio: &Path) -> Result<Value> {
    let enabled = preferences::load(home)?.enabled_sounds;
    let mut instruments = serde_json::Map::new();
    for &id in SampleInstrument::ALL {
        let _lease = lease(home, id)?;
        let bank = if id == SampleInstrument::Piano {
            read_bank(audio, id)?
        } else if let Some(r) = installed(home, id) {
            let root = r.root(home);
            if r.verify(&root).is_err() {
                serde_json::json!({"unavailable":"damaged"})
            } else if !enabled.contains(&id) {
                serde_json::json!({"unavailable":"disabled"})
            } else {
                let mut bank = read_bank(&root, id)?;
                bank["revision"] = Value::String(r.revision.clone());
                bank
            }
        } else {
            serde_json::json!({"unavailable":"missing"})
        };
        instruments.insert(id.catalog_key().to_string(), bank);
    }
    Ok(serde_json::json!({"version":1,"instruments":instruments}))
}
