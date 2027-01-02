use super::*;

#[test]
#[ignore = "subprocess fixture for temporary process logs"]
fn fixture_process_log() {
    fs::write("ready", b"ready").unwrap();
    std::thread::sleep(Duration::from_millis(500));
    println!("process-log-test");
}

#[test]
fn process_log_uses_log_directory_and_is_removed() {
    let root = tempfile::tempdir().unwrap();
    let scratch = Scratch::new(root.path()).unwrap();
    let logs = root.path().join("logs");
    fs::create_dir(&logs).unwrap();
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            run(
                &std::env::current_exe().unwrap(),
                &[],
                &[
                    "--ignored",
                    "--exact",
                    "process::tests::fixture_process_log",
                    "--nocapture",
                ],
                &scratch,
                Some(&logs),
                &RunContext::new(Duration::from_secs(5)),
            )
        });
        let deadline = Instant::now() + Duration::from_secs(3);
        while !scratch.path().join("ready").exists() {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(fs::read_dir(&logs).unwrap().count(), 1);
        assert!(!scratch.path().join("process.log").exists());
        assert!(
            worker
                .join()
                .unwrap()
                .unwrap()
                .log
                .contains("process-log-test")
        );
        assert_eq!(fs::read_dir(&logs).unwrap().count(), 0);
    });
}

#[test]
fn unavailable_log_directory_does_not_block_engine() {
    let root = tempfile::tempdir().unwrap();
    let scratch = Scratch::new(root.path()).unwrap();
    let missing = root.path().join("missing");
    let output = run(
        &std::env::current_exe().unwrap(),
        &[],
        &[
            "--ignored",
            "--exact",
            "process::tests::fixture_process_log",
            "--nocapture",
        ],
        &scratch,
        Some(&missing),
        &RunContext::new(Duration::from_secs(5)),
    )
    .unwrap();
    assert!(output.success);
    assert!(output.log.contains("process-log-test"));
    assert!(!missing.exists());
}

#[test]
fn engine_executable_paths_do_not_use_windows_verbatim_prefixes() {
    #[cfg(windows)]
    {
        assert_eq!(
            executable_path(Path::new(r"\\?\E:\engine\bin\lilypond.exe")),
            PathBuf::from(r"E:\engine\bin\lilypond.exe")
        );
        assert_eq!(
            executable_path(Path::new(r"\\?\UNC\server\share\bin\lilypond.exe")),
            PathBuf::from(r"\\server\share\bin\lilypond.exe")
        );
    }
    #[cfg(not(windows))]
    assert_eq!(
        executable_path(Path::new("/engine/bin/lilypond")),
        PathBuf::from("/engine/bin/lilypond")
    );
}

#[cfg(windows)]
#[test]
fn guile_jit_default_is_limited_to_lilypond_on_1809_workstations() {
    for (tool, build, server, inherited, expected) in [
        ("lilypond", 17763, false, None, Some("-1")),
        ("lilypond", 17763, false, Some("1000"), None),
        ("lilypond", 17763, false, Some(""), None),
        ("lilypond", 17763, true, None, None),
        ("lilypond", 17134, false, None, None),
        ("lilypond", 18362, false, None, None),
        ("lilypond", 26100, false, None, None),
        ("musicxml2ly", 17763, false, None, None),
        ("engine-tool", 17763, false, None, None),
    ] {
        let mut command = Command::new(tool);
        configure_guile(
            &mut command,
            tool,
            windows_version::OsVersion::new(10, 0, 0, build),
            server,
            inherited.map(std::ffi::OsStr::new),
        );
        let setting = command
            .get_envs()
            .find(|(key, _)| *key == "GUILE_JIT_THRESHOLD")
            .map(|(_, value)| value.unwrap().to_str().unwrap());
        assert_eq!(
            setting, expected,
            "{tool}, build {build}, server {server}, inherited {inherited:?}"
        );
    }
}

#[cfg(windows)]
#[test]
fn scratch_fontconfig_uses_system_fonts_and_isolated_cache() {
    let root = tempfile::tempdir().unwrap();
    let scratch = Scratch::new(root.path()).unwrap();
    let config = fs::read_to_string(scratch.fontconfig()).unwrap();

    assert!(config.contains("<dir>"));
    assert!(config.contains("<cachedir prefix=\"xdg\">fontconfig</cachedir>"));
    assert!(scratch.path().join("cache").is_dir());
}

