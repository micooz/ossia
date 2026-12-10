use crate::{invalid, storage, AppError, ErrorCode, Result};
use ossia_engine::RunContext;
use ossia_types::{OmrSourceFormat, RealEsrganVariant};
use serde_json::{json, Value};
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

pub(crate) fn validate(
    home: &Path,
    path: &str,
    output_path: &str,
    model: RealEsrganVariant,
    bytes: &[u8],
) -> Result<()> {
    if !Path::new(path).is_absolute() {
        return Err(invalid("path must be absolute"));
    }
    let output = Path::new(output_path);
    if !output.is_absolute()
        || !output
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
    {
        return Err(invalid("outputPath must be an absolute PNG path"));
    }
    if output.exists() {
        return Err(invalid("outputPath already exists"));
    }
    let format = match image::guess_format(bytes).map_err(|e| invalid(e.to_string()))? {
        image::ImageFormat::Png => OmrSourceFormat::Png,
        image::ImageFormat::Jpeg => OmrSourceFormat::Jpeg,
        _ => return Err(invalid("enhance-image supports PNG and JPEG images")),
    };
    ossia_models::formats::validate(format, None, None, bytes)?;
    let preferences = crate::preferences::load(home)?;
    if !crate::audio_models::supported()
        || !preferences.realesrgan_enabled
        || !preferences.realesrgan_models.contains(&model)
        || !crate::realesrgan::installed(home, model)
    {
        return Err(AppError::new(
            ErrorCode::RuntimeUnavailable,
            "Real-ESRGAN model is not enabled and installed",
        ));
    }
    Ok(())
}

