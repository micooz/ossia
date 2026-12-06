use super::*;

#[test]
fn current_environment_setting_takes_precedence_over_legacy() {
    const CURRENT: &str = "OSSIA_API_TEST_CURRENT_SETTING";
    const LEGACY: &str = "OSSIA_API_TEST_LEGACY_SETTING";
    std::env::remove_var(CURRENT);
    std::env::set_var(LEGACY, "legacy");
    assert_eq!(env_value(CURRENT, LEGACY).unwrap(), "legacy");
    std::env::set_var(CURRENT, "current");
    assert_eq!(env_value(CURRENT, LEGACY).unwrap(), "current");
    std::env::set_var(CURRENT, "");
    assert_eq!(env_value(CURRENT, LEGACY).unwrap(), "");
    std::env::remove_var(CURRENT);
    std::env::remove_var(LEGACY);
}

#[test]
fn token_rejects_line_breaks() {
    assert!(validate_token("secret").is_ok());
    assert!(validate_token("secret\nnext").is_err());
    assert!(validate_token("").is_err());
}

#[test]
fn languages_are_normalized_and_deduplicated() {
    assert_eq!(
        parse_languages(" eng,chi_sim ").unwrap(),
        ["eng", "chi_sim"]
    );
    assert!(parse_languages("eng/chi").is_err());
}

#[test]
fn heap_units_are_mebibytes() {
    assert_eq!(heap_limit("java-options=-Xmx1G"), Some(1024));
    assert_eq!(parse_mebibytes("1g"), Some(1024));
    assert_eq!(parse_mebibytes("1300M"), Some(1300));
    assert_eq!(parse_mebibytes("1048576"), Some(1));
}

#[test]
fn bearer_token_boundaries_and_debug_redaction() {
    for invalid in ["", "a b", "a\tb", "a\rb", "a\nb", "a\u{7f}b"] {
        assert_eq!(
            validate_token(invalid).unwrap_err().code,
            ErrorCode::Unauthorized
        );
    }
    assert!(validate_token(&"a".repeat(4096)).is_ok());
    assert!(validate_token(&"a".repeat(4097)).is_err());
    let config = Config {
        home: "/tmp/ossia-api".into(),
        listen: "127.0.0.1:3212".parse().unwrap(),
        audiveris_bin: "/bin/audiveris".into(),
        audiveris_version: "5.11.0".into(),
        token: "private-token".into(),
        languages: vec!["eng".into()],
        tessdata_dir: "/tmp/tessdata".into(),
        max_upload_bytes: 1,
        max_job_seconds: 1,
        log_limit_bytes: 1,
    };
    let debug = format!("{config:?}");
    assert!(debug.contains("<redacted>"));
    assert!(!debug.contains("private-token"));
}

#[test]
fn language_list_validates_each_component_and_preserves_order() {
    assert_eq!(
        parse_languages("eng+chi_sim,eng,deu-frak").unwrap(),
        ["eng", "chi_sim", "deu-frak"]
    );
    for invalid in ["", "eng,", ",eng", "eng++fra", "../eng", "中文"] {
        assert!(parse_languages(invalid).is_err(), "{invalid:?}");
    }
}

#[test]
fn tessdata_requires_nonempty_regular_files_for_all_languages() {
    let root = tempfile::tempdir().unwrap();
    let languages = vec!["eng".into(), "fra".into()];
    fs::write(root.path().join("eng.traineddata"), b"data").unwrap();
    assert_eq!(
        check_tessdata(root.path(), &languages).unwrap_err().code,
        ErrorCode::RuntimeIncompatible
    );
    fs::write(root.path().join("fra.traineddata"), b"").unwrap();
    assert!(check_tessdata(root.path(), &languages).is_err());
    fs::write(root.path().join("fra.traineddata"), b"data").unwrap();
    assert!(check_tessdata(root.path(), &languages).is_ok());
}

#[test]
fn heap_configuration_enforces_limit_and_requires_valid_setting() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("bin")).unwrap();
    fs::create_dir_all(root.path().join("lib/app")).unwrap();
    let executable = root.path().join("bin/Audiveris");
    fs::write(&executable, b"").unwrap();
    let config = root.path().join("lib/app/Audiveris.cfg");
    for value in ["java-options=-Xmx1300M", "java-options=-Xmx1G"] {
        fs::write(&config, value).unwrap();
        assert!(check_heap_limit(&executable).is_ok());
    }
    for value in [
        "java-options=-Xmx1301M",
        "java-options=-Xmx2G",
        "java-options=-Xmxwrong",
        "",
    ] {
        fs::write(&config, value).unwrap();
        assert_eq!(
            check_heap_limit(&executable).unwrap_err().code,
            ErrorCode::RuntimeIncompatible
        );
    }
}

#[cfg(unix)]
#[test]
fn detects_supported_audiveris_version_from_process_output() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let executable = root.path().join("Audiveris");
    fs::write(&executable, "#!/bin/sh\necho 'Audiveris 5.11.0' >&2\n").unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(detect_audiveris_version(&executable).unwrap(), "5.11.0");
    fs::write(&executable, "#!/bin/sh\necho 'Audiveris 5.10.0'\n").unwrap();
    assert_eq!(
        detect_audiveris_version(&executable).unwrap_err().code,
        ErrorCode::RuntimeIncompatible
    );
    assert_eq!(
        detect_audiveris_version(&root.path().join("missing"))
            .unwrap_err()
            .code,
        ErrorCode::RuntimeIncompatible
    );
}
