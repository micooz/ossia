use super::super::{process::ProcessConfig, queue::Queue};
use super::*;
use reqwest::multipart::{Form, Part};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{atomic::AtomicBool, Arc, Mutex},
};

#[test]
fn bearer_comparison_handles_length_and_content() {
    assert!(constant_time_eq(b"token", b"token"));
    assert!(!constant_time_eq(b"token", b"tokens"));
    assert!(!constant_time_eq(b"token", b"tokeN"));
}

#[tokio::test(flavor = "multi_thread")]
async fn health_is_public_and_capabilities_and_jobs_require_bearer_auth() {
    let root = tempfile::tempdir().unwrap();
    let service = Service {
        queue: Queue::open(root.path()).unwrap(),
        token: Arc::from("test-token"),
        capabilities: OmrCapabilities {
            service_version: "test".into(),
            audiveris_version: "5.11.0".into(),
            formats: vec![OmrSourceFormat::Png],
            languages: vec!["eng".into()],
            max_upload_bytes: 128 * 1024 * 1024,
            max_job_seconds: 1800,
        },
        cancels: Arc::new(Mutex::new(HashMap::<_, Arc<AtomicBool>>::new())),
        process: ProcessConfig {
            audiveris_bin: PathBuf::from("/bin/true"),
            tessdata_dir: root.path().join("tessdata"),
            languages: vec!["eng".into()],
            max_job_seconds: 1800,
            log_limit_bytes: 16 * 1024 * 1024,
            temporary_log: false,
        },
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, crate::router(router(service))).await;
    });
    let client = reqwest::Client::new();
    assert!(client
        .get(format!("http://{address}/v1/health"))
        .send()
        .await
        .unwrap()
        .status()
        .is_success());
    assert_eq!(
        client
            .get(format!("http://{address}/v1/capabilities"))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let capabilities: OmrCapabilities = client
        .get(format!("http://{address}/v1/capabilities"))
        .bearer_auth("test-token")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(capabilities.audiveris_version, "5.11.0");

    let form = Form::new()
        .text("metadata", r#"{"sourceFormat":"png"}"#)
        .part(
            "file",
            Part::bytes(png(1, 1))
                .file_name("input.png")
                .mime_str("image/png")
                .unwrap(),
        );
    let job: OmrJob = client
        .post(format!("http://{address}/v1/jobs"))
        .bearer_auth("test-token")
        .multipart(form)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(job.state, JobState::Queued);
    assert_eq!(job.queue_position, Some(0));
    assert_eq!(job.audiveris_version.as_deref(), Some("5.11.0"));
    assert_eq!(
        client
            .get(format!("http://{address}/v1/omr/capabilities"))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let namespaced: OmrJob = client
        .get(format!("http://{address}/v1/omr/jobs/{}", job.job_id))
        .bearer_auth("test-token")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(namespaced.job_id, job.job_id);
    assert_eq!(namespaced.state, job.state);
    let named_capabilities: OmrCapabilities = client
        .get(format!("http://{address}/v1/omr/capabilities"))
        .bearer_auth("test-token")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(named_capabilities, capabilities);
    let named_form = Form::new()
        .text("metadata", r#"{"sourceFormat":"png"}"#)
        .part(
            "file",
            Part::bytes(png(1, 1))
                .file_name("input.png")
                .mime_str("image/png")
                .unwrap(),
        );
    let second: OmrJob = client
        .post(format!("http://{address}/v1/omr/jobs"))
        .bearer_auth("test-token")
        .multipart(named_form)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(second.queue_position, Some(1));
    let legacy: OmrJob = client
        .get(format!("http://{address}/v1/jobs/{}", second.job_id))
        .bearer_auth("test-token")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(legacy.job_id, second.job_id);
    let cancelled: OmrJob = client
        .post(format!(
            "http://{address}/v1/omr/jobs/{}/cancel",
            job.job_id
        ))
        .bearer_auth("test-token")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(cancelled.state, JobState::Cancelled);
    server.abort();
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.extend(13u32.to_be_bytes());
    bytes.extend(b"IHDR");
    bytes.extend(width.to_be_bytes());
    bytes.extend(height.to_be_bytes());
    bytes.extend([8, 6, 0, 0, 0]);
    bytes.extend([0; 4]);
    bytes.extend(0u32.to_be_bytes());
    bytes.extend(b"IEND");
    bytes.extend([0; 4]);
    bytes
}

#[tokio::test(flavor = "multi_thread")]
async fn upload_validation_job_results_and_cancellation() {
    let root = tempfile::tempdir().unwrap();
    let queue = Queue::open(root.path()).unwrap();
    let service = Service {
        queue: queue.clone(),
        token: Arc::from("test-token"),
        capabilities: OmrCapabilities {
            service_version: "test".into(),
            audiveris_version: "5.11.0".into(),
            formats: vec![OmrSourceFormat::Pdf],
            languages: vec!["eng".into()],
            max_upload_bytes: 16,
            max_job_seconds: 10,
        },
        cancels: Arc::new(Mutex::new(HashMap::new())),
        process: ProcessConfig {
            audiveris_bin: PathBuf::from("/bin/true"),
            tessdata_dir: root.path().join("tessdata"),
            languages: vec!["eng".into()],
            max_job_seconds: 10,
            log_limit_bytes: 1024,
            temporary_log: false,
        },
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let _ = axum::serve(listener, router(service)).await;
    });
    let client = reqwest::Client::new();
    let base = format!("http://{address}/v1/omr/jobs");
    let send = |form: Form| {
        client
            .post(&base)
            .bearer_auth("test-token")
            .multipart(form)
            .send()
    };
    assert_eq!(
        client
            .post(&base)
            .bearer_auth("bad-token")
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        client
            .post(&base)
            .bearer_auth("test-token")
            .body("not multipart")
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    for form in [
        Form::new(),
        Form::new().text("metadata", "not json"),
        Form::new().text("metadata", r#"{"sourceFormat":"pdf","extra":true}"#),
        Form::new().text("metadata", r#"{"sourceFormat":"pdf"}"#),
        Form::new()
            .text("metadata", r#"{"sourceFormat":"pdf"}"#)
            .text("metadata", r#"{"sourceFormat":"pdf"}"#),
        Form::new()
            .text("metadata", r#"{"sourceFormat":"pdf"}"#)
            .part("file", Part::bytes(vec![0; 17]).file_name("input.pdf")),
    ] {
        assert_eq!(
            send(form).await.unwrap().status(),
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
    let invalid = Form::new()
        .text("metadata", r#"{"sourceFormat":"pdf"}"#)
        .part(
            "file",
            Part::bytes(b"not pdf".to_vec())
                .file_name("input.pdf")
                .mime_str("application/pdf")
                .unwrap(),
        );
    assert_eq!(
        send(invalid).await.unwrap().status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let valid = Form::new()
        .text("metadata", r#"{"sourceFormat":"pdf"}"#)
        .part(
            "file",
            Part::bytes(b"%PDF-1.7\n%%EOF".to_vec())
                .file_name("input.pdf")
                .mime_str("application/pdf")
                .unwrap(),
        );
    let response = send(valid).await.unwrap();
    assert_eq!(response.status(), StatusCode::ACCEPTED);
    let job: OmrJob = response.json().await.unwrap();
    let result_url = format!("{base}/{}/result", job.job_id);
    assert_eq!(
        client
            .get(&result_url)
            .bearer_auth("test-token")
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        client
            .get(format!("{base}/invalid-id"))
            .bearer_auth("test-token")
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );
    let output = queue.output_dir(job.job_id);
    std::fs::create_dir_all(&output).unwrap();
    std::fs::write(output.join("result.xml"), b"<score-partwise/>").unwrap();
    queue
        .finish(job.job_id, JobState::Done, "finished", None, &[], None)
        .unwrap();
    let response = client
        .get(result_url)
        .bearer_auth("test-token")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "application/vnd.recordare.musicxml+xml"
    );
    assert_eq!(
        response.bytes().await.unwrap().as_ref(),
        b"<score-partwise/>"
    );
    let response = client
        .post(format!("{base}/{}/cancel", job.job_id))
        .bearer_auth("test-token")
        .send()
        .await
        .unwrap();
    assert_eq!(
        response.json::<OmrJob>().await.unwrap().state,
        JobState::Done
    );
    server.abort();
}
