//! Local, management-only diagnostics export.
use crate::{config, model_install::Installers, runtime::snapshot, storage, Management};
use ossia_backend::{diagnostics, preferences, server::Config, sounds, ManagementSnapshot, Result};
use serde_json::{json, Value};
use std::{io::Write, path::Path};
use zip::{write::SimpleFileOptions, ZipWriter};

#[tauri::command]
pub(crate) async fn management_export_diagnostics(
    state: tauri::State<'_, Management>,
) -> Result<bool> {
    let config = config(&state)?;
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter("ZIP", &["zip"])
        .set_file_name("ossia-diagnostics.zip")
        .save_file()
        .await
    else {
        return Ok(false);
    };
    let path = file.path().to_owned();
    let runtime = snapshot(&config).await;
    let models = state.models.clone();
    let banks = state.sounds.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut info = environment(&runtime);
        info["models"] =
            inventory(&config, &models).unwrap_or_else(|error| json!({"errorCode":error.code}));
        info["sounds"] = sound_inventory(&config, &banks)
            .unwrap_or_else(|error| json!({"errorCode":error.code}));
        save(
            &path,
            &info,
            &diagnostics::recent_records(&config.home).map_err(storage)?,
        )?;
        Ok(true)
    })
    .await
    .map_err(storage)?
}

// Project individual fields. The full management snapshot includes paths,
// addresses and free-form messages that must never be serialized here.
fn environment(status: &ManagementSnapshot) -> Value {
    let runtime = status.runtime.as_ref();
    json!({
        "version":env!("CARGO_PKG_VERSION"),"os":std::env::consts::OS,
        "arch":std::env::consts::ARCH,"lilypondVersion":ossia_engine::LILYPOND_VERSION,
        "backend":{"running":runtime.is_some(),"errorCode":status.error.as_ref().map(|e|e.code),
            "version":runtime.map(|r|&r.runtime_version),"protocol":runtime.map(|r|r.protocol_version),
            "schema":runtime.map(|r|r.schema_version)}
    })
}

fn inventory(config: &Config, models: &Installers) -> Result<Value> {
    let home = &config.home;
    let prefs = preferences::load(home)?;
    let mut items = Vec::new();
    let mut add = |name: &str,
                   variant: Value,
                   version: Option<String>,
                   installed: bool,
                   enabled: bool,
                   downloading: bool| {
        items.push(json!({"tool":name,"model":variant,"version":version,"installed":installed,"enabled":enabled,"downloading":downloading}));
    };
    let app = models.audiveris.status(home);
    add(
        "audiveris",
        Value::Null,
        app.installed_version,
        app.installed,
        prefs.audiveris_enabled,
        app.downloading,
    );
    for item in models
        .audiveris_languages
        .status(home, &prefs.audiveris_languages)
    {
        add(
            "audiveris-language",
            json!(item.language),
            item.installed_version,
            item.installed,
            item.enabled,
            item.downloading,
        );
    }
    for item in models.muscriptor.status(home)?.models {
        add(
            "muscriptor",
            json!(item.model),
            item.installed_version,
            item.installed,
            item.enabled,
            item.downloading,
        );
    }
    for item in models.realesrgan.status(home)?.models {
        add(
            "realesrgan",
            json!(item.model),
            item.installed_version,
            item.installed,
            item.enabled,
            item.downloading,
        );
    }
    macro_rules! single {
        ($name:literal,$manager:ident) => {
            let item = models.$manager.status(home)?;
            add(
                $name,
                Value::Null,
                item.installed_version,
                item.installed,
                item.enabled,
                item.downloading,
            );
        };
    }
    single!("mobimml-piano", mobimml_piano);
    single!("beat-this", beat_this);
    single!("duet", duet);
    single!("dettato", dettato);
    single!("scnet", scnet);
    single!("transkun", transkun);
    single!("basic-pitch", basic_pitch);
    single!("rosvot", rosvot);
    single!("copisteria", copisteria);
    single!("homr", homr);
    Ok(Value::Array(items))
}

fn sound_inventory(config: &Config, banks: &crate::sounds::Manager) -> Result<Value> {
    Ok(Value::Array(
        banks
            .list(config)?
            .into_iter()
            .map(|bank| {
                let version = if bank.instrument == ossia_types::SampleInstrument::Piano {
                    Some(env!("CARGO_PKG_VERSION"))
                } else {
                    sounds::installed(&config.home, bank.instrument).map(|r| r.revision.as_str())
                };
                json!({
                    "instrument":bank.instrument, "version":version, "installed":bank.installed,
                    "enabled":bank.enabled, "damaged":bank.damaged, "downloading":bank.downloading
                })
            })
            .collect(),
    ))
}

fn save(path: &Path, info: &Value, records: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| storage("Missing export directory"))?;
    let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(storage)?;
    let mut zip = ZipWriter::new(temp.as_file_mut());
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("environment.json", options)
        .map_err(storage)?;
    serde_json::to_writer_pretty(&mut zip, info).map_err(storage)?;
    zip.start_file("diagnostics.jsonl", options)
        .map_err(storage)?;
    zip.write_all(records).map_err(storage)?;
    zip.finish().map_err(storage)?.sync_all().map_err(storage)?;
    temp.persist(path).map_err(storage)?;
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/commands/diagnostics.rs"]
mod tests;
