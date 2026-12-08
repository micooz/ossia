use super::*;

#[test]
fn diagnostics_are_deduplicated_and_redacted() {
    let root = Path::new("/var/lib/ossia-omr/jobs/abc");
    let log = "WARN Reading /var/lib/ossia-omr/jobs/abc/out/a.xml\n\
               WARN Reading /var/lib/ossia-omr/jobs/abc/out/a.xml\n\
               INFO ignored";
    let diagnostics = diagnostics(log, root);
    assert_eq!(diagnostics.len(), 1);
    assert!(!diagnostics[0].message.contains("/var/lib"));
}

#[cfg(unix)]
mod process_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn fixture(script: &str) -> (tempfile::TempDir, PathBuf, ProcessConfig) {
        let root = tempfile::tempdir().unwrap();
        let job = root.path().join("jobs/one");
        fs::create_dir_all(&job).unwrap();
        let executable = root.path().join("audiveris");
        fs::write(&executable, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
        let config = ProcessConfig {
            audiveris_bin: executable,
            tessdata_dir: root.path().into(),
            languages: Vec::new(),
            max_job_seconds: 10,
            log_limit_bytes: 1024,
            temporary_log: false,
        };
        (root, job, config)
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_transcription_runs_java_headless() {
        let (_root, job, config) = fixture(
            "case \"$JAVA_TOOL_OPTIONS\" in *-Djava.awt.headless=true*) exit 0;; *) exit 1;; esac",
        );
        run(&job, &job.join("input.pdf"), &config, &|| Ok(())).unwrap();
    }

    #[test]
    fn cancellation_terminates_descendants() {
        let (root, job, config) = fixture("(sleep 1; touch ../../escaped) & wait");
        let started = Instant::now();
        let error = run(&job, &job.join("input.pdf"), &config, &|| {
            if started.elapsed() > Duration::from_millis(200) {
                Err(AppError::new(ErrorCode::Cancelled, "cancelled"))
            } else {
                Ok(())
            }
        })
        .unwrap_err();
        assert_eq!(error.code, ErrorCode::Cancelled);
        std::thread::sleep(Duration::from_millis(1100));
        assert!(!root.path().join("escaped").exists());
    }

    #[test]
    fn timeout_terminates_descendants() {
        let (root, job, mut config) = fixture("(sleep 2; touch ../../escaped) & wait");
        config.max_job_seconds = 1;
        let error = run(&job, &job.join("input.pdf"), &config, &|| Ok(())).unwrap_err();
        assert_eq!(error.detail.unwrap()["reason"], "omr-timeout");
        std::thread::sleep(Duration::from_millis(1100));
        assert!(!root.path().join("escaped").exists());
    }

    #[test]
    fn output_limit_stops_the_process() {
        let (_root, job, config) = fixture("yes x | head -c 100000; sleep 5");
        let error = run(&job, &job.join("input.pdf"), &config, &|| Ok(())).unwrap_err();
        assert_eq!(error.detail.unwrap()["reason"], "omr-log-limit");
    }

    #[test]
    fn failed_process_returns_unlabelled_stderr() {
        let (_root, job, config) = fixture("echo 'Failed to launch JVM' >&2; exit 5");
        let error = run(&job, &job.join("input.pdf"), &config, &|| Ok(())).unwrap_err();
        let detail = error.detail.unwrap();
        assert_eq!(detail["exitCode"], 5);
        assert_eq!(detail["diagnostics"][0]["message"], "Failed to launch JVM");
    }

    #[test]
    fn transcription_retains_warnings_when_output_is_invalid() {
        let (_root, job, config) = fixture("echo 'WARN unreadable passage' >&2");
        let validating = std::cell::Cell::new(false);
        let error = crate::audiveris::transcribe(
            &job,
            &job.join("input.pdf"),
            &config,
            &|| Ok(()),
            &|| validating.set(true),
        )
        .unwrap_err();
        assert!(validating.get());
        let detail = error.detail.unwrap();
        assert_eq!(detail["reason"], "omr-no-output");
        assert!(detail["diagnostics"][0]["message"]
            .as_str()
            .unwrap()
            .contains("unreadable passage"));
    }
}

#[test]
fn diagnostics_include_unlabelled_startup_failures() {
    let log = "Exception in thread main at /private/user/score.pdf\nFailed to launch JVM";
    let diagnostics = diagnostics(log, Path::new("/tmp/jobs/one"));
    assert_eq!(diagnostics.len(), 2);
    assert!(diagnostics.iter().all(|d| d.severity == Severity::Error));
    assert!(diagnostics
        .iter()
        .all(|d| !d.message.contains("/private/user")));
}