#[cfg(windows)]
#[test]
fn subprocesses_receive_the_scratch_fontconfig() {
    let root = tempfile::tempdir().unwrap();
    let scratch = Scratch::new(root.path()).unwrap();
    let output = run(
        &std::env::current_exe().unwrap(),
        &[],
        &[
            "--ignored",
            "--exact",
            "process::tests::fixture_fontconfig",
            "--nocapture",
        ],
        &scratch,
        None,
        &RunContext::new(Duration::from_secs(5)),
    )
    .unwrap();

    assert!(output.success, "{}", output.log);
    assert!(output.log.contains("fontconfig-ok"), "{}", output.log);
}

#[cfg(windows)]
#[test]
#[ignore = "subprocess fixture invoked by fontconfig regression"]
fn fixture_fontconfig() {
    let configured = PathBuf::from(
        std::env::var_os("FONTCONFIG_FILE").expect("FONTCONFIG_FILE should be present"),
    );
    let expected = std::env::current_dir().unwrap().join("fonts.conf");
    assert_eq!(configured, expected);
    assert!(
        fs::read_to_string(expected)
            .unwrap()
            .contains("<cachedir prefix=\"xdg\">fontconfig</cachedir>")
    );
    println!("fontconfig-ok");
}

#[test]
#[ignore = "subprocess fixture invoked by process-tree regression"]
fn fixture_parent() {
    let mode = fs::read_to_string("mode").unwrap();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "process::tests::fixture_grandchild"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    fs::write("descendant.pid", child.id().to_string()).unwrap();
    let start = Instant::now();
    while !Path::new("ready").exists() {
        assert!(start.elapsed() < Duration::from_secs(3));
        std::thread::sleep(Duration::from_millis(5));
    }
    match mode.as_str() {
        "normal" => {}
        "crash" => panic!("intentional fixture crash"),
        _ => {
            let _ = child.wait();
        }
    }
}
#[test]
#[ignore = "subprocess fixture invoked by process-tree regression"]
fn fixture_grandchild() {
    fs::write("ready", b"ready").unwrap();
    std::thread::sleep(Duration::from_secs(10));
}

fn alive(pid: u32) -> bool {
    #[cfg(unix)]
    unsafe {
        libc::kill(pid as i32, 0) == 0
    }
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::{
            Foundation::CloseHandle,
            System::Threading::{
                GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
            },
        };
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut code = 0;
        let ok = GetExitCodeProcess(handle, &mut code) != 0;
        CloseHandle(handle);
        ok && code == 259
    }
}

#[test]
fn process_trees_are_reaped_on_success_crash_timeout_and_cancel() {
    for mode in ["normal", "crash", "timeout", "cancel"] {
        let root = tempfile::tempdir().unwrap();
        let scratch = Scratch::new(root.path()).unwrap();
        fs::write(scratch.path().join("mode"), mode).unwrap();
        let context = RunContext::new(if mode == "timeout" {
            Duration::from_millis(500)
        } else {
            Duration::from_secs(5)
        });
        let canceller = if mode == "cancel" {
            let token = context.cancellation.clone();
            let ready = scratch.path().join("ready");
            Some(std::thread::spawn(move || {
                let start = Instant::now();
                while !ready.exists() && start.elapsed() < Duration::from_secs(3) {
                    std::thread::sleep(Duration::from_millis(5));
                }
                token.cancel();
            }))
        } else {
            None
        };
        let output = run(
            &std::env::current_exe().unwrap(),
            &[],
            &[
                "--ignored",
                "--exact",
                "process::tests::fixture_parent",
                "--nocapture",
            ],
            &scratch,
            None,
            &context,
        );
        if let Some(thread) = canceller {
            thread.join().unwrap();
        }
        match mode {
            "normal" => assert!(output.unwrap().success),
            "crash" => assert!(!output.unwrap().success),
            "cancel" => assert_eq!(output.err().unwrap().code, ErrorCode::Cancelled),
            _ => assert_eq!(output.err().unwrap().detail.unwrap()["reason"], "timeout"),
        }
        let pid = fs::read_to_string(scratch.path().join("descendant.pid"))
            .unwrap()
            .parse()
            .unwrap();
        let start = Instant::now();
        while alive(pid) && start.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!alive(pid), "descendant {pid} survived {mode}");
        drop(scratch);
        #[cfg(not(windows))]
        assert!(fs::read_dir(root.path()).unwrap().next().is_none());
    }
}

#[test]
fn diagnostic_stage_tracks_work_between_progress_updates() {
    let context = RunContext::default();
    context.report_progress("transcribing-audio", None);
    context.timing_stage(Some("converting-notation"));
    assert_eq!(context.progress().unwrap().phase, "transcribing-audio");
    assert_eq!(
        context.current_stage().as_deref(),
        Some("converting-notation")
    );
    context.timing_stage(None);
    assert!(context.current_stage().is_none());
}
