#![cfg(feature = "gui")]
mod commands;
mod community;
mod download_source;
mod lan_requests;
mod model_install;
mod preferences;
mod runtime;
mod single_instance;
mod sounds;
mod transfer;
mod tray;
mod update;
mod website;
mod window;

pub use website::desktop_arguments;

use ossia_backend::{AppError, ErrorCode, Result, UiLanguage, server};
use runtime::QuitState;
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::Manager;

#[derive(Clone)]
struct Management {
    config: Result<server::Config>,
    runtime_lock: Arc<tokio::sync::Mutex<()>>,
    preferences_lock: Arc<Mutex<()>>,
    quit: Arc<QuitState>,
    update: Option<update::UpdateService>,
    models: model_install::Installers,
    sounds: sounds::Manager,
}

fn config(state: &Management) -> Result<server::Config> {
    state.config.clone()
}

fn storage(error: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::StorageError, error.to_string())
}

pub(crate) fn open_external(target: &str) -> Result<()> {
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("/usr/bin/open");
    #[cfg(target_os = "windows")]
    let mut command = std::process::Command::new("rundll32.exe");
    #[cfg(target_os = "windows")]
    command.arg("url.dll,FileProtocolHandler");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut command = std::process::Command::new("xdg-open");
    let status = command.arg(target).status().map_err(storage)?;
    if !status.success() {
        return Err(storage("default browser could not open the link"));
    }
    Ok(())
}

fn startup_error_message(
    error: &str,
    preferences_path: Option<&std::path::Path>,
    language: UiLanguage,
) -> (&'static str, String) {
    let (title, intro, label) = if language == UiLanguage::ZhCn {
        ("Ossia 无法启动", "启动时发生错误。", "配置文件")
    } else {
        (
            "Ossia could not start",
            "An error occurred during startup.",
            "Preferences file",
        )
    };
    let location = preferences_path
        .map(|path| format!("\n\n{label}: {}", path.display()))
        .unwrap_or_default();
    (title, format!("{intro}\n\n{error}{location}"))
}

fn show_startup_error(error: &str, preferences_path: Option<&std::path::Path>) {
    let (title, message) =
        startup_error_message(error, preferences_path, preferences::system_language());
    eprintln!("ossia: {message}");
    rfd::MessageDialog::new()
        .set_title(title)
        .set_description(message)
        .set_level(rfd::MessageLevel::Error)
        .show();
}

fn startup_failed(phase: &'static str, code: ErrorCode) {
    ossia_backend::diagnostics::event(
        "error",
        "desktop.start_failed",
        serde_json::json!({"phase":phase,"errorCode":code}),
    );
    ossia_backend::diagnostics::flush();
}

