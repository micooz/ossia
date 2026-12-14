mod common;
use common::{Fixture, SOURCE};
use ossia_backend::*;
use serde_json::json;
use std::fs;

#[tokio::test]
async fn skill_catalog_filters_enabled_disabled_and_unadded() {
    let f = Fixture::new(false).await;
    let list = |args| ipc::dispatch(&f.runtime, "skills_list", args).unwrap();
    let contains = |items: &serde_json::Value, id: &str| {
        items
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["id"] == id)
    };
    assert!(!contains(&list(json!({})), "create-score"));
    assert!(contains(
        &list(json!({"filter":"disabled"})),
        "create-score"
    ));
    ipc::dispatch(
        &f.runtime,
        "skills_change",
        json!({"action":"add", "id":"create-score"}),
    )
    .unwrap();
    let custom = ipc::dispatch(
        &f.runtime,
        "skills_change",
        json!({"action":"create", "title":"Test", "description":"Test skill", "body":"Test"}),
    )
    .unwrap();
    let id = custom["skill"]["id"].as_str().unwrap();
    assert!(contains(&list(json!({})), "create-score"));
    assert_eq!(list(json!({})), list(json!({"filter":"enabled"})));
    ipc::dispatch(
        &f.runtime,
        "skills_change",
        json!({"action":"set-enabled", "id":id, "enabled":false}),
    )
    .unwrap();
    assert!(!contains(&list(json!({})), id));
    assert!(contains(&list(json!({"filter":"disabled"})), id));
    let all = list(json!({"filter":"all"}));
    assert!(contains(&all, "create-score") && contains(&all, id));
    assert!(ipc::dispatch(&f.runtime, "skills_list", json!({"filter":"invalid"})).is_err());
    f.finish().await;
}

#[tokio::test]
async fn skill_operations_share_state_across_ipc_and_desktop() {
    let f = Fixture::new(false).await;
    let home = f.runtime.library.home();
    let catalog = ipc::dispatch(&f.runtime, "skills_list", json!({"filter":"all"})).unwrap();
    assert!(catalog
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["id"] == "create-score"));
    let created = ipc::dispatch(
        &f.runtime,
        "skills_change",
        json!({"action":"create", "title":"和声助手", "description":"分析和声", "body":"执行分析"}),
    )
    .unwrap();
    let id = created["skill"]["id"].as_str().unwrap();
    let read = ipc::dispatch(&f.runtime, "skills_read", json!({"id":id})).unwrap();
    assert_eq!(
        skills::state(home).unwrap().custom[0].title.as_deref(),
        Some("和声助手")
    );
    ipc::dispatch(&f.runtime, "skills_change", json!({"action":"update", "id":id, "expectedContentHash":read["contentHash"], "body":"新的步骤"})).unwrap();
    let stale = ipc::dispatch(
        &f.runtime,
        "skills_change",
        json!({"action":"delete", "id":id, "expectedContentHash":read["contentHash"]}),
    )
    .unwrap_err();
    assert_eq!(stale.code, ErrorCode::Conflict);
    assert!(skills::state(home).unwrap().custom[0]
        .content
        .contains("新的步骤"));
    f.finish().await;
}

#[tokio::test]
async fn status_includes_the_desktop_update_check() {
    let f = Fixture::new(false).await;
    let home = f.runtime.library.home();
    assert!(ipc::dispatch(&f.runtime, "status", json!({})).unwrap()["update"].is_null());
    ossia_backend::update_status::write(
        home,
        &UpdateSnapshot {
            state: UpdateState::Found,
            is_debug_build: false,
            current: "1.0.0".into(),
            latest: Some("1.1.0".into()),
            source: UpdateSource::Ossia,
            channel: UpdateChannel::Stable,
            error: None,
            done: None,
            total: None,
            notes: None,
            staged: false,
        },
    )
    .unwrap();
    let status = ipc::dispatch(&f.runtime, "status", json!({})).unwrap();
    assert_eq!(status["update"]["state"], "found");
    assert_eq!(status["update"]["latest"], "1.1.0");
    assert_eq!(status["update"]["stale"], false);
}

