use crate::{invalid, storage, AppError, ErrorCode, Result};
use ossia_engine::RunContext;
use ossia_types::{AudioSeparationModel, AudioStem};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
    sync::Mutex,
    time::Duration,
};

static WORKER: Mutex<()> = Mutex::new(());
const DEFAULT_STEMS: [AudioStem; 2] = [AudioStem::Vocals, AudioStem::Accompaniment];

pub(crate) fn resolve_stems(stems: Option<Vec<AudioStem>>) -> Result<Vec<AudioStem>> {
    let resolved = stems.unwrap_or_else(|| DEFAULT_STEMS.to_vec());
    if resolved.is_empty() {
        return Err(invalid("stems must contain at least one stem"));
    }
    let mut seen = Vec::with_capacity(resolved.len());
    for stem in &resolved {
        if seen.contains(stem) {
            return Err(invalid(format!("duplicate stem requested: {}", stem.id())));
        }
        seen.push(*stem);
    }
    Ok(resolved)
}

fn is_wav_header(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WAVE"
}

pub(crate) fn validate(
    home: &Path,
    path: &str,
    output_dir: &str,
    model: AudioSeparationModel,
    stems: &[AudioStem],
    bytes: &[u8],
) -> Result<()> {
    if !Path::new(path).is_absolute() {
        return Err(invalid("path must be absolute"));
    }
    let dir = Path::new(output_dir);
    if !dir.is_absolute() {
        return Err(invalid("outputDir must be an absolute directory path"));
    }
    if dir.exists() && !dir.is_dir() {
        return Err(invalid("outputDir exists and is not a directory"));
    }
    for stem in stems {
        let target = dir.join(format!("{}.wav", stem.id()));
        if target.exists() {
            return Err(invalid(format!(
                "output stem already exists: {}",
                target.display()
            )));
        }
    }
    if bytes.len() > 128 * 1024 * 1024 {
        return Err(invalid("separate-audio requires a WAV of at most 128 MiB"));
    }
    if !is_wav_header(bytes) {
        return Err(invalid("separate-audio supports WAV audio files"));
    }
    let preferences = crate::preferences::load(home)?;
    let (enabled, installed) = match model {
        AudioSeparationModel::Scnet => (preferences.scnet_enabled, crate::scnet::installed(home)),
    };
    if !crate::audio_models::supported() || !enabled || !installed {
        return Err(AppError::new(
            ErrorCode::RuntimeUnavailable,
            "SCNet audio separation model is not enabled and installed",
        ));
    }
    Ok(())
}

fn verify_model_file(
    path: &Path,
    expected_size: u64,
    expected_hash: &str,
    context: &RunContext,
) -> Result<()> {
    let mut file = fs::File::open(path).map_err(storage)?;
    let mut hash = Sha256::new();
    let mut total = 0u64;
    let mut buffer = [0u8; 65536];
    loop {
        context.check()?;
        let n = file.read(&mut buffer).map_err(storage)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > expected_size {
            return Err(invalid("SCNet model checksum mismatch"));
        }
        hash.update(&buffer[..n]);
    }
    let actual: String = hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if total != expected_size || actual != expected_hash {
        return Err(invalid("SCNet model checksum mismatch"));
    }
    Ok(())
}

