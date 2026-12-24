mod common;

use common::Fixture;
use ossia_backend::*;
use serde_json::json;
use std::{sync::atomic::Ordering, time::Duration};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn midi_notation_reaches_convert_and_import_jobs() {
    let f = Fixture::new(true).await;
    f.engine.notation_contexts.lock().unwrap().clear();
    let options = MidiNotation {
        engine: MidiNotationEngine::Ossia,
        ..Default::default()
    };
    let convert = ConvertArgs {
        musicxml_converter: None,
        midi_notation: Some(options.clone()),
        audio_options: None,
        model_service: None,
        path: "input.mid".into(),
        format: Some(InputFormat::Midi),
        verify_render: false,
        include_source: false,
        migrate_lilypond: false,
        wait_ms: Some(5000),
    };
    let job = f.runtime.convert(convert, common::SOURCE.to_vec()).unwrap();
    assert_eq!(job.state, JobState::Done);
    let import = ImportArgs {
        musicxml_converter: None,
        midi_notation: Some(options.clone()),
        audio_options: None,
        model_service: None,
        title: None,
        format: Some(InputFormat::Midi),
        path: "input.mid".into(),
        confirmation: None,
        author: None,
        expect: None,
        reference: None,
        wait_ms: Some(5000),
    };
    let job = f.runtime.import(import, common::SOURCE.to_vec()).unwrap();
    assert_eq!(job.state, JobState::Done);
    assert_eq!(
        &*f.engine.notation_contexts.lock().unwrap(),
        &[Some(options.clone()), Some(options)]
    );
    f.finish().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn long_conversion_survives_the_previous_ipc_deadline() {
    let f = Fixture::new(true).await;
    let path = f.root.path().join("candidate.ly");
    std::fs::write(&path, common::SOURCE).unwrap();
    let endpoint = ipc::endpoint(f.root.path()).unwrap();
    let listener = ipc::listen(&endpoint).unwrap();
    let server = tokio::spawn(ipc::serve(f.runtime.clone(), listener));
    f.engine.hold.store(true, Ordering::Release);
    let engine = f.engine.clone();
    let release = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(16)).await;
        engine.hold.store(false, Ordering::Release);
    });
    let job: Job = serde_json::from_value(
        ipc::call(
            endpoint.to_str().unwrap(),
            "convert",
            json!({"path": path, "includeSource": true, "waitMs": 20000}),
        )
        .await
        .unwrap(),
    )
    .unwrap();
    release.await.unwrap();
    assert_eq!(job.state, JobState::Done);
    assert_eq!(
        job.result.unwrap()["source"],
        std::str::from_utf8(common::SOURCE).unwrap()
    );
    assert_eq!(f.runtime.library.document_count().unwrap(), 1);
    f.finish().await;
    server.await.unwrap().unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn conversion_can_be_polled_and_cancelled_while_running_or_queued() {
    let f = Fixture::new(true).await;
    f.engine.hold.store(true, Ordering::Release);
    let args = ConvertArgs {
        musicxml_converter: None,
        midi_notation: None,
        audio_options: None,
        model_service: None,
        path: "input.ly".into(),
        format: Some(InputFormat::Ly),
        verify_render: true,
        include_source: true,
        migrate_lilypond: false,
        wait_ms: Some(20),
    };
    let first = f
        .runtime
        .convert(args.clone(), common::SOURCE.to_vec())
        .unwrap();
    assert!(matches!(first.state, JobState::Running | JobState::Queued));
    let second = f
        .runtime
        .convert(args.clone(), common::SOURCE.to_vec())
        .unwrap();
    let third = f.runtime.convert(args, common::SOURCE.to_vec()).unwrap();
    assert_eq!(third.state, JobState::Queued);
    assert_eq!(
        f.runtime.cancel(third.job_id).unwrap().state,
        JobState::Cancelled
    );
    f.runtime.cancel(first.job_id).unwrap();
    let first = f.runtime.wait_for_job(first.job_id, Some(5_000)).unwrap();
    assert_eq!(first.state, JobState::Cancelled);
    f.engine.hold.store(false, Ordering::Release);
    let second = f.runtime.wait_for_job(second.job_id, Some(5_000)).unwrap();
    assert_eq!(second.state, JobState::Done);
    assert_eq!(
        second.result.unwrap()["source"],
        std::str::from_utf8(common::SOURCE).unwrap()
    );
    f.finish().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn conversion_errors_are_recorded_on_the_job() {
    let f = Fixture::new(true).await;
    let job = f
        .runtime
        .convert(
            ConvertArgs {
                musicxml_converter: None,
                midi_notation: None,
                audio_options: None,
                model_service: None,
                path: "input.ly".into(),
                format: None,
                verify_render: false,
                include_source: true,
                migrate_lilypond: false,
                wait_ms: Some(5_000),
            },
            vec![0xff],
        )
        .unwrap();
    assert_eq!(job.state, JobState::Error);
    assert_eq!(job.error.unwrap().code, ErrorCode::InvalidEncoding);
    f.finish().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn queued_conversion_keeps_the_selected_service_configuration() {
    let f = Fixture::new(true).await;
    let mut settings = UiPreferences {
        ossia_omr_enabled: Some(true),
        ossia_omr_provider: OssiaOmrProvider::Custom,
        ossia_omr_url: Some("https://first.example".into()),
        ossia_omr_custom_token: Some("test-key".into()),
        ..UiPreferences::default()
    };
    preferences::save(f.root.path(), &settings).unwrap();
    let expected = ContentHash::of(
        &serde_json::to_vec(&(
            "custom",
            settings.ossia_omr_url.as_deref(),
            settings.ossia_omr_custom_token.as_deref(),
        ))
        .unwrap(),
    );
    f.engine.hold.store(true, Ordering::Release);
    let local = ConvertArgs {
        musicxml_converter: None,
        midi_notation: None,
        audio_options: None,
        model_service: None,
        path: "input.ly".into(),
        format: None,
        verify_render: true,
        include_source: false,
        migrate_lilypond: false,
        wait_ms: Some(20),
    };
    f.runtime
        .convert(local.clone(), common::SOURCE.to_vec())
        .unwrap();
    f.runtime.convert(local, common::SOURCE.to_vec()).unwrap();
    let queued = f
        .runtime
        .convert(
            ConvertArgs {
                musicxml_converter: None,
                midi_notation: None,
                audio_options: None,
                model_service: Some("custom".into()),
                path: "input.pdf".into(),
                format: None,
                verify_render: false,
                include_source: false,
                migrate_lilypond: false,
                wait_ms: None,
            },
            common::SOURCE.to_vec(),
        )
        .unwrap();
    assert_eq!(queued.state, JobState::Queued);
    settings.ossia_omr_url = Some("https://second.example".into());
    preferences::save(f.root.path(), &settings).unwrap();
    f.engine.hold.store(false, Ordering::Release);
    assert_eq!(
        f.runtime
            .wait_for_job(queued.job_id, Some(5_000))
            .unwrap()
            .state,
        JobState::Done
    );
    assert!(f
        .engine
        .model_contexts
        .lock()
        .unwrap()
        .contains(&(Some("custom".into()), Some(expected))));
    f.finish().await;
}

#[test]
fn unfinished_conversion_is_interrupted_on_restart() {
    let root = tempfile::tempdir().unwrap();
    let library = ossia_library::Library::open(root.path()).unwrap();
    let runtime = Runtime::new(
        library,
        std::sync::Arc::new(common::Engine::default()),
        String::new(),
    );
    let job = runtime
        .convert(
            ConvertArgs {
                musicxml_converter: None,
                midi_notation: None,
                audio_options: None,
                model_service: None,
                path: "input.ly".into(),
                format: None,
                verify_render: false,
                include_source: false,
                migrate_lilypond: false,
                wait_ms: None,
            },
            common::SOURCE.to_vec(),
        )
        .unwrap();
    assert_eq!(job.state, JobState::Queued);
    drop(runtime);
    let library = ossia_library::Library::open(root.path()).unwrap();
    assert_eq!(
        library.get_job(job.job_id).unwrap().state,
        JobState::Interrupted
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn migration_uses_the_engine_and_keeps_the_original_unpublished() {
    let f = Fixture::new(true).await;
    let args = ConvertArgs {
        musicxml_converter: None,
        midi_notation: None,
        audio_options: None,
        model_service: None,
        path: "old.ly".into(),
        format: Some(InputFormat::Ly),
        verify_render: false,
        include_source: true,
        wait_ms: Some(5_000),
        migrate_lilypond: true,
    };
    let report: ImportReport = serde_json::from_value(
        f.runtime
            .convert(args, b"old source".to_vec())
            .unwrap()
            .result
            .unwrap(),
    )
    .unwrap();
    assert_eq!(report.input_hash, ContentHash::of(b"old source"));
    assert!(report
        .source
        .unwrap()
        .contains(ossia_engine::LILYPOND_VERSION));
    assert_eq!(f.runtime.library.document_count().unwrap(), 1);
    let args = ConvertArgs {
        musicxml_converter: None,
        midi_notation: None,
        audio_options: None,
        model_service: None,
        path: "input.mid".into(),
        format: Some(InputFormat::Midi),
        verify_render: false,
        include_source: true,
        wait_ms: Some(5_000),
        migrate_lilypond: true,
    };
    assert_eq!(
        f.runtime.convert(args, vec![]).unwrap_err().code,
        ErrorCode::InvalidRequest
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn convert_render_preflight_keeps_the_candidate_source() {
    let f = Fixture::new(true).await;
    let args = ConvertArgs {
        musicxml_converter: None,
        midi_notation: None,
        audio_options: None,
        model_service: None,
        path: "input.ly".into(),
        format: Some(InputFormat::Ly),
        verify_render: true,
        include_source: true,
        wait_ms: Some(5_000),
        migrate_lilypond: false,
    };
    let report: ImportReport = serde_json::from_value(
        f.runtime
            .convert(args, b"BROKEN".to_vec())
            .unwrap()
            .result
            .unwrap(),
    )
    .unwrap();
    assert_eq!(report.status, ImportStatus::Refused);
    assert_eq!(report.source.as_deref(), Some("BROKEN"));
    assert!(report
        .blocking
        .iter()
        .any(|reason| reason.starts_with("render: ")));

    let report: ImportReport = serde_json::from_value(
        f.runtime
            .convert(
                ConvertArgs {
                    musicxml_converter: None,
                    midi_notation: None,
                    audio_options: None,
                    model_service: None,
                    path: "input.ly".into(),
                    format: Some(InputFormat::Ly),
                    verify_render: false,
                    include_source: true,
                    wait_ms: Some(5_000),
                    migrate_lilypond: false,
                },
                b"BROKEN".to_vec(),
            )
            .unwrap()
            .result
            .unwrap(),
    )
    .unwrap();
    assert_eq!(report.status, ImportStatus::Clean);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn convert_omits_source_unless_requested() {
    let f = Fixture::new(true).await;
    *f.engine.omr_source.lock().unwrap() = Some("/tmp/omr.musicxml".into());
    let report: ImportReport = serde_json::from_value(
        f.runtime
            .convert(
                ConvertArgs {
                    musicxml_converter: None,
                    midi_notation: None,
                    audio_options: None,
                    model_service: None,
                    path: "input.ly".into(),
                    format: Some(InputFormat::Ly),
                    verify_render: false,
                    include_source: false,
                    wait_ms: Some(5_000),
                    migrate_lilypond: false,
                },
                b"BROKEN".to_vec(),
            )
            .unwrap()
            .result
            .unwrap(),
    )
    .unwrap();
    assert_eq!(report.status, ImportStatus::Clean);
    assert!(report.source.is_none());
    assert_eq!(report.source_hash, Some(ContentHash::of(b"BROKEN")));
    assert_eq!(report.omr_source.as_deref(), Some("/tmp/omr.musicxml"));
}
