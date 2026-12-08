#[cfg(unix)]
use super::*;
#[cfg(unix)]
use std::process::{Command, Stdio};

#[cfg(unix)]
#[test]
fn audio_worker_reports_live_inference_chunks() {
    let root = tempfile::tempdir().unwrap();
    let log = root.path().join("worker.log");
    let progress = root.path().join("progress.json");
    fs::write(&log, b"").unwrap();
    let mut command = Command::new("/bin/sh");
    command
        .args([
            "-c",
            "printf '{\"completed\":1,\"total\":4}' > progress.json; sleep 0.4; printf '{\"completed\":9,\"total\":4}' > progress.json; sleep 0.4; printf '{\"completed\":2,\"total\":4}' > progress.json; sleep 0.5",
        ])
        .current_dir(root.path())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = ProcessTree::spawn(&mut command).unwrap();
    let context = RunContext::new(Duration::from_secs(5));
    let observed = context.clone();
    let reader = std::thread::spawn(move || {
        wait_audio(&mut child, &log, &progress, "Piano", &context).unwrap()
    });
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    while observed.progress().is_none() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    let state = observed.progress().expect("worker progress");
    assert_eq!(state.phase, "transcribing-audio");
    assert_eq!((state.completed, state.total), (Some(1), Some(4)));
    std::thread::sleep(Duration::from_millis(550));
    assert_eq!(observed.progress().unwrap().completed, Some(1));
    while observed.progress().unwrap().completed != Some(2) && std::time::Instant::now() < deadline
    {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(observed.progress().unwrap().completed, Some(2));
    assert!(reader.join().unwrap().success());
}

#[cfg(unix)]
#[test]
fn audio_workers_stop_the_process_tree_on_cancellation_and_timeout() {
    for model in ["MuScriptor", "Piano"] {
        for cancelled in [true, false] {
            let root = tempfile::tempdir().unwrap();
            let log = root.path().join("worker.log");
            fs::write(&log, b"").unwrap();
            let mut command = Command::new("/bin/sh");
            command
                .args(["-c", "(sleep 1; touch escaped) & wait"])
                .current_dir(root.path())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            let mut child = ProcessTree::spawn(&mut command).unwrap();
            let context =
                RunContext::new(Duration::from_millis(if cancelled { 5000 } else { 100 }));
            let cancel = context.cancellation.clone();
            let canceller = cancelled.then(|| {
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(100));
                    cancel.cancel();
                })
            });
            let error = wait_audio(
                &mut child,
                &log,
                &root.path().join("progress.json"),
                model,
                &context,
            )
            .unwrap_err();
            assert!(child.try_wait().unwrap().is_some());
            drop(child);
            if let Some(canceller) = canceller {
                canceller.join().unwrap();
                assert_eq!(error.code, ErrorCode::Cancelled);
            } else {
                assert_eq!(error.detail.unwrap()["reason"], "timeout");
            }
            std::thread::sleep(Duration::from_millis(1050));
            assert!(
                !root.path().join("escaped").exists(),
                "{model} descendant survived"
            );
        }
    }
}

#[test]
fn stage_timing_records_each_transition_once() {
    use std::sync::{Arc, Mutex};
    use tracing::{
        field::{Field, Visit},
        Event, Subscriber,
    };
    use tracing_subscriber::{
        layer::{Context, SubscriberExt},
        Layer,
    };

    struct Capture(Arc<Mutex<Vec<serde_json::Value>>>);
    struct Fields(Option<serde_json::Value>);
    impl Visit for Fields {
        fn record_str(&mut self, field: &Field, value: &str) {
            if field.name() == "event_fields" {
                self.0 = serde_json::from_str(value).ok();
            }
        }
        fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
            if field.name() == "event_fields" {
                self.0 = serde_json::from_str(&format!("{value:?}")).ok();
            }
        }
    }
    impl<S: Subscriber> Layer<S> for Capture {
        fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
            let mut fields = Fields(None);
            event.record(&mut fields);
            if let Some(fields) = fields.0 {
                self.0.lock().unwrap().push(fields);
            }
        }
    }
    let events = Arc::new(Mutex::new(Vec::new()));
    let subscriber = tracing_subscriber::registry().with(Capture(events.clone()));
    tracing::subscriber::with_default(subscriber, || {
        let context = ossia_engine::RunContext::new(std::time::Duration::from_secs(5));
        context.timing_stage(Some("queued"));
        context.timing_stage(Some("waiting-for-model"));
        context.timing_stage(Some("waiting-for-model"));
        context.timing_stage(Some("model-inference"));
        context.timing_stage(None);
    });
    let events = events.lock().unwrap();
    let stages: Vec<_> = events
        .iter()
        .map(|event| event["phase"].as_str().unwrap())
        .collect();
    assert_eq!(stages, ["queued", "waiting-for-model", "model-inference"]);
    assert!(events
        .iter()
        .all(|event| event["durationMs"].as_u64().is_some()));
}