#[tokio::test]
async fn compact_status_and_context_exclude_history_and_render_duplication() {
    let f = Fixture::new(false).await;
    let before = ipc::dispatch(&f.runtime, "status", json!({})).unwrap();
    for _ in 0..50 {
        let job = f
            .runtime
            .library
            .create_job("synthetic", None, None)
            .unwrap();
        f.runtime
            .library
            .transition_job(
                job.job_id,
                JobState::Queued,
                JobState::Error,
                "finished",
                None,
                Some(AppError::invalid("old failure")),
            )
            .unwrap();
    }
    let after = ipc::dispatch(&f.runtime, "status", json!({})).unwrap();
    assert_eq!(before, after);
    assert_eq!(after["documentCount"], 1);
    assert_eq!(after["jobs"].as_array().unwrap().len(), 0);
    assert!(after["documentation"]["available"].is_boolean());
    let compact = ipc::dispatch(
        &f.runtime,
        "context",
        json!({"documentId":f.doc.document_id}),
    )
    .unwrap();
    assert!(compact["document"].get("lastSuccessfulRender").is_none());
    assert!(compact["document"].get("sourcePath").is_none());
    assert_eq!(compact["document"]["sourceBytes"], json!(SOURCE.len()));
    assert!(compact["render"].get("manifest").is_none());
    assert!(compact["document"]["lastCheck"]["music"]["performedNotes"].is_number());
    assert!(compact["document"]["lastCheck"]["music"]
        .get("performance")
        .is_none());
    ipc::dispatch(&f.runtime, "status", json!({"detail":"full"})).unwrap_err();
    f.finish().await;
}

