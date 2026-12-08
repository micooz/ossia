use super::*;
use ossia_engine::UiPreferences;

#[test]
fn int4_unconditioned_cache_keeps_old_confirmations_available() {
    let home = tempfile::tempdir().unwrap();
    let input = b"audio";
    let hash = ContentHash::of(input);
    let token = ContentHash::of(b"confirmation");
    let root = home.path().join("imports/audio/muscriptor");
    let legacy = legacy_int4_cache(&root, &hash);
    let current = cache_path(&root, &hash, MuscriptorVariant::MediumInt4, None);
    assert_ne!(current, legacy);
    fs::create_dir_all(&legacy).unwrap();
    let midi = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/inputs/midi-valid.mid"
    ));
    fs::write(legacy.join("output.mid"), midi).unwrap();
    fs::write(legacy.join("output.sha256"), ContentHash::of(midi).as_str()).unwrap();
    fs::write(legacy.join(format!("confirmation-{token}")), b"").unwrap();
    let prefs = UiPreferences {
        muscriptor_enabled: true,
        ..UiPreferences::default()
    };
    crate::preferences::save(home.path(), &prefs).unwrap();
    let mut context = RunContext::new(Duration::from_secs(5));
    context.model_service = Some("muscriptor-medium-int4".into());
    context.model_service_config =
        Some(super::super::super::model_services::muscriptor_fingerprint(
            home.path(),
            MuscriptorVariant::MediumInt4,
        ));
    assert_eq!(
        confirmed_variant(home.path(), input, &token, None),
        Some(MuscriptorVariant::MediumInt4)
    );
    let (result, path, _, _, cached_model) =
        transcribe(home.path(), input, Some(&token), &context).unwrap();
    assert_eq!(result, midi);
    assert_eq!(
        context.progress().unwrap().phase,
        "reusing-audio-transcription"
    );
    assert_eq!(path, legacy.join("output.mid"));
    assert_eq!(
        cached_model.revision,
        crate::muscriptor::model(MuscriptorVariant::MediumInt4).revision
    );
}

#[test]
fn cache_and_confirmations_are_bound_to_instruments() {
    let home = tempfile::tempdir().unwrap();
    let input = b"input";
    let hash = ContentHash::of(input);
    let token = ContentHash::of(b"confirm");
    let variant = MuscriptorVariant::SmallFp32;
    let root = home.path().join("imports/audio/muscriptor");
    let options = ossia_types::AudioOptions {
        instruments: Some(vec!["violin".into()]),
    };
    let cache = cache_path(&root, &hash, variant, Some(&options));
    assert_ne!(cache, cache_path(&root, &hash, variant, None));
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join(format!("confirmation-{token}")), b"").unwrap();
    assert_eq!(
        confirmed_variant(home.path(), input, &token, Some(&options)),
        Some(variant)
    );
    assert_eq!(confirmed_variant(home.path(), input, &token, None), None);
}

#[cfg(windows)]
#[test]
fn worker_starts_without_visible_console() {
    use windows_sys::Win32::{
        System::Console::GetConsoleWindow, UI::WindowsAndMessaging::IsWindowVisible,
    };

    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::System::Threading::DETACHED_PROCESS;

    const CHILD: &str = "OSSIA_TEST_AUDIO_WORKER_CONSOLE";
    if std::env::var_os(CHILD).as_deref() == Some(std::ffi::OsStr::new("worker")) {
        let window = unsafe { GetConsoleWindow() };
        assert!(window.is_null() || unsafe { IsWindowVisible(window) } == 0);
        return;
    }

    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            "core::audio::muscriptor::tests::worker_starts_without_visible_console",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if std::env::var_os(CHILD).is_some() {
        command.env(CHILD, "worker");
        command.stdout(Stdio::null()).stderr(Stdio::null());
        let mut worker = ossia_process::ProcessTree::spawn(&mut command).unwrap();
        loop {
            if let Some(status) = worker.try_wait().unwrap() {
                assert!(status.success());
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    } else {
        command.env(CHILD, "parent");
        command.creation_flags(DETACHED_PROCESS);
    }
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
}

#[test]
fn confirmation_reuses_original_model_after_selection_changes() {
    let home = tempfile::tempdir().unwrap();
    let preferences = UiPreferences {
        muscriptor_enabled: true,
        muscriptor_models: Some(vec![MuscriptorVariant::MediumFp16]),
        ..UiPreferences::default()
    };
    crate::preferences::save(home.path(), &preferences).unwrap();
    let input = b"original audio";
    let input_hash = ContentHash::of(input);
    let token = ContentHash::of(b"confirmed candidate");
    let root = home.path().join("imports/audio/muscriptor");
    let cache = cache_path(&root, &input_hash, MuscriptorVariant::SmallFp32, None);
    fs::create_dir_all(&cache).unwrap();
    let midi = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/inputs/midi-valid.mid"
    ));
    fs::write(cache.join("output.mid"), midi).unwrap();
    let old = std::time::SystemTime::now() - Duration::from_secs(3600);
    fs::File::options()
        .write(true)
        .open(cache.join("output.mid"))
        .unwrap()
        .set_modified(old)
        .unwrap();
    fs::write(cache.join("output.sha256"), ContentHash::of(midi).as_str()).unwrap();
    fs::write(cache.join(format!("confirmation-{token}")), b"").unwrap();
    let mut context = RunContext::new(Duration::from_secs(5));
    context.model_service = Some("muscriptor-small-fp32".into());
    context.model_service_config =
        Some(super::super::super::model_services::muscriptor_fingerprint(
            home.path(),
            MuscriptorVariant::SmallFp32,
        ));
    let (result, _, _, variant, _) =
        transcribe(home.path(), input, Some(&token), &context).unwrap();
    assert_eq!(result, midi);
    assert!(
        fs::metadata(cache.join("output.mid"))
            .unwrap()
            .modified()
            .unwrap()
            > old
    );
    assert_eq!(variant, MuscriptorVariant::SmallFp32);
    context.midi_notation = Some(ossia_types::MidiNotation {
        engine: ossia_types::MidiNotationEngine::Ossia,
        ..Default::default()
    });
    let (reused, reused_path, _, _, _) =
        transcribe(home.path(), input, Some(&token), &context).unwrap();
    assert_eq!(reused, midi);
    assert_eq!(reused_path, cache.join("output.mid"));
    let other_token = ContentHash::of(b"unknown candidate");
    assert_eq!(
        transcribe(home.path(), input, Some(&other_token), &context)
            .unwrap_err()
            .code,
        ErrorCode::Conflict
    );
}