pub(crate) fn run(
    home: &Path,
    path: &str,
    output_dir: &str,
    model: AudioSeparationModel,
    stems: &[AudioStem],
    bytes: &[u8],
    context: &RunContext,
) -> Result<Value> {
    let lease_name = match model {
        AudioSeparationModel::Scnet => "scnet",
    };
    let _lease = crate::model_lease::shared(home, lease_name).map_err(storage)?;
    context.timing_stage(Some("waiting-for-model"));
    let _guard = loop {
        context.check()?;
        match WORKER.try_lock() {
            Ok(guard) => break guard,
            Err(std::sync::TryLockError::WouldBlock) => {
                std::thread::sleep(Duration::from_millis(50))
            }
            Err(_) => return Err(storage("audio separation worker unavailable")),
        }
    };
    context.timing_stage(Some("preparing-model"));
    validate(home, path, output_dir, model, stems, bytes)?;
    let release = crate::scnet::installed_release(home)
        .ok_or_else(|| storage("SCNet model is not installed"))?;
    let model_file = crate::scnet::model_path(home, release);
    let (_, expected_size, expected_hash) = release.files[0];
    verify_model_file(&model_file, expected_size, expected_hash, context)?;

    let temp = tempfile::tempdir().map_err(storage)?;
    let input = temp.path().join("input.wav");
    let temp_out = temp.path().join("stems");
    let log = temp.path().join("worker.log");
    let progress = temp.path().join("progress.json");
    fs::write(&input, bytes).map_err(storage)?;
    let stdout = fs::File::create(&log).map_err(storage)?;
    let stderr = stdout.try_clone().map_err(storage)?;
    let stem_ids: Vec<&str> = stems.iter().map(|s| s.id()).collect();
    let stems_json = serde_json::to_string(&stem_ids).map_err(storage)?;

    let mut command = Command::new(std::env::current_exe().map_err(storage)?);
    command
        .arg("__audio_worker")
        .arg("scnet")
        .arg(&model_file)
        .arg(&input)
        .arg(&temp_out)
        .arg(&stems_json)
        .env(ossia_models::audio_progress::PROGRESS_FILE_ENV, &progress)
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr));

    context.timing_stage(Some("model-inference"));
    context.report_progress("separating-audio", None);
    let mut child = ossia_process::ProcessTree::spawn(&mut command).map_err(|error| {
        crate::diagnostics::event(
            "warn",
            "model.worker_failed",
            json!({"model":model,"tool":"scnet","phase":"spawn"}),
        );
        storage(error)
    })?;
    let status = crate::core::worker::wait_audio_with_phase(
        &mut child,
        &log,
        &progress,
        "scnet",
        "separating-audio",
        context,
    )?;

    context.timing_stage(Some("validating-model-output"));
    if !status.success() {
        let message = fs::read_to_string(&log).unwrap_or_default();
        return Err(invalid(format!(
            "audio separation failed: {}",
            message
                .chars()
                .rev()
                .take(2000)
                .collect::<String>()
                .chars()
                .rev()
                .collect::<String>()
        )));
    }
    context.check()?;

    let mut produced = Vec::with_capacity(stems.len());
    for stem in stems {
        let stem_file = temp_out.join(format!("{}.wav", stem.id()));
        let data = fs::read(&stem_file).map_err(storage)?;
        if data.len() > 128 * 1024 * 1024 || !is_wav_header(&data) {
            return Err(invalid(format!(
                "separated stem {} is invalid or exceeds 128 MiB",
                stem.id()
            )));
        }
        produced.push((*stem, data));
    }

    let out_dir = Path::new(output_dir);
    fs::create_dir_all(out_dir).map_err(storage)?;
    let mut stem_paths = Map::new();
    for (stem, data) in produced {
        let dest = out_dir.join(format!("{}.wav", stem.id()));
        let mut staged = tempfile::NamedTempFile::new_in(out_dir).map_err(storage)?;
        staged.write_all(&data).map_err(storage)?;
        context.check()?;
        staged
            .persist_noclobber(&dest)
            .map_err(|e| storage(e.error))?;
        stem_paths.insert(
            stem.id().into(),
            Value::String(dest.to_string_lossy().into_owned()),
        );
    }

    Ok(json!({
        "action": "separate-audio",
        "inputPath": path,
        "outputDir": output_dir,
        "model": model,
        "sampleRate": 44_100,
        "stems": Value::Object(stem_paths),
    }))
}

#[cfg(test)]
#[path = "../../tests/utils/audio_separate.rs"]
mod tests;