#[tokio::test]
async fn guide_dispatch_returns_the_materialized_path() {
    let f = Fixture::new(false).await;
    let guide = ipc::dispatch(&f.runtime, "guide", json!({})).unwrap();
    let path = f.runtime.library.home().join("docs/guide.md");
    assert_eq!(guide["path"], json!(path_text(&path)));
    assert!(!guide["path"].as_str().unwrap().contains(r"\\?\"));
    assert_eq!(guide["bytes"], json!(GUIDE.len()));
    assert_eq!(std::fs::read_to_string(path).unwrap(), GUIDE);
}

#[tokio::test]
async fn doctor_reports_a_normalized_data_root() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("library");
    fs::create_dir(&home).unwrap();
    let home = home.canonicalize().unwrap();
    let config = server::Config {
        home: home.clone(),
        port: 0,
        engine_root: root.path().join("missing-engine"),
        docs_root: root.path().join("missing-docs"),
        static_dir: None,
        dev_origin: None,
        listen: None,
        public_url: None,
    };

    let report = server::doctor(&config).await.unwrap();

    assert_eq!(report.home, path_text(&home));
    assert!(!report.home.contains(r"\\?\"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn convert_returns_a_retrievable_job_without_publishing() {
    let f = Fixture::new(true).await;
    let path = f.root.path().join("candidate.ly");
    fs::write(&path, SOURCE).unwrap();
    let submitted = ipc::dispatch(
        &f.runtime,
        "convert",
        json!({"path": path.to_string_lossy(), "includeSource": true, "waitMs": 0}),
    )
    .unwrap();
    let job: Job = serde_json::from_value(submitted).unwrap();
    let completed = f.runtime.wait_for_job(job.job_id, Some(30_000)).unwrap();
    assert_eq!(completed.state, JobState::Done);
    let report: ImportReport = serde_json::from_value(completed.result.unwrap()).unwrap();
    assert_eq!(
        report.source.as_deref(),
        Some(std::str::from_utf8(SOURCE).unwrap())
    );
    assert_eq!(f.runtime.library.document_count().unwrap(), 1);
    f.finish().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn convert_inspects_a_candidate_without_publishing_a_document() {
    let f = Fixture::new(true).await;
    let path = f.root.path().join("candidate.ly");
    fs::write(&path, SOURCE).unwrap();
    let report: ImportReport = serde_json::from_value(
        ipc::dispatch(
            &f.runtime,
            "convert",
            json!({"path": path.to_string_lossy(), "includeSource": true, "waitMs": 5000}),
        )
        .unwrap()["result"]
            .clone(),
    )
    .unwrap();
    assert_eq!(report.status, ImportStatus::Clean);
    assert_eq!(
        report.source.as_deref(),
        Some(std::str::from_utf8(SOURCE).unwrap())
    );
    assert_eq!(report.source_hash, Some(ContentHash::of(SOURCE)));
    let list = ipc::dispatch(&f.runtime, "list", json!({})).unwrap();
    assert_eq!(list["total"], 1);
    assert_eq!(
        ipc::dispatch(
            &f.runtime,
            "convert",
            json!({"path": "relative.ly", "format": "ly"}),
        )
        .unwrap_err()
        .code,
        ErrorCode::InvalidRequest
    );
    f.finish().await;
}
#[tokio::test]
async fn analysis_pages_are_bounded_and_legacy_evidence_is_explicit() {
    let f = Fixture::new(false).await;
    let source = f.doc.last_check.as_ref().unwrap().job_id;
    let mut result = f.runtime.library.get_job(source).unwrap().result.unwrap();
    result["render"]["diagnostics"] = json!((0..30).map(|n| json!({"severity":"warning", "message":format!("{n}: {}", "谱".repeat(1000)), "rawPosition":null, "position":null})).collect::<Vec<_>>());
    let job = f
        .runtime
        .library
        .create_job(
            "check",
            Some(f.doc.document_id),
            Some(
                &f.runtime
                    .library
                    .source_snapshot(f.doc.document_id)
                    .unwrap(),
            ),
        )
        .unwrap();
    f.runtime
        .library
        .transition_job(
            job.job_id,
            JobState::Queued,
            JobState::Running,
            "execute",
            None,
            None,
        )
        .unwrap();
    f.runtime
        .library
        .transition_job(
            job.job_id,
            JobState::Running,
            JobState::Done,
            "finished",
            Some(result),
            None,
        )
        .unwrap();
    let args = |job_id, section, offset, limit, measure_range| JobArgs {
        detail: DetailLevel::Summary,
        job_id,
        action: JobAction::Get,
        wait_ms: None,
        section: Some(section),
        offset,
        limit,
        measure_range,
        voice: None,
        track: None,
        channel: None,
    };
    let page = f
        .runtime
        .analysis(&args(
            source,
            AnalysisSection::Performance,
            0,
            Some(1),
            None,
        ))
        .unwrap();
    assert_eq!(page.items.len(), 1);
    assert!(page.total >= 1);
    let diagnostics = f
        .runtime
        .analysis(&args(
            source,
            AnalysisSection::Diagnostics,
            0,
            Some(1),
            None,
        ))
        .unwrap();
    assert!(diagnostics.items.len() <= 1);
    let mut offset = 0;
    loop {
        let page = f
            .runtime
            .job_outcome(args(
                job.job_id,
                AnalysisSection::Diagnostics,
                offset,
                Some(64),
                None,
            ))
            .unwrap()
            .analysis
            .unwrap();
        assert_eq!(page.total, 30);
        assert!(!page.items.is_empty());
        assert_eq!(page.items[0]["truncated"], true);
        match page.next_offset {
            Some(next) => {
                assert!(next > offset);
                offset = next;
            }
            None => {
                assert_eq!(offset + page.items.len(), 30);
                break;
            }
        }
    }
    assert!(f
        .runtime
        .analysis(&args(
            source,
            AnalysisSection::Diagnostics,
            0,
            Some(1),
            Some(MeasureRange { start: 1, end: 1 })
        ))
        .is_err());
    let filtered = f
        .runtime
        .analysis(&args(
            source,
            AnalysisSection::Source,
            0,
            Some(10),
            Some(MeasureRange { start: 2, end: 2 }),
        ))
        .unwrap();
    assert_eq!(filtered.total, 1);
    assert_eq!(filtered.items[0]["measure"], json!(2));
    assert!(f
        .runtime
        .analysis(&args(
            source,
            AnalysisSection::Performance,
            0,
            Some(513),
            None
        ))
        .is_err());
    let legacy = f
        .runtime
        .library
        .create_job(
            "check",
            Some(f.doc.document_id),
            Some(
                &f.runtime
                    .library
                    .source_snapshot(f.doc.document_id)
                    .unwrap(),
            ),
        )
        .unwrap();
    f.runtime
        .library
        .transition_job(
            legacy.job_id,
            JobState::Queued,
            JobState::Running,
            "execute",
            None,
            None,
        )
        .unwrap();
    f.runtime
        .library
        .transition_job(
            legacy.job_id,
            JobState::Running,
            JobState::Done,
            "finished",
            Some(json!({"pages":[]})),
            None,
        )
        .unwrap();
    assert_eq!(
        f.runtime
            .analysis(&args(legacy.job_id, AnalysisSection::Source, 0, None, None))
            .unwrap_err()
            .code,
        ErrorCode::UnsupportedSource
    );
    f.finish().await;
}

#[tokio::test]
async fn evidence_envelopes_never_embed_full_music_reports() {
    let f = Fixture::new(false).await;
    let source_job = f.doc.last_check.as_ref().unwrap().job_id;
    let outcome = f
        .runtime
        .evidence(EvidenceArgs {
            source: EvidenceSource::Job { job_id: source_job },
            section: EvidenceSection::Source,
            offset: 0,
            limit: Some(1),
            measure_range: Some(MeasureRange { start: 1, end: 1 }),
            voice: None,
            track: None,
            channel: None,
            wait_ms: Some(0),
        })
        .unwrap();
    assert_eq!(outcome.job.as_ref().unwrap().result, Some(json!(null)));
    assert_eq!(outcome.page.as_ref().unwrap().items.len(), 1);
    assert!(serde_json::to_vec(&outcome).unwrap().len() < 8 * 1024);
    f.finish().await;
}

#[tokio::test]
async fn list_history_and_job_sections_are_compact_and_paged() {
    let f = Fixture::new(false).await;
    let page = f
        .runtime
        .agent_list(ListArgs {
            limit: Some(1),
            offset: 0,
        })
        .unwrap();
    assert_eq!(page.items.len(), 1);
    assert_eq!(page.total, 1);
    assert_eq!(page.next_offset, None);
    assert_eq!(
        page.items[0].url.as_deref(),
        Some(
            format!(
                "{}/scores?documentId={}",
                f.runtime.info().web_base_url,
                f.doc.document_id
            )
            .as_str()
        )
    );
    let item = serde_json::to_value(&page.items[0]).unwrap();
    assert!(item.get("lastCheck").is_none());
    assert!(item.get("lastSuccessfulRender").is_none());
    assert_eq!(
        f.runtime
            .agent_list(ListArgs {
                limit: Some(0),
                offset: 0,
            })
            .unwrap_err()
            .code,
        ErrorCode::InvalidRequest
    );
    let history = f
        .runtime
        .agent_history(HistoryArgs {
            document_id: f.doc.document_id,
            limit: Some(1),
            offset: 0,
        })
        .unwrap();
    assert_eq!(history.items.len(), 1);
    assert_eq!(history.total, 1);
    assert_eq!(history.next_offset, None);

    let source_job = f.doc.last_check.as_ref().unwrap().job_id;
    let outcome = f
        .runtime
        .job_outcome(JobArgs {
            detail: DetailLevel::Summary,
            job_id: source_job,
            action: JobAction::Get,
            wait_ms: None,
            section: Some(AnalysisSection::Performance),
            offset: 0,
            limit: Some(1),
            measure_range: None,
            voice: None,
            track: None,
            channel: None,
        })
        .unwrap();
    assert!(outcome.job.result.is_none());
    assert!(outcome.analysis.is_some());
    assert_eq!(
        f.runtime
            .job_outcome(JobArgs {
                detail: DetailLevel::Full,
                job_id: source_job,
                action: JobAction::Get,
                wait_ms: None,
                section: Some(AnalysisSection::Performance),
                offset: 0,
                limit: None,
                measure_range: None,
                voice: None,
                track: None,
                channel: None,
            })
            .unwrap_err()
            .code,
        ErrorCode::InvalidRequest
    );
    f.finish().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn list_defaults_to_twenty_items() {
    let f = Fixture::new(true).await;
    for index in 0..20 {
        let job = f
            .runtime
            .import(
                ImportArgs {
                    musicxml_converter: None,
                    midi_notation: None,
                    audio_options: None,
                    model_service: None,
                    title: Some(format!("extra-{index}")),
                    format: Some(InputFormat::Ly),
                    path: format!("extra-{index}.ly"),
                    confirmation: None,
                    author: None,
                    expect: None,
                    reference: None,
                    wait_ms: Some(30_000),
                },
                SOURCE.to_vec(),
            )
            .unwrap();
        assert_eq!(job.state, JobState::Done);
    }

    let page = f
        .runtime
        .agent_list(ListArgs {
            limit: None,
            offset: 0,
        })
        .unwrap();
    assert_eq!(page.items.len(), 20);
    assert_eq!(page.total, 21);
    assert_eq!(page.next_offset, Some(20));

    let all = f
        .runtime
        .agent_list(ListArgs {
            limit: Some(200),
            offset: 0,
        })
        .unwrap();
    assert_eq!(all.items.len(), 21);
    assert_eq!(all.next_offset, None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn import_infers_path_metadata_and_can_wait_for_completion() {
    let f = Fixture::new(true).await;
    let work = tempfile::tempdir().unwrap();
    let input = work.path().join("Inferred scale.ly");
    std::fs::write(&input, SOURCE).unwrap();
    let job = f
        .runtime
        .import(
            ImportArgs {
                musicxml_converter: None,
                midi_notation: None,
                audio_options: None,
                model_service: None,
                title: None,
                format: None,
                path: input.to_string_lossy().into_owned(),
                confirmation: None,
                author: None,
                expect: None,
                reference: None,
                wait_ms: Some(5_000),
            },
            SOURCE.to_vec(),
        )
        .unwrap();
    assert_eq!(job.state, JobState::Done);
    let outcome: ImportOutcome = serde_json::from_value(job.result.unwrap()).unwrap();
    let document = outcome.document.unwrap();
    assert_eq!(document.title, "Inferred scale");
    let versions = f.runtime.library.history(document.document_id).unwrap();
    assert_eq!(versions[0].author, DEFAULT_AUTHOR);
    f.finish().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn convert_and_import_share_the_playback_confirmation() {
    let f = Fixture::new(true).await;
    f.engine
        .midi
        .store(false, std::sync::atomic::Ordering::Release);
    let path = f.root.path().join("unplayable.ly");
    fs::write(&path, SOURCE).unwrap();
    let report: ImportReport = serde_json::from_value(
        ipc::dispatch(
            &f.runtime,
            "convert",
            json!({"path": path.to_string_lossy(), "waitMs": 5000}),
        )
        .unwrap()["result"]
            .clone(),
    )
    .unwrap();
    assert_eq!(report.status, ImportStatus::NeedsConfirmation);
    assert!(report.playback_error.is_some());
    let args = ImportArgs {
        musicxml_converter: None,
        midi_notation: None,
        audio_options: None,
        model_service: None,
        title: None,
        format: None,
        path: path.to_string_lossy().into_owned(),
        confirmation: report.confirmation,
        author: None,
        expect: None,
        reference: None,
        wait_ms: Some(5_000),
    };
    let job = f.runtime.import(args, SOURCE.to_vec()).unwrap();
    assert_eq!(
        job.state,
        JobState::Done,
        "import job failed: {:?}",
        job.error
    );
    let outcome: ImportOutcome = serde_json::from_value(job.result.unwrap()).unwrap();
    assert!(outcome.report.confirmed);
    assert!(outcome.document.is_some());
    f.finish().await;
}

#[tokio::test]
async fn stale_source_errors_carry_recovery_context() {
    let f = Fixture::new(false).await;
    let error = f
        .runtime
        .edit(EditArgs {
            action: EditAction::Begin,
            target_measures: None,
            document_id: f.doc.document_id,
            base_version_id: f.doc.head_version_id,
            expected_source_hash: ContentHash::of(b"stale"),
            edit_id: None,
            adopt_workspace: false,
            author: "test".into(),
        })
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::Conflict);
    let detail = error.detail.unwrap();
    assert_eq!(detail["currentSourceHash"], json!(f.doc.source_hash));
    assert_eq!(detail["headVersionId"], json!(f.doc.head_version_id));
    f.finish().await;
}

#[tokio::test]
async fn documentation_status_checks_configured_resources() {
    let f = Fixture::new(false).await;
    let docs = tempfile::tempdir().unwrap();
    f.runtime.initialize_documentation(docs.path());
    let first = f.runtime.documentation_status();
    assert!(!first.available);
    assert_ne!(
        first.error.as_ref().unwrap().message,
        "offline documentation is not configured"
    );
    let second = f.runtime.documentation_status();
    assert_eq!(first.error.unwrap().code, second.error.unwrap().code);
    f.finish().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ipc_import_returns_a_bounded_agent_summary() {
    let f = Fixture::new(true).await;
    let work = tempfile::tempdir().unwrap();
    let input = work.path().join("summary.ly");
    let source = format!(
        "\\version \"2.26.0\"\n\\score {{ \\new Staff {{ {} }} \\layout {{}} }}\n",
        "c'4 ".repeat(100)
    );
    std::fs::write(&input, &source).unwrap();
    let job = ipc::dispatch(&f.runtime, "import", json!({"path":input,"waitMs":5_000})).unwrap();
    assert_eq!(job["state"], "done");
    let result = &job["result"];
    assert!(result["report"].get("source").is_none());
    assert!(result["document"]["lastCheck"].is_null());
    assert!(result["document"]["lastSuccessfulRender"].is_null());
    assert!(result["job"]["result"].is_null());
    assert!(result["music"]["source"].get("events").is_none());
    assert_eq!(result["music"]["source"]["eventsTotal"], 100);
    assert!(result["verification"].is_object());
    f.finish().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn layout_reports_page_structure_from_a_completed_job() {
    let f = Fixture::new(true).await;
    let job = f
        .runtime
        .import(
            ImportArgs {
                musicxml_converter: None,
                midi_notation: None,
                audio_options: None,
                model_service: None,
                title: Some("layout".into()),
                format: Some(InputFormat::Ly),
                path: String::new(),
                confirmation: None,
                author: Some("test".into()),
                expect: None,
                reference: None,
                wait_ms: Some(5_000),
            },
            SOURCE.to_vec(),
        )
        .unwrap();
    assert_eq!(job.state, JobState::Done);
    let layout = f
        .runtime
        .layout(LayoutArgs {
            job_id: job.job_id,
            offset: 0,
            limit: None,
        })
        .unwrap();
    assert_eq!(layout.page_count, 1);
    assert_eq!(layout.system_count, 0);
    assert_eq!(layout.staff_count, 0);
    assert_eq!(layout.offset, 0);
    assert_eq!(layout.next_offset, None);
    let empty = f
        .runtime
        .layout(LayoutArgs {
            job_id: job.job_id,
            offset: 1,
            limit: Some(1),
        })
        .unwrap();
    assert_eq!(empty.page_count, 1);
    assert!(empty.pages.is_empty());
    assert_eq!(empty.next_offset, None);
    assert!(f
        .runtime
        .layout(LayoutArgs {
            job_id: job.job_id,
            offset: 2,
            limit: Some(1)
        })
        .is_err());
    assert!(f
        .runtime
        .layout(LayoutArgs {
            job_id: job.job_id,
            offset: 0,
            limit: Some(0)
        })
        .is_err());
    assert_eq!(layout.source_hash, ContentHash::of(SOURCE));
    assert!(!matches!(
        layout.pages[0].capability,
        LocationCapability::Measure
    ));
    f.finish().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn model_service_is_required_and_playback_confirmation_is_bound_to_it() {
    let f = Fixture::new(true).await;
    f.engine
        .midi
        .store(false, std::sync::atomic::Ordering::Release);
    let preferences = UiPreferences {
        audiveris_enabled: true,
        ossia_omr_enabled: Some(true),
        ossia_omr_provider: OssiaOmrProvider::Ossia,
        ossia_omr_token: Some("test-token".into()),
        ..UiPreferences::default()
    };
    preferences::save(f.root.path(), &preferences).unwrap();
    let path = f.root.path().join("score.pdf");
    fs::write(&path, SOURCE).unwrap();
    let input = path.to_string_lossy();
    let error = ipc::dispatch(&f.runtime, "convert", json!({"path":input})).unwrap_err();
    assert_eq!(error.detail.unwrap()["reason"], "model-service-required");
    let report: ImportReport = serde_json::from_value(
        ipc::dispatch(
            &f.runtime,
            "convert",
            json!({"path":input,"modelService":"audiveris", "waitMs":5000}),
        )
        .unwrap()["result"]
            .clone(),
    )
    .unwrap();
    assert_eq!(report.status, ImportStatus::NeedsConfirmation);
    let args = ImportArgs {
        musicxml_converter: None,
        midi_notation: None,
        audio_options: None,
        model_service: Some("ossia".into()),
        title: None,
        format: None,
        path: input.into_owned(),
        confirmation: report.confirmation,
        author: None,
        expect: None,
        reference: None,
        wait_ms: Some(5_000),
    };
    let job = f.runtime.import(args, SOURCE.to_vec()).unwrap();
    assert_eq!(job.state, JobState::Error);
    assert_eq!(job.error.unwrap().code, ErrorCode::Conflict);
    f.finish().await;
}

#[tokio::test]
async fn utils_resize_image_via_ipc() {
    let f = Fixture::new(false).await;
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("original.png");
    let output = dir.path().join("enlarged.png");
    image::RgbImage::from_pixel(12, 10, image::Rgb([40, 70, 90]))
        .save(&input)
        .unwrap();
    let args = json!({"action":"resize-image", "path":input, "outputPath":output, "scale":2.0});
    let outcome = ipc::dispatch(&f.runtime, "utils", args.clone()).unwrap();
    assert_eq!(outcome["width"], 24);
    assert_eq!(outcome["height"], 20);
    assert!(output.exists());
    assert!(ipc::dispatch(&f.runtime, "utils", args).is_err());
    f.finish().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn utils_enhance_image_requires_enabled_model_and_rejects_corrupt_weights() {
    if !audio_models::supported() {
        return;
    }
    let f = Fixture::new(true).await;
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("original.png");
    let output = dir.path().join("enhanced.png");
    image::RgbImage::from_pixel(13, 11, image::Rgb([40, 70, 90]))
        .save(&input)
        .unwrap();
    let args = json!({"action":"enhance-image", "path":input, "outputPath":output, "model":"fp32"});
    assert!(ipc::dispatch(&f.runtime, "utils", args.clone()).is_err());

    let home = f.runtime.library.home();
    let mut preferences = preferences::load(home).unwrap();
    preferences.realesrgan_enabled = true;
    preferences.realesrgan_models = vec![RealEsrganVariant::Fp32];
    preferences::save(home, &preferences).unwrap();
    let ready_services = ipc::dispatch(&f.runtime, "model_services", json!({})).unwrap();
    assert!(ready_services
        .as_array()
        .unwrap()
        .iter()
        .all(|service| service["id"] != "realesrgan-x2-fp32"));
    let services = ipc::dispatch(
        &f.runtime,
        "model_services",
        json!({"id":"realesrgan-x2-fp32"}),
    )
    .unwrap();
    let model_service = services
        .as_array()
        .unwrap()
        .iter()
        .find(|service| service["id"] == "realesrgan-x2-fp32")
        .unwrap();
    assert_eq!(model_service["capabilities"][0]["id"], "image_enhancement");
    assert_eq!(model_service["ready"], false);
    let model = realesrgan::model_path(home, RealEsrganVariant::Fp32);
    fs::create_dir_all(model.parent().unwrap()).unwrap();
    fs::File::create(model)
        .unwrap()
        .set_len(realesrgan::file(RealEsrganVariant::Fp32).1)
        .unwrap();
    let submitted = ipc::dispatch(&f.runtime, "utils", args).unwrap();
    let id = serde_json::from_value(submitted["jobId"].clone()).unwrap();
    let job = f.runtime.wait_for_job(id, Some(30_000)).unwrap();
    assert_eq!(job.state, JobState::Error);
    assert!(job.error.unwrap().message.contains("checksum"));
    assert!(!output.exists());
    f.finish().await;
}
