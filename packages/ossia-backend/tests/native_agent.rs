use ossia_backend::*;
use rmcp::{
    model::{CallToolRequestParams, ClientConfig},
    service::{RoleClient, RunningService},
    transport::TokioChildProcess,
    ServiceExt,
};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
type Client = RunningService<RoleClient, ClientConfig>;
fn command(bin: &Path, home: &Path, engine: &Path, docs: &Path) -> tokio::process::Command {
    let mut c = tokio::process::Command::new(bin);
    c.arg("--home")
        .arg(home)
        .args(["--port", "0", "--engine-root"])
        .arg(engine)
        .arg("--docs-root")
        .arg(docs);
    c
}
async fn cli(
    bin: &Path,
    home: &Path,
    engine: &Path,
    docs: &Path,
    name: &str,
    args: Value,
) -> Value {
    let mut c = command(bin, home, engine, docs);
    c.arg(name);
    if !args.is_null() {
        c.arg(args.to_string());
    }
    let output = c.output().await.unwrap();
    assert!(
        output.status.success(),
        "{name} {args}: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}
async fn call(client: &Client, name: &str, args: Value) -> Value {
    let result = client
        .call_tool(
            CallToolRequestParams::new(name.to_string())
                .with_arguments(args.as_object().cloned().unwrap_or_default()),
        )
        .await
        .unwrap();
    assert_ne!(result.is_error, Some(true), "{name}: {:?}", result.content);
    serde_json::from_str(&result.content[0].as_text().unwrap().text).unwrap()
}
async fn wait(client: &Client, initial: Value) -> Job {
    let mut job: Job = serde_json::from_value(initial).unwrap();
    let start = Instant::now();
    while matches!(job.state, JobState::Queued | JobState::Running) {
        assert!(start.elapsed() < Duration::from_secs(60));
        tokio::time::sleep(Duration::from_millis(30)).await;
        let outcome: JobOutcome = serde_json::from_value(
            call(
                client,
                "ossia_job",
                json!({"jobId":job.job_id,"action":"get","detail":"full"}),
            )
            .await,
        )
        .unwrap();
        job = outcome.job;
    }
    assert_eq!(job.state, JobState::Done, "{job:?}");
    let full: JobOutcome = serde_json::from_value(
        call(
            client,
            "ossia_job",
            json!({"jobId":job.job_id,"action":"get","detail":"full"}),
        )
        .await,
    )
    .unwrap();
    full.job
}
struct Stop(String);
impl Drop for Stop {
    fn drop(&mut self) {
        let endpoint = self.0.clone();
        let _ = std::thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new().unwrap();
            let _ = rt.block_on(ipc::call(&endpoint, "stop", json!({})));
        })
        .join();
    }
}