pub(crate) fn run(
    home: &Path,
    path: &str,
    output_path: &str,
    model: RealEsrganVariant,
    bytes: &[u8],
    context: &RunContext,
) -> Result<Value> {
    let _lease =
        crate::model_lease::shared(home, crate::realesrgan::lease_name(model)).map_err(storage)?;
    context.timing_stage(Some("waiting-for-model"));
    let _guard = loop {
        context.check()?;
        match WORKER.try_lock() {
            Ok(guard) => break guard,
            Err(std::sync::TryLockError::WouldBlock) => {
                std::thread::sleep(Duration::from_millis(50))
            }
            Err(_) => return Err(storage("image enhancement worker unavailable")),
        }
    };
    context.timing_stage(Some("preparing-model"));
    validate(home, path, output_path, model, bytes)?;
    let release = crate::realesrgan::installed_release(home, model)
        .ok_or_else(|| storage("Real-ESRGAN model is not installed"))?;
    let model_path = crate::realesrgan::release_path(home, release, model)
        .ok_or_else(|| storage("Real-ESRGAN model is not installed"))?;
    let (_, expected_size, expected_hash) = release
        .file(model)
        .ok_or_else(|| storage("Real-ESRGAN model is not installed"))?;
    let mut model_file = fs::File::open(&model_path).map_err(storage)?;
    let mut hash = Sha256::new();
    let mut total = 0u64;
    let mut buffer = [0u8; 65536];
    loop {
        context.check()?;
        let n = model_file.read(&mut buffer).map_err(storage)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > expected_size {
            return Err(invalid("Real-ESRGAN model checksum mismatch"));
        }
        hash.update(&buffer[..n]);
    }
    let actual: String = hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if total != expected_size || actual != expected_hash {
        return Err(invalid("Real-ESRGAN model checksum mismatch"));
    }
    let temp = tempfile::tempdir().map_err(storage)?;
    let input = temp.path().join("input");
    let result = temp.path().join("output.png");
    let log = temp.path().join("worker.log");
    fs::write(&input, bytes).map_err(storage)?;
    let stdout = fs::File::create(&log).map_err(storage)?;
    let stderr = stdout.try_clone().map_err(storage)?;
    let mut command = Command::new(std::env::current_exe().map_err(storage)?);
    command
        .arg("__realesrgan_worker")
        .arg(model_path)
        .arg(&input)
        .arg(&result)
        .arg(scale(model).to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(stderr));
    context.timing_stage(Some("model-inference"));
    let started = std::time::Instant::now();
    crate::diagnostics::event(
        "info",
        "model.worker_started",
        json!({"model":model,"tool":"realesrgan"}),
    );
    let mut child = ossia_process::ProcessTree::spawn(&mut command).map_err(|error| {
        crate::diagnostics::event(
            "warn",
            "model.worker_failed",
            json!({"model":model,"tool":"realesrgan","phase":"spawn"}),
        );
        storage(error)
    })?;
    let status = wait_worker(&mut child, &log, context).inspect_err(|error| {
        crate::diagnostics::event("warn", "model.worker_failed", json!({"model":model,"tool":"realesrgan","phase":"execute","errorCode":error.code,"durationMs":started.elapsed().as_millis() as u64}));
    })?;
    crate::diagnostics::event(
        if status.success() { "info" } else { "warn" },
        "model.worker_finished",
        json!({"model":model,"tool":"realesrgan","success":status.success(),"exitCode":status.code(),"durationMs":started.elapsed().as_millis() as u64}),
    );
    context.timing_stage(Some("validating-model-output"));
    if !status.success() {
        let message = fs::read_to_string(&log).unwrap_or_default();
        return Err(invalid(format!(
            "image enhancement failed: {}",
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
    let data = fs::read(&result).map_err(storage)?;
    if data.len() > 128 * 1024 * 1024 {
        return Err(invalid("enhanced PNG exceeds 128 MiB"));
    }
    ossia_models::formats::validate(OmrSourceFormat::Png, None, None, &data)?;
    let output = Path::new(output_path);
    let mut staged = tempfile::NamedTempFile::new_in(
        output
            .parent()
            .ok_or_else(|| invalid("outputPath has no parent"))?,
    )
    .map_err(storage)?;
    staged.write_all(&data).map_err(storage)?;
    context.check()?;
    staged
        .persist_noclobber(output)
        .map_err(|e| storage(e.error))?;
    Ok(outcome(path, output_path, model))
}

fn outcome(path: &str, output_path: &str, model: RealEsrganVariant) -> Value {
    json!({"action":"enhance-image", "inputPath":path, "outputPath":output_path, "model":model, "scale":scale(model)})
}

fn scale(model: RealEsrganVariant) -> u8 {
    match model {
        RealEsrganVariant::Fp32 => 2,
        RealEsrganVariant::X4Fp32 => 4,
    }
}

fn wait_worker(
    child: &mut ossia_process::ProcessTree,
    log: &Path,
    context: &RunContext,
) -> Result<std::process::ExitStatus> {
    let status = loop {
        if let Err(error) = context.check() {
            child.terminate();
            return Err(error);
        }
        if fs::metadata(log).is_ok_and(|metadata| metadata.len() > 1024 * 1024) {
            child.terminate();
            return Err(invalid("image enhancement worker log exceeds its limit"));
        }
        if let Ok(text) = fs::read_to_string(log) {
            if let Some(line) = text.lines().last() {
                let fields: Vec<_> = line.split_whitespace().collect();
                if fields.len() == 2 {
                    if let (Some(done), Some(total)) = (
                        fields[0]
                            .strip_prefix("tile=")
                            .and_then(|v| v.parse::<u32>().ok()),
                        fields[1]
                            .strip_prefix("total=")
                            .and_then(|v| v.parse::<u32>().ok()),
                    ) {
                        context.report_progress("image-enhancement", Some((done, total)));
                    }
                }
            }
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(error) => {
                child.terminate();
                return Err(storage(error));
            }
        }
    };
    child.terminate();
    Ok(status)
}

#[cfg(test)]
#[path = "../../tests/utils/image_enhance.rs"]
mod tests;