#[test]
fn rejects_model_change_after_job_submission() {
    let home = tempfile::tempdir().unwrap();
    let preferences = UiPreferences {
        muscriptor_enabled: true,
        muscriptor_models: Some(vec![MuscriptorVariant::SmallFp32]),
        ..UiPreferences::default()
    };
    crate::preferences::save(home.path(), &preferences).unwrap();
    let mut context = RunContext::new(Duration::from_secs(5));
    context.model_service = Some("muscriptor-small-fp32".into());
    context.model_service_config =
        Some(super::super::super::model_services::muscriptor_fingerprint(
            home.path(),
            MuscriptorVariant::MediumInt4,
        ));
    assert_eq!(
        transcribe(home.path(), b"audio", None, &context)
            .unwrap_err()
            .code,
        ErrorCode::Conflict
    );
}

#[test]
fn legacy_small_confirmation_is_reused_after_model_migration() {
    let home = tempfile::tempdir().unwrap();
    let input = b"audio-small";
    let hash = ContentHash::of(input);
    let token = ContentHash::of(b"confirmation-small");
    let root = home.path().join("imports/audio/muscriptor");
    let legacy = legacy_variant_cache(&root, &hash, MuscriptorVariant::SmallFp32, None).unwrap();
    let current = cache_path(&root, &hash, MuscriptorVariant::SmallFp32, None);
    assert_ne!(legacy, current);
    fs::create_dir_all(&legacy).unwrap();
    let midi = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/inputs/midi-valid.mid"
    ));
    fs::write(legacy.join("output.mid"), midi).unwrap();
    fs::write(legacy.join("output.sha256"), ContentHash::of(midi).as_str()).unwrap();
    fs::write(legacy.join(format!("confirmation-{token}")), b"").unwrap();
    let prefs = UiPreferences {
        muscriptor_enabled: true,
        ..UiPreferences::default()
    };
    crate::preferences::save(home.path(), &prefs).unwrap();
    let mut context = RunContext::new(Duration::from_secs(5));
    context.model_service = Some("muscriptor-small-fp32".into());
    context.model_service_config =
        Some(super::super::super::model_services::muscriptor_fingerprint(
            home.path(),
            MuscriptorVariant::SmallFp32,
        ));
    let (result, path, _, _, cached_model) =
        transcribe(home.path(), input, Some(&token), &context).unwrap();
    assert_eq!(result, midi);
    assert_eq!(path, legacy.join("output.mid"));
    assert_eq!(
        cached_model.revision,
        "15dd43dd431b7b12c0fb2f771bb57dea0cc2d7fa"
    );
}

#[test]
fn medium_variants_do_not_share_cached_transcriptions() {
    let root = Path::new("/tmp/test-muscriptor-cache");
    let hash = ContentHash::of(b"audio");
    assert_ne!(
        cache_path(root, &hash, MuscriptorVariant::MediumFp16, None),
        cache_path(root, &hash, MuscriptorVariant::MediumFp8, None)
    );
}