fn prepare_copisteria(home: &Path, models: &Path) {
    std::fs::create_dir_all(copisteria::model_dir(home)).unwrap();
    for (name, _, _) in copisteria::FILES {
        let destination = copisteria::model_dir(home).join(name);
        if std::fs::hard_link(models.join(name), &destination).is_err() {
            std::fs::copy(models.join(name), destination).unwrap();
        }
    }
    let preferences = UiPreferences {
        copisteria_enabled: true,
        ..UiPreferences::default()
    };
    preferences::save(home, &preferences).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires desktop executable, locked engine, pinned Copisteria models and score fixture"]
async fn copisteria_imports_a_score_in_an_isolated_home() {
    let bin = PathBuf::from(std::env::var_os("OSSIA_TEST_EXECUTABLE").unwrap());
    let engine = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").unwrap());
    let image = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_INK_PNG").unwrap());
    let work = tempfile::tempdir().unwrap();
    let home = work.path().join("home");
    prepare_copisteria(&home, &models);
    let initial = cli(
        &bin,
        &home,
        &engine,
        work.path(),
        "import",
        json!({
            "path": image, "modelService": "copisteria", "title": "OMR test", "waitMs": 30000
        }),
    )
    .await;
    let discovery = ipc::connect(&home.canonicalize().unwrap()).await.unwrap();
    let _stop = Stop(discovery.endpoint);
    let mut job: Job = serde_json::from_value(initial).unwrap();
    let start = Instant::now();
    while matches!(job.state, JobState::Queued | JobState::Running) {
        assert!(start.elapsed() < Duration::from_secs(120));
        let outcome = cli(
            &bin,
            &home,
            &engine,
            work.path(),
            "job",
            json!({
                "jobId": job.job_id, "action": "get", "detail": "full", "waitMs": 30000
            }),
        )
        .await;
        job = serde_json::from_value::<JobOutcome>(outcome).unwrap().job;
    }
    assert_eq!(job.state, JobState::Done, "{job:?}");
    let result = job.result.unwrap();
    assert_eq!(result["report"]["status"], "clean");
    assert_eq!(result["report"]["modelService"], "copisteria");
    assert_eq!(result["music"]["performance"]["notesTotal"], 70);
    assert!(result["document"]["documentId"].is_string());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires desktop executable, locked engine, pinned Copisteria models and two-page PDF"]
async fn copisteria_job_cancellation_does_not_commit_partial_output() {
    let bin = PathBuf::from(std::env::var_os("OSSIA_TEST_EXECUTABLE").unwrap());
    let engine = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").unwrap());
    let pdf = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_INK_PDF").unwrap());
    let work = tempfile::tempdir().unwrap();
    let home = work.path().join("home");
    prepare_copisteria(&home, &models);
    let initial = cli(
        &bin,
        &home,
        &engine,
        work.path(),
        "convert",
        json!({
            "path": pdf, "modelService": "copisteria", "waitMs": 0
        }),
    )
    .await;
    let discovery = ipc::connect(&home.canonicalize().unwrap()).await.unwrap();
    let _stop = Stop(discovery.endpoint);
    let job: Job = serde_json::from_value(initial).unwrap();
    let start = Instant::now();
    let job_root = home.join("omr/jobs");
    while !job_root.is_dir() || std::fs::read_dir(&job_root).unwrap().next().is_none() {
        assert!(start.elapsed() < Duration::from_secs(30));
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    cli(
        &bin,
        &home,
        &engine,
        work.path(),
        "job",
        json!({
            "jobId": job.job_id, "action": "cancel", "detail": "full"
        }),
    )
    .await;
    let outcome = cli(
        &bin,
        &home,
        &engine,
        work.path(),
        "job",
        json!({
            "jobId": job.job_id, "action": "get", "detail": "full", "waitMs": 30000
        }),
    )
    .await;
    let cancelled = serde_json::from_value::<JobOutcome>(outcome).unwrap().job;
    assert_eq!(cancelled.state, JobState::Cancelled, "{cancelled:?}");
    assert!(std::fs::read_dir(job_root).unwrap().next().is_none());
    let imports = home.join("imports/omr");
    assert!(!imports.exists() || std::fs::read_dir(imports).unwrap().next().is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires pinned Copisteria models and the third Clementi original photo"]
async fn copisteria_reports_render_warnings_before_import() {
    let bin = PathBuf::from(std::env::var_os("OSSIA_TEST_EXECUTABLE").unwrap());
    let engine = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let models = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_MODELS").unwrap());
    let image = PathBuf::from(std::env::var_os("OSSIA_COPISTERIA_REAL_PNG").unwrap());
    let work = tempfile::tempdir().unwrap();
    let home = work.path().join("home");
    prepare_copisteria(&home, &models);
    let result = cli(
        &bin,
        &home,
        &engine,
        work.path(),
        "import",
        json!({
            "path": image, "modelService": "copisteria", "waitMs": 30000
        }),
    )
    .await;
    let discovery = ipc::connect(&home.canonicalize().unwrap()).await.unwrap();
    let _stop = Stop(discovery.endpoint);
    let job: Job = serde_json::from_value(result).unwrap();
    assert_eq!(job.state, JobState::Done, "{job:?}");
    let result = job.result.unwrap();
    assert!(result["document"].is_null());
    assert_eq!(result["report"]["status"], "needs-confirmation");
    assert!(result["report"]["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["message"]
            .as_str()
            .is_some_and(|s| s.contains("discarding event"))));
    let converted = cli(
        &bin,
        &home,
        &engine,
        work.path(),
        "convert",
        json!({
            "path": image, "modelService": "copisteria", "waitMs": 30000
        }),
    )
    .await;
    let converted: Job = serde_json::from_value(converted).unwrap();
    assert_eq!(converted.state, JobState::Done);
    let confirmation = converted.result.unwrap()["confirmation"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(result["report"]["confirmation"], confirmation);
    let confirmed = cli(&bin, &home, &engine, work.path(), "import", json!({
        "path": image, "modelService": "copisteria", "confirmation": confirmation, "waitMs": 30000
    })).await;
    let confirmed: Job = serde_json::from_value(confirmed).unwrap();
    assert_eq!(confirmed.state, JobState::Done, "{confirmed:?}");
    assert!(confirmed.result.unwrap()["document"]["documentId"].is_string());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires OSSIA_TEST_EXECUTABLE and OSSIA_TEST_LILYPOND_ROOT"]
async fn skill_management_cli_and_mcp_share_a_custom_home() {
    let bin = PathBuf::from(std::env::var_os("OSSIA_TEST_EXECUTABLE").unwrap());
    let work = tempfile::tempdir().unwrap();
    let home = work.path().join("custom-home");
    let engine = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let docs = work.path();
    let created = cli(
        &bin,
        &home,
        &engine,
        docs,
        "skills-change",
        json!({"action":"create","title":"和声助手","description":"分析和声","body":"检查和声"}),
    )
    .await;
    let id = created["skill"]["id"].as_str().unwrap();
    let discovery = ipc::connect(&home.canonicalize().unwrap()).await.unwrap();
    let _stop = Stop(discovery.endpoint.clone());
    let mut process = command(&bin, &home, &engine, docs);
    process.arg("mcp");
    let client = ClientConfig::default()
        .serve(TokioChildProcess::new(process).unwrap())
        .await
        .unwrap();
    let read = call(&client, "ossia_skills_read", json!({"id":id})).await;
    assert_eq!(read, created);
    let updated = call(&client, "ossia_skills_change", json!({"action":"update","id":id,"expectedContentHash":read["contentHash"],"body":"新内容"})).await;
    let reread = cli(&bin, &home, &engine, docs, "skills-read", json!({"id":id})).await;
    assert_eq!(reread, updated);
    assert!(reread["content"].as_str().unwrap().contains("新内容"));
    let listed = call(&client, "ossia_skills_list", json!({})).await;
    assert!(listed
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["id"] == id));
    for filter in ["enabled", "disabled", "all"] {
        let args = json!({"filter":filter});
        let via_mcp = call(&client, "ossia_skills_list", args.clone()).await;
        let via_cli = cli(&bin, &home, &engine, docs, "skills-list", args).await;
        assert_eq!(via_mcp, via_cli);
        assert_eq!(
            via_mcp
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["id"] == id),
            filter != "disabled"
        );
    }
    let stale = client
        .call_tool(
            CallToolRequestParams::new("ossia_skills_change").with_arguments(
                json!({"action":"delete","id":id,"expectedContentHash":read["contentHash"]})
                    .as_object()
                    .unwrap()
                    .clone(),
            ),
        )
        .await
        .unwrap();
    assert_eq!(stale.is_error, Some(true));
    let mut schema = command(&bin, &home, &engine, docs);
    let output = schema
        .arg("schema")
        .arg("skills-read")
        .output()
        .await
        .unwrap();
    assert!(output.status.success());
    let schema: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(schema["name"], "ossia_skills_read");
    client.cancel().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires native executable, LilyPond and prepared offline docs"]
async fn offline_docs_cli_and_mcp_complete_the_agent_music_workflow() {
    let bin =
        PathBuf::from(std::env::var_os("OSSIA_TEST_EXECUTABLE").expect("OSSIA_TEST_EXECUTABLE"));
    let engine = PathBuf::from(
        std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").expect("OSSIA_TEST_LILYPOND_ROOT"),
    );
    let docs =
        PathBuf::from(std::env::var_os("OSSIA_TEST_DOCS_ROOT").expect("OSSIA_TEST_DOCS_ROOT"));
    let work = tempfile::tempdir().unwrap();
    let home = work.path().join("library");
    let status = cli(&bin, &home, &engine, &docs, "status", Value::Null).await;
    assert_eq!(status["documentation"]["available"], true);
    let discovery = ipc::connect(&home.canonicalize().unwrap()).await.unwrap();
    let _stop = Stop(discovery.endpoint.clone());
    let hits = cli(
        &bin,
        &home,
        &engine,
        &docs,
        "docs",
        json!({"action":"search","query":"八度"}),
    )
    .await;
    assert!(!hits["hits"].as_array().unwrap().is_empty());
    assert!(hits.get("root").is_none());
    let mut c = command(&bin, &home, &engine, &docs);
    c.arg("mcp");
    let client = ClientConfig::default()
        .serve(TokioChildProcess::new(c).unwrap())
        .await
        .unwrap();
    let mcp_status = call(&client, "ossia_status", json!({})).await;
    assert_eq!(mcp_status, status);
    assert!(mcp_status.get("instanceId").is_none());
    assert!(mcp_status["runtime"].get("capabilities").is_none());
    let chapter = call(
        &client,
        "ossia_docs",
        json!({"action":"read","chapterId":"notation/writing-pitches#absolute-octave-entry"}),
    )
    .await;
    assert!(chapter["text"].as_str().unwrap().contains("c'4"));
    let source="\\version \"2.26.0\"\n\\header { title = \"Scale\" }\nMusic = { \\time 4/4 c4 d e f | g4 a b c' | }\n\\score { \\new Staff \\Music \\layout {} \\midi {} }";
    let input = work.path().join("scale.ly");
    std::fs::write(&input, source).unwrap();
    let converted = wait(
        &client,
        cli(
            &bin,
            &home,
            &engine,
            &docs,
            "convert",
            json!({"path":input, "format":"ly", "includeSource":true}),
        )
        .await,
    )
    .await
    .result
    .unwrap();
    assert_eq!(converted["status"], "clean");
    assert_eq!(converted["source"], source);
    let mcp_converted = wait(
        &client,
        call(
            &client,
            "ossia_convert",
            json!({"path":input, "format":"ly", "includeSource":true}),
        )
        .await,
    )
    .await
    .result
    .unwrap();
    assert_eq!(mcp_converted, converted);
    let imported = wait(
        &client,
        cli(
            &bin,
            &home,
            &engine,
            &docs,
            "import",
            json!({"path":input,"format":"ly","title":"Scale","author":"test"}),
        )
        .await,
    )
    .await;
    let layout: LayoutOutcome = serde_json::from_value(
        call(&client, "ossia_layout", json!({"jobId":imported.job_id})).await,
    )
    .unwrap();
    assert_eq!(
        (layout.page_count, layout.system_count, layout.staff_count),
        (1, 1, 1)
    );
    assert_eq!(layout.pages[0].systems[0].bars, 2);
    assert_eq!(
        layout.pages[0].measure_mapping,
        MeasurementCapability::Complete
    );
    let outcome: ImportOutcome = serde_json::from_value(imported.result.unwrap()).unwrap();
    let doc = outcome.document.unwrap();
    let ink = json!({"page":1,"width":0.01,"color":"blue","points":[{"x":0.25,"y":0.5}]});
    let written = cli(&bin, &home, &engine, &docs, "write-drawing", json!({"documentId":doc.document_id,"expectedRevision":0,"change":{"kind":"edit","edits":[{"kind":"add","stroke":ink}]}})).await;
    assert_eq!(written["revision"], 1);
    let drawing = call(
        &client,
        "ossia_read_drawing",
        json!({"documentId":doc.document_id}),
    )
    .await;
    assert_eq!(drawing["strokes"][0]["stroke"], ink);
    let backup = work.path().join("drawing.json");
    call(
        &client,
        "ossia_read_drawing",
        json!({"documentId":doc.document_id,"outputPath":backup}),
    )
    .await;
    call(&client, "ossia_write_drawing", json!({"documentId":doc.document_id,"expectedRevision":1,"change":{"kind":"replace","strokes":[]}})).await;
    let restored = cli(&bin, &home, &engine, &docs, "write-drawing", json!({"documentId":doc.document_id,"expectedRevision":2,"change":{"kind":"import","inputPath":backup}})).await;
    assert_eq!(restored["strokeCount"], 1);
    let read = cli(
        &bin,
        &home,
        &engine,
        &docs,
        "read-drawing",
        json!({"documentId":doc.document_id}),
    )
    .await;
    assert_eq!(read["strokes"][0]["stroke"], ink);
    let music = outcome.music.unwrap();
    assert_eq!(music.source.measures, Some(2));
    assert_eq!(music.performance.notes.len(), 8);
    let first = &music.performance.notes[0];
    let context = call(
        &client,
        "ossia_context",
        json!({"documentId":doc.document_id}),
    )
    .await;
    assert!(context["document"]["url"]
        .as_str()
        .unwrap()
        .contains(&format!("/scores?documentId={}", doc.document_id)));
    assert!(context.get("instanceId").is_none());
    let edit:EditSession=serde_json::from_value(call(&client,"ossia_edit",json!({"action":"begin","documentId":doc.document_id,"baseVersionId":doc.head_version_id,"expectedSourceHash":doc.source_hash})).await).unwrap();
    let page:ReadSourceOutcome=serde_json::from_value(cli(&bin,&home,&engine,&docs,"read-source",json!({"documentId":doc.document_id,"expectedSourceHash":doc.source_hash,"start":{"kind":"start"},"maxLines":200,"maxBytes":262144})).await).unwrap();
    assert_eq!(page.content, source);
    assert!(page.complete);
    assert_eq!(page.source_hash, doc.source_hash);
    let mcp_page:ReadSourceOutcome=serde_json::from_value(call(&client,"ossia_read_source",json!({"documentId":doc.document_id,"expectedSourceHash":doc.source_hash,"start":{"kind":"span","span":page.span},"maxLines":200,"maxBytes":262144})).await).unwrap();
    assert_eq!(mcp_page.content, source);
    assert_eq!(mcp_page.span, page.span);
    let expected_notes = [60, 62, 64, 65, 67, 69, 71, 72]
        .into_iter()
        .enumerate()
        .map(|(index, pitch)| {
            json!({
                "pitch": pitch,
                "start": {"numerator": index, "denominator": 1},
                "duration": {"numerator": 1, "denominator": 1}
            })
        })
        .collect::<Vec<_>>();
    let expected = json!({
        "noteCount": 8,
        "tracks": [{
            "track": first.track,
            "channel": first.channel,
            "pitches": [60, 62, 64, 65, 67, 69, 71, 72],
            "notes": expected_notes
        }]
    });
    let wrong = wait(
        &client,
        call(
            &client,
            "ossia_check",
            json!({"editId":edit.edit_id,"expectedSourceHash":doc.source_hash,"expect":expected}),
        )
        .await,
    )
    .await;
    assert_eq!(wrong.result.unwrap()["verification"]["status"], "failed");
    let rejected=client.call_tool(CallToolRequestParams::new("ossia_commit").with_arguments(json!({"editId":edit.edit_id,"expectedSourceHash":doc.source_hash,"summary":"wrong octave"}).as_object().cloned().unwrap_or_default())).await.unwrap();
    assert_eq!(rejected.is_error, Some(true));
    let original_notes = "c4 d e f | g4 a b c'";
    let map = ossia_score::SourceMap::new(source);
    let start = source.find(original_notes).unwrap();
    let span = map.span(start, start + original_notes.len()).unwrap();
    let written=cli(&bin,&home,&engine,&docs,"write-source",json!({"editId":edit.edit_id,"expectedSourceHash":doc.source_hash,"change":{"kind":"edit","edits":[{"span":span,"expectedText":original_notes,"replacement":"c'4 d' e' f' | g'4 a' b' c''"}]}})).await;
    let hash = written["sourceHash"].clone();
    let immediate_check = call(
        &client,
        "ossia_check",
        json!({"editId":edit.edit_id,"expectedSourceHash":hash,"expect":expected,"waitMs":30000}),
    )
    .await;
    assert_eq!(immediate_check["state"], "done");
    let good = wait(&client, immediate_check.clone()).await;
    assert_eq!(
        good.result.as_ref().unwrap()["verification"]["status"],
        "passed"
    );
    let summary = call(
        &client,
        "ossia_job",
        json!({"jobId":good.job_id,"action":"get"}),
    )
    .await;
    let render = &summary["job"]["result"]["render"];
    assert_eq!(immediate_check, summary["job"]);
    assert_eq!(render["pageCount"], 1);
    assert!(render["midiAvailable"].is_boolean());
    assert!(render.get("pages").is_none());
    assert_eq!(summary["job"]["result"]["verification"]["status"], "passed");
    let mut png_path = None;
    for format in ["png", "midi", "pdf"] {
        let immediate_output = call(
            &client,
            "ossia_output",
            json!({
                "source":{"kind":"job","jobId":good.job_id},
                "format":format,
                "outputPath":work.path().join(format!("scale.{format}")),
                "waitMs":30000
            }),
        )
        .await;
        assert_eq!(immediate_output["state"], "done");
        let artifact = wait(&client, immediate_output.clone()).await;
        let result: OutputOutcome = serde_json::from_value(artifact.result.unwrap()).unwrap();
        assert_eq!(serde_json::to_value(result.source_hash).unwrap(), hash);
        assert!(Path::new(&result.path).is_file());
        let summary = call(
            &client,
            "ossia_job",
            json!({"jobId":artifact.job_id,"action":"get"}),
        )
        .await;
        assert_eq!(immediate_output, summary["job"]);
        assert_eq!(summary["job"]["result"]["path"], result.path);
        assert!(summary["job"]["result"].get("sha256").is_none());
        if format == "png" {
            png_path = Some(result.path);
        }
    }
    let version = call(
        &client,
        "ossia_commit",
        json!({"editId":edit.edit_id,"expectedSourceHash":hash,"summary":"verified C4–C5 scale"}),
    )
    .await;
    let reference_check = wait(
        &client,
        call(
            &client,
            "ossia_check",
            json!({
                "documentId":doc.document_id,
                "expectedSourceHash":hash,
                "reference":{
                    "source":{"kind":"version","versionId":version["versionId"]},
                    "comparison":"performance"
                }
            }),
        )
        .await,
    )
    .await;
    let reference_result: CheckResult =
        serde_json::from_value(reference_check.result.unwrap()).unwrap();
    assert_eq!(
        reference_result.verification.status,
        VerificationStatus::Passed
    );
    assert!(reference_result.verification.reference.is_some());
    let evidence: EvidenceOutcome = serde_json::from_value(
        call(
            &client,
            "ossia_evidence",
            json!({
                "source":{"kind":"version","versionId":version["versionId"]},
                "section":"summary",
                "waitMs":30000
            }),
        )
        .await,
    )
    .unwrap();
    let evidence = evidence.page.unwrap();
    assert_eq!(evidence.summary.performed_notes, 8);
    assert_eq!(
        evidence.source,
        EvidenceSource::Version {
            version_id: serde_json::from_value(version["versionId"].clone()).unwrap()
        }
    );
    let cli_evidence: EvidenceOutcome = serde_json::from_value(
        cli(
            &bin,
            &home,
            &engine,
            &docs,
            "evidence",
            json!({
                "source":{"kind":"version","versionId":version["versionId"]},
                "section":"performance",
                "limit":1,
                "waitMs":5000
            }),
        )
        .await,
    )
    .unwrap();
    let cli_evidence = cli_evidence.page.unwrap();
    assert_eq!(cli_evidence.items.len(), 1);
    assert_eq!(cli_evidence.summary.performed_notes, 8);
    wait(&client,cli(&bin,&home,&engine,&docs,"output",json!({"source":{"kind":"version","versionId":version["versionId"]},"format":"pdf","outputPath":work.path().join("scale-final.pdf")})).await).await;
    let piano="\\version \"2.26.0\"\n\\score { \\new PianoStaff << \\new Staff { c'2 e'2 | } \\new Staff { \\clef bass c2 g2 | } >> \\layout {} \\midi {} }";
    std::fs::write(&input, piano).unwrap();
    let piano = wait(
        &client,
        cli(
            &bin,
            &home,
            &engine,
            &docs,
            "import",
            json!({"path":input,"format":"ly","title":"Piano","author":"test"}),
        )
        .await,
    )
    .await;
    let outcome: ImportOutcome = serde_json::from_value(piano.result.unwrap()).unwrap();
    let music = outcome.music.unwrap();
    assert_eq!(music.performance.notes.len(), 4);
    assert!(music
        .performance
        .notes
        .iter()
        .all(|n| n.duration == Some(QuarterTime::new(2, 1).unwrap())));
    assert!(
        music
            .performance
            .notes
            .iter()
            .map(|n| n.track)
            .collect::<std::collections::HashSet<_>>()
            .len()
            >= 2
    );
    let transposed = "\\version \"2.26.0\"\n\\score { \\new PianoStaff << \\new Staff { \\transpose c c' { c'1 | } } \\new Staff { << { c1 | } \\\\ { g,1 | } >> } >> \\layout {} \\midi {} }";
    std::fs::write(&input, transposed).unwrap();
    let transposed = wait(
        &client,
        cli(
            &bin,
            &home,
            &engine,
            &docs,
            "import",
            json!({"path":input,"format":"ly","title":"Transposed voices","author":"test"}),
        )
        .await,
    )
    .await;
    let transposed_layout: LayoutOutcome = serde_json::from_value(
        call(&client, "ossia_layout", json!({"jobId":transposed.job_id})).await,
    )
    .unwrap();
    assert_eq!(transposed_layout.pages[0].systems[0].bars, 1);
    assert_eq!(
        transposed_layout.pages[0].measure_mapping,
        MeasurementCapability::Complete
    );
    assert_eq!(transposed_layout.pages[0].systems[0].measure_start, Some(1));
    let outcome: ImportOutcome = serde_json::from_value(transposed.result.unwrap()).unwrap();
    let document = outcome.document.unwrap();
    let evidence: EvidenceOutcome = serde_json::from_value(
        call(
            &client,
            "ossia_evidence",
            json!({
                "source":{"kind":"version","versionId":document.head_version_id},
                "section":"summary",
                "waitMs":30000
            }),
        )
        .await,
    )
    .unwrap();
    let evidence = evidence.page.unwrap();
    assert_eq!(evidence.summary.source_status, AnalysisStatus::Complete);
    assert_eq!(
        evidence.summary.performance_status,
        AnalysisStatus::Complete
    );
    assert!(evidence.summary.performed_notes >= 3);
    let doctor = cli(&bin, &home, &engine, &docs, "doctor", Value::Null).await;
    assert_eq!(doctor["documentation"]["available"], true);
    if let Some(evidence) = std::env::var_os("OSSIA_AGENT_EVIDENCE_DIR") {
        let dir = PathBuf::from(evidence);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(png_path.unwrap(), dir.join("scale.png")).unwrap();
        std::fs::write(dir.join("workflow.json"),serde_json::to_vec_pretty(&json!({"platform":std::env::consts::OS,"arch":std::env::consts::ARCH,"version":version,"documentation":doctor["documentation"],"piano":music})).unwrap()).unwrap();
    }
    client.cancel().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires native executable, LilyPond and prepared offline docs"]
async fn mcp_agent_finds_added_skill_and_creates_score() {
    let bin = PathBuf::from(std::env::var_os("OSSIA_TEST_EXECUTABLE").unwrap());
    let engine = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let docs = PathBuf::from(std::env::var_os("OSSIA_TEST_DOCS_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let home = work.path().join("library");
    skills::change(
        &home,
        SkillsChange::Add {
            name: "create-score".into(),
        },
    )
    .unwrap();
    let mut process = command(&bin, &home, &engine, &docs);
    process.arg("mcp");
    let client = ClientConfig::default()
        .serve(TokioChildProcess::new(process).unwrap())
        .await
        .unwrap();
    let discovery = ipc::connect(&home.canonicalize().unwrap()).await.unwrap();
    let _stop = Stop(discovery.endpoint.clone());
    let guide = call(&client, "ossia_guide", json!({})).await;
    assert!(guide["text"].as_str().unwrap().contains("../skills/"));
    let guide_path = Path::new(guide["path"].as_str().unwrap());
    let skill_path = guide_path
        .parent()
        .unwrap()
        .join("../skills/create-score/SKILL.md");
    assert!(std::fs::read_to_string(skill_path)
        .unwrap()
        .contains("name: create-score"));
    let source = work.path().join("scale.ly");
    std::fs::write(
        &source,
        "\\version \"2.26.0\"\n\\score { \\new Staff { c'4 d' e' f' } \\layout {} \\midi {} }\n",
    )
    .unwrap();
    let imported = wait(
        &client,
        call(
            &client,
            "ossia_import",
            json!({"path":source,"title":"Scale"}),
        )
        .await,
    )
    .await;
    let outcome: ImportOutcome = serde_json::from_value(imported.result.unwrap()).unwrap();
    assert!(outcome.document.is_some());
    assert_eq!(outcome.music.unwrap().performance.notes.len(), 4);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires OSSIA_TEST_EXECUTABLE and OSSIA_TEST_LILYPOND_ROOT"]
async fn dependency_updates_match_in_cli_and_mcp() {
    if !audio_models::supported() {
        return;
    }
    let bin = PathBuf::from(std::env::var_os("OSSIA_TEST_EXECUTABLE").unwrap());
    let engine = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let home = work.path().join("library");
    let release = &beat_this::RELEASES[0];
    let dir = beat_this::release_dir(&home, release);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, size, _) in release.files {
        std::fs::File::create(dir.join(name))
            .unwrap()
            .set_len(*size)
            .unwrap();
    }
    let docs = work.path().join("docs");
    let status = cli(&bin, &home, &engine, &docs, "status", Value::Null).await;
    assert_eq!(
        status["dependencyUpdates"],
        json!([{"name":"Beat This!","variant":null,"description":"A beat detection model that improves the quality of readable scores converted from MIDI.","settings":"audio"}])
    );
    let discovery = ipc::connect(&home.canonicalize().unwrap()).await.unwrap();
    let _stop = Stop(discovery.endpoint.clone());
    let mut c = command(&bin, &home, &engine, &docs);
    c.arg("mcp");
    let client = ClientConfig::default()
        .serve(TokioChildProcess::new(c).unwrap())
        .await
        .unwrap();
    let mcp_status = call(&client, "ossia_status", json!({})).await;
    assert_eq!(mcp_status["dependencyUpdates"], status["dependencyUpdates"]);
    client.cancel().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires OSSIA_TEST_EXECUTABLE and OSSIA_TEST_LILYPOND_ROOT"]
async fn model_catalog_matches_in_cli_and_mcp() {
    let bin = PathBuf::from(std::env::var_os("OSSIA_TEST_EXECUTABLE").unwrap());
    let engine = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let work = tempfile::tempdir().unwrap();
    let home = work.path().join("library");
    let docs = work.path().join("docs");
    let mut cmd = command(&bin, &home, &engine, &docs);
    cmd.args(["model-services", "--id", "duet"]);
    let output = cmd.output().await.unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let cli_detail: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(cli_detail[0]["id"], "duet");
    assert_eq!(cli_detail[0]["enabled"], false);
    let discovery = ipc::connect(&home.canonicalize().unwrap()).await.unwrap();
    let _stop = Stop(discovery.endpoint.clone());
    let mut cmd = command(&bin, &home, &engine, &docs);
    cmd.arg("mcp");
    let client = ClientConfig::default()
        .serve(TokioChildProcess::new(cmd).unwrap())
        .await
        .unwrap();
    let mcp_detail = call(&client, "ossia_model_services", json!({"id":"duet"})).await;
    assert_eq!(cli_detail, mcp_detail);
    let catalog = call(&client, "ossia_model_services", json!({})).await;
    assert_eq!(catalog, json!([]));
    let catalog = call(&client, "ossia_model_services", json!({"all":true})).await;
    assert!(catalog
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry["id"] == "beat-this"));
    let mut cmd = command(&bin, &home, &engine, &docs);
    cmd.args(["model-services", "--all"]);
    let output = cmd.output().await.unwrap();
    assert!(output.status.success());
    let cli_catalog: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(cli_catalog, catalog);
    client.cancel().await.unwrap();
}
