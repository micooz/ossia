use super::*;

#[test]
fn unresponsive_candidate_times_out_outside_scanning_and_falls_back() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let stalled = root.path().join("stalled");
    let working = root.path().join("working");
    for (path, script) in [
        (&stalled, "#!/bin/sh\nexec /bin/sleep 12\n"),
        (&working, "#!/bin/sh\necho 1.0\n"),
    ] {
        std::fs::write(path, script).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let resolver = AgentEnvironment::with_path_loader(|| None);
    let start = Instant::now();
    let (found, _, _) = resolver
        .detect(
            "ossia-test-timeout",
            None,
            [stalled, working.clone()],
            BTreeMap::new(),
            &[],
        )
        .unwrap()
        .unwrap();
    assert_eq!(found, working);
    assert!(start.elapsed() < Duration::from_secs(11));
}

#[test]
fn failed_candidate_does_not_hide_a_working_installation() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let broken = root.path().join("broken");
    let working = root.path().join("working");
    for (path, script) in [
        (&broken, "#!/bin/sh\nexit 1\n"),
        (&working, "#!/bin/sh\necho 1.0\n"),
    ] {
        std::fs::write(path, script).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let resolver = AgentEnvironment::with_path_loader(|| None);
    let (found, _, _) = resolver
        .detect(
            "ossia-nonexistent-test-agent",
            None,
            [broken, working.clone()],
            BTreeMap::new(),
            &["plugin", "--help"],
        )
        .unwrap()
        .unwrap();
    assert_eq!(found, working);
}

#[test]
fn explicit_failure_does_not_fall_back_and_all_errors_are_reported() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let first = root.path().join("first");
    let second = root.path().join("second");
    for (path, message) in [(&first, "first failure"), (&second, "second failure")] {
        std::fs::write(path, format!("#!/bin/sh\necho '{message}' >&2\nexit 1\n")).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let resolver = AgentEnvironment::with_path_loader(|| None);
    let explicit = resolver
        .detect(
            "ossia-test-missing",
            Some(&first),
            [second.clone()],
            BTreeMap::new(),
            &[],
        )
        .unwrap_err();
    assert!(explicit.message.contains("first failure"));
    assert!(!explicit.message.contains("second failure"));
    let error = resolver
        .detect(
            "ossia-test-missing",
            None,
            [first, second],
            BTreeMap::new(),
            &[],
        )
        .unwrap_err();
    assert!(error.message.contains("first failure"));
    assert!(error.message.contains("second failure"));
}

#[test]
fn failed_capability_uses_later_shell_candidate_with_its_environment() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let first = root.path().join("first");
    let shell_dir = root.path().join("shell");
    std::fs::create_dir(&shell_dir).unwrap();
    let second = shell_dir.join("ossia-shell-test-agent");
    std::fs::write(
        &first,
        "#!/bin/sh\n[ \"$1\" = --version ] && { echo 1.0; exit 0; }; exit 1\n",
    )
    .unwrap();
    std::fs::write(&second, "#!/bin/sh\necho 2.0\n").unwrap();
    for path in [&first, &second] {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let shell_path = shell_dir.to_string_lossy().into_owned();
    let resolver = AgentEnvironment::with_path_loader({
        let shell_path = shell_path.clone();
        move || Some(shell_path.clone())
    });
    let (found, env, version) = resolver
        .detect(
            "ossia-shell-test-agent",
            None,
            [first],
            BTreeMap::new(),
            &["plugin", "--help"],
        )
        .unwrap()
        .unwrap();
    assert_eq!(found, second);
    assert_eq!(env.get("PATH"), Some(&shell_path));
    assert_eq!(version.trim(), "2.0");
}

#[test]
fn shared_environment_recovers_cli_and_reports_failures() {
    use std::{
        os::unix::fs::PermissionsExt,
        sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        },
    };
    let root = tempfile::tempdir().unwrap();
    let bin = root.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    let cli = bin.join("ossia-test-shell-agent");
    std::fs::write(&cli, "#!/bin/sh\necho 1.0\n").unwrap();
    std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();
    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    let resolver = AgentEnvironment::with_path_loader(move || {
        count.fetch_add(1, Ordering::SeqCst);
        Some(bin.to_string_lossy().into_owned())
    });
    for _ in 0..2 {
        let (found, env, _) = resolver
            .detect("ossia-test-shell-agent", None, [], BTreeMap::new(), &[])
            .unwrap()
            .unwrap();
        assert_eq!(found, cli);
        assert_eq!(
            env.get("PATH").map(String::as_str),
            cli.parent().unwrap().to_str()
        );
    }
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let (_, version) = resolver.probe(&cli, BTreeMap::new(), &[], false).unwrap();
    assert_eq!(version.trim(), "1.0");
    let (env, _) = resolver.probe(&cli, BTreeMap::new(), &[], true).unwrap();
    assert_eq!(
        env.get("PATH").map(String::as_str),
        cli.parent().unwrap().to_str()
    );
    std::fs::write(&cli, "#!/bin/sh\necho 'diagnostic failure' >&2\nexit 1\n").unwrap();
    assert!(resolver
        .probe(&cli, BTreeMap::new(), &[], false)
        .unwrap_err()
        .message
        .contains("diagnostic failure"));
}