/// Start the management application or activate its existing window.
pub fn run(config: Result<server::Config>, show_main_window: bool) {
    ossia_backend::diagnostics::event(
        "info",
        "desktop.start",
        serde_json::json!({"os":std::env::consts::OS,"arch":std::env::consts::ARCH,"mode":if cfg!(debug_assertions) {"debug"} else {"release"}}),
    );
    let started = std::time::Instant::now();
    let activation = website::launch_argument();
    let _instance = match &config {
        Ok(config) => match single_instance::acquire(&config.home) {
            Ok(Some(owner)) => Some(owner),
            Ok(None) => {
                if show_main_window
                    && let Err(error) = tauri::async_runtime::block_on(single_instance::activate(
                        &config.home,
                        Duration::from_secs(30),
                        activation.as_deref(),
                    ))
                {
                    startup_failed("activate", error.code);
                    if activation.is_some() {
                        let hint = match preferences::system_language() {
                            UiLanguage::ZhCn => {
                                "无法连接已运行的 Ossia。请退出 Ossia，安装或更新至最新版后重试。"
                            }
                            UiLanguage::EnUs => {
                                "Could not reach the running copy of Ossia. Quit Ossia, install or update to the latest version, then try again."
                            }
                        };
                        show_startup_error(hint, None);
                    } else {
                        show_startup_error(&error.to_string(), None);
                    }
                }
                return;
            }
            Err(error) => {
                startup_failed("instance", error.code);
                show_startup_error(&error.to_string(), None);
                return;
            }
        },
        Err(_) => None,
    };
    let config = config.and_then(|config| {
        ossia_integrations::launcher::publish(
            &config.home,
            &std::env::current_exe().map_err(storage)?,
        )?;
        Ok(config)
    });
    if let Err(error) = &config {
        ossia_backend::diagnostics::event(
            "error",
            "desktop.configuration_failed",
            serde_json::json!({"errorCode":error.code}),
        );
    }
    if let Ok(config) = &config
        && let Err(error) = tauri::async_runtime::block_on(runtime::prepare_model_migration(config))
    {
        startup_failed("migration", error.code);
        show_startup_error(&error.to_string(), None);
        return;
    }
    let startup = config.as_ref().map_err(Clone::clone).and_then(|config| {
        let preferences = preferences::initialize(config)?;
        let args = preferences::autostart_args(config)?;
        let update = update::UpdateService::new(&config.home, &preferences);
        Ok((preferences, args, update))
    });
    let (initial_preferences, autostart_args, update) = match startup {
        Ok(startup) => startup,
        Err(error) => {
            startup_failed(
                if config.is_ok() {
                    "preferences"
                } else {
                    "configuration"
                },
                error.code,
            );
            let preferences_path = config
                .as_ref()
                .ok()
                .map(|config| config.home.join("preferences.json"));
            show_startup_error(&error.to_string(), preferences_path.as_deref());
            return;
        }
    };
    let management = Management {
        config: config.clone(),
        runtime_lock: Arc::new(tokio::sync::Mutex::new(())),
        preferences_lock: Arc::new(Mutex::new(())),
        quit: QuitState::new(),
        update: Some(update),
        models: model_install::Installers::default(),
        sounds: sounds::Manager::default(),
    };
    if let Ok(config) = &config {
        management
            .models
            .initialize(&config.home, &initial_preferences);
    }
    let autostart = tauri_plugin_autostart::Builder::new()
        .app_name(if cfg!(debug_assertions) {
            "ossia-dev"
        } else {
            "ossia"
        })
        .args(autostart_args)
        .build();

    let builder = tauri::Builder::default()
        .plugin(autostart)
        .manage(website::Bridge::default())
        .manage(management.clone());
    let app = builder
        .setup(move |app| {
            preferences::refresh_autostart(app.handle()).inspect_err(|e| startup_failed("autostart", e.code))?;
            let preferences = initial_preferences;
            let language = preferences::language(&preferences);
            runtime::start_runtime(app.handle().clone(), config.clone(), management.clone());
            window::create(
                app.handle(),
                preferences::show_on_startup(preferences.startup_action, show_main_window),
                language,
            ).inspect_err(|e| startup_failed("window", e.code))?;
            if let Ok(config) = &config {
                let listener = single_instance::listen(&config.home).inspect_err(|e| startup_failed("listen", e.code))?;
                single_instance::serve(listener, app.handle().clone());
            }
            if let Some(url) = activation {
                website::open(app.handle(), &url);
            }
            tray::install(app.handle(), language, preferences.tray_click_action).inspect_err(|e| startup_failed("tray", e.code))?;
            if let Ok(config) = config.clone() {
                lan_requests::watch(app.handle().clone(), config.clone(), management.quit.clone());
                preferences::watch_language(app.handle().clone(), config, language);
            }
            update::runtime::start_update_schedule(app.handle().clone(), management.clone());
            commands::agents::sync_managed(app.handle().clone(), config);
            let channel = update::version::effective_channel(preferences.update_channel, update::version::build_stamp());
            ossia_backend::diagnostics::event(
                "info",
                "desktop.ready",
                serde_json::json!({"durationMs":started.elapsed().as_millis() as u64,"channel":channel}),
            );
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::service::management_status,
            commands::library::management_take_website_score,
            commands::service::management_open_data_directory,
            commands::service::management_open_log_directory,
            commands::diagnostics::management_export_diagnostics,
            commands::service::management_start,
            commands::service::management_stop,
            commands::service::management_doctor,
            commands::agents::management_skills_state,
            commands::agents::management_skills_change,
            commands::agents::management_agents_state,
            commands::agents::management_agent_manual_integration,
            commands::agents::management_agents_change,
            commands::agents::management_agents_forget,
            commands::preferences::management_preferences,
            commands::preferences::management_preferences_change,
            commands::preferences::management_autostart_set,
            commands::library::management_open_service,
            commands::library::management_lan,
            commands::library::management_storage_status,
            commands::library::management_storage_cleanup,
            website::management_drop_score,
            commands::library::management_score_copy,
            commands::library::management_scores,
            commands::library::management_archived_scores,
            commands::library::management_score_preview,
            commands::library::management_rename_score,
            commands::library::management_archive_score,
            commands::library::management_restore_score,
            commands::library::management_delete_score,
            commands::library::management_open_score,
            commands::sounds::management_sounds,
            commands::sounds::management_sound_change,
            commands::sounds::management_sound_preview,
            commands::audio::management_beat_this_status,
            commands::audio::management_beat_this_set_enabled,
            commands::audio::management_beat_this_delete,
            commands::audio::management_beat_this_update,
            commands::audio::management_beat_this_cancel,
            commands::audio::management_dettato_status,
            commands::audio::management_dettato_set_enabled,
            commands::audio::management_dettato_delete,
            commands::audio::management_dettato_update,
            commands::audio::management_dettato_cancel,
            commands::audio::management_scnet_status,
            commands::audio::management_scnet_set_enabled,
            commands::audio::management_scnet_delete,
            commands::audio::management_scnet_update,
            commands::audio::management_scnet_cancel,
            commands::audio::management_transkun_status,
            commands::audio::management_transkun_set_enabled,
            commands::audio::management_transkun_delete,
            commands::audio::management_transkun_update,
            commands::audio::management_transkun_cancel,
            commands::audio::management_basic_pitch_status,
            commands::audio::management_basic_pitch_set_enabled,
            commands::audio::management_basic_pitch_delete,
            commands::audio::management_basic_pitch_update,
            commands::audio::management_basic_pitch_cancel,
            commands::audio::management_rosvot_status,
            commands::audio::management_rosvot_set_enabled,
            commands::audio::management_rosvot_delete,
            commands::audio::management_rosvot_update,
            commands::audio::management_rosvot_cancel,
            commands::audio::management_duet_status,
            commands::audio::management_duet_set_enabled,
            commands::audio::management_duet_delete,
            commands::audio::management_duet_update,
            commands::audio::management_duet_cancel,
            commands::audio::management_mobimml_piano_status,
            commands::audio::management_mobimml_piano_set_enabled,
            commands::audio::management_mobimml_piano_cancel,
            commands::audio::management_mobimml_piano_delete,
            commands::audio::management_mobimml_piano_reinstall,
            commands::audio::management_mobimml_piano_update,
            commands::omr::management_copisteria_status,
            commands::omr::management_copisteria_set_enabled,
            commands::omr::management_copisteria_cancel,
            commands::omr::management_copisteria_delete,
            commands::omr::management_copisteria_reinstall,
            commands::omr::management_copisteria_update,
            commands::omr::management_homr_status,
            commands::omr::management_homr_set_enabled,
            commands::omr::management_homr_cancel,
            commands::omr::management_homr_delete,
            commands::omr::management_homr_reinstall,
            commands::omr::management_homr_update,
            commands::muscriptor::management_muscriptor_status,
            commands::muscriptor::management_muscriptor_set_enabled,
            commands::muscriptor::management_muscriptor_set_model,
            commands::muscriptor::management_muscriptor_cancel_download,
            commands::muscriptor::management_muscriptor_delete,
            commands::muscriptor::management_muscriptor_reinstall,
            commands::muscriptor::management_muscriptor_update,
            commands::realesrgan::management_realesrgan_status,
            commands::realesrgan::management_realesrgan_set_enabled,
            commands::realesrgan::management_realesrgan_set_model,
            commands::realesrgan::management_realesrgan_delete,
            commands::realesrgan::management_realesrgan_update,
            commands::realesrgan::management_realesrgan_cancel,
            commands::audiveris::management_audiveris_install_status,
            commands::audiveris::management_audiveris_set_enabled,
            commands::audiveris::management_audiveris_update,
            commands::audiveris::management_audiveris_cancel,
            commands::audiveris::management_audiveris_delete,
            commands::audiveris::management_audiveris_languages_status,
            commands::audiveris::management_audiveris_language_set_enabled,
            commands::audiveris::management_audiveris_language_update,
            commands::audiveris::management_audiveris_language_cancel,
            commands::audiveris::management_audiveris_language_delete,
            update::runtime::update_state,
            update::runtime::update_check,
            update::runtime::update_cancel,
            update::runtime::release_notes,
            update::runtime::update_apply,
            update::runtime::update_token_set,
            commands::community::get_community_channels,
            commands::community::refresh_community_channels,
            commands::community::get_community_qrcode,
            update::runtime::open_external_url
        ])
        .build(tauri::generate_context!());

    let app = match app {
        Ok(app) => app,
        Err(error) => {
            startup_failed("build", ErrorCode::RuntimeUnavailable);
            show_startup_error(&error.to_string(), None);
            return;
        }
    };

    app.run(|handle, event| match event {
        tauri::RunEvent::ExitRequested { api, .. } => {
            let quit = handle.state::<Management>().quit.clone();
            if !quit.approved() {
                api.prevent_exit();
                runtime::request_quit(handle);
            }
        }
        tauri::RunEvent::Exit => {
            let state = handle.state::<Management>();
            update::runtime::finish_update_on_quit(&state);
            state.quit.record_exit();
        }
        #[cfg(target_os = "macos")]
        tauri::RunEvent::Opened { urls } => {
            for url in urls {
                website::open(handle, url.as_str());
            }
        }
        #[cfg(target_os = "macos")]
        tauri::RunEvent::Reopen { .. } => {
            if let Err(error) = window::show(handle) {
                eprintln!("ossia: cannot reopen the management window: {error}");
            }
        }
        _ => {}
    });
}

#[cfg(test)]
#[path = "../tests/lib.rs"]
mod tests;