#[test]
fn pending_shell_lookup_does_not_delay_an_independent_detected_agent() {
    use std::{os::unix::fs::PermissionsExt, sync::mpsc};
    let root = tempfile::tempdir().unwrap();
    let existing = root.path().join("existing");
    std::fs::write(&existing, "#!/bin/sh\necho 1.0\n").unwrap();
    std::fs::set_permissions(&existing, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (started, received) = mpsc::sync_channel(0);
    let resolver = AgentEnvironment::with_path_loader(move || {
        started.send(()).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        None
    });
    std::thread::scope(|scope| {
        scope.spawn(|| {
            resolver
                .detect("ossia-absent-agent", None, [], BTreeMap::new(), &[])
                .unwrap();
        });
        received.recv().unwrap();
        let start = Instant::now();
        assert_eq!(
            resolver
                .detect(
                    "ossia-existing-agent",
                    Some(&existing),
                    [],
                    BTreeMap::new(),
                    &[]
                )
                .unwrap()
                .unwrap()
                .0,
            existing.clone()
        );
        assert!(start.elapsed() < Duration::from_millis(200));
    });
}

#[test]
fn shell_path_is_loaded_once_for_concurrent_discovery() {
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };
    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    let resolver = AgentEnvironment::with_path_loader(move || {
        count.fetch_add(1, Ordering::SeqCst);
        Some("/does-not-exist".into())
    });
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                assert!(resolver
                    .detect("ossia-test-absent-agent", None, [], BTreeMap::new(), &[])
                    .unwrap()
                    .is_none());
            });
        }
    });
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn explicit_and_known_executables_take_precedence_over_shell_discovery() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let explicit = root.path().join("explicit");
    let known = root.path().join("known");
    for path in [&explicit, &known] {
        std::fs::write(path, "#!/bin/sh\necho 1.0\n").unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let resolver = AgentEnvironment::with_path_loader(|| panic!("shell should not run"));
    assert_eq!(
        resolver
            .detect(
                "ossia-absent-priority-test",
                Some(&explicit),
                vec![known.clone()],
                BTreeMap::new(),
                &[]
            )
            .unwrap()
            .unwrap()
            .0,
        explicit
    );
    assert_eq!(
        resolver
            .detect(
                "ossia-absent-priority-test",
                None,
                vec![known.clone()],
                BTreeMap::new(),
                &[]
            )
            .unwrap()
            .unwrap()
            .0,
        known
    );
    assert!(resolver
        .detect(
            "ossia-absent-priority-test",
            Some(&root.path().join("missing")),
            [],
            BTreeMap::new(),
            &[]
        )
        .unwrap()
        .is_none());
}

#[test]
fn retry_failure_reports_both_command_errors() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let cli = root.path().join("agent");
    std::fs::write(&cli, "#!/bin/sh\nif [ \"$PATH\" = /shell ]; then echo 'retry failure' >&2; else echo 'initial failure' >&2; fi\nexit 1\n").unwrap();
    std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();
    let resolver = AgentEnvironment::with_path_loader(|| Some("/shell".into()));
    let error = resolver
        .probe(
            &cli,
            BTreeMap::from([("PATH".into(), "/initial".into())]),
            &[],
            false,
        )
        .unwrap_err();
    assert!(error.message.contains("initial failure"));
    assert!(error.message.contains("retry failure"));
}

#[test]
fn scan_command_times_out_without_blocking_on_output() {
    let start = std::time::Instant::now();
    let error = run_with_timeout(
        Path::new("/bin/sh"),
        &["-c".into(), "exec sleep 5".into()],
        &BTreeMap::new(),
        std::time::Duration::from_millis(100),
    )
    .unwrap_err();
    assert!(error.message.contains("timed out"));
    assert!(start.elapsed() < std::time::Duration::from_secs(3));
}

#[test]
fn scan_command_reads_large_output_without_deadlocking() {
    let output = run_with_timeout(
        Path::new("/bin/sh"),
        &["-c".into(), "yes x | head -c 200000".into()],
        &BTreeMap::new(),
        std::time::Duration::from_secs(5),
    )
    .unwrap();
    assert_eq!(output.len(), 200000);
}
