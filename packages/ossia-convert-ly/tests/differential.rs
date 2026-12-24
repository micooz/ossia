//! Run the upstream CLI on temporary copies only. No Scheme is evaluated.
use ossia_convert_ly::{migrate, TARGET};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn official() -> Command {
    let root = PathBuf::from(
        env::var_os("OSSIA_TEST_LILYPOND_ROOT").expect("set OSSIA_TEST_LILYPOND_ROOT"),
    )
    .canonicalize()
    .unwrap();
    let (python, script) = if cfg!(windows) {
        ("bin/python.exe", "bin/convert-ly.py")
    } else {
        ("libexec/python3.14", "libexec/convert-ly")
    };
    let mut cmd = Command::new(root.join(python));
    cmd.args(["-B", "-E"])
        .arg(root.join(script))
        .env("LC_ALL", "C")
        .env("LANGUAGE", "C");
    cmd
}

fn compare(cases: &[(String, String)]) {
    let version = official().arg("--version").output().unwrap();
    assert!(version.status.success());
    let version = [version.stdout, version.stderr].concat();
    assert!(String::from_utf8_lossy(&version).contains(TARGET));
    let mut differences = Vec::new();
    let mut warned = 0;
    let mut stopped = 0;
    for chunk in cases.chunks(64) {
        let dir = tempfile::tempdir().unwrap();
        let mut cmd = official();
        cmd.current_dir(dir.path())
            .args(["--edit", "--current-version"]);
        for (idx, (_, source)) in chunk.iter().enumerate() {
            let name = format!("{idx}.ly");
            fs::write(dir.path().join(&name), source).unwrap();
            cmd.arg(name);
        }
        let result = cmd.output().unwrap();
        let log = String::from_utf8(result.stderr).unwrap();
        // LilyPond prefixes this message with the script basename, which
        // includes the .py extension on Windows.
        let reports: Vec<_> = log.split(": Processing ").skip(1).collect();
        assert_eq!(reports.len(), chunk.len(), "{log}");
        let mut batch_failed = false;
        for (idx, ((name, source), report)) in chunk.iter().zip(reports).enumerate() {
            let expected = fs::read_to_string(dir.path().join(format!("{idx}.ly")))
                .unwrap()
                .replace("\r\n", "\n");
            let failed = report.contains("Error while converting");
            batch_failed |= failed;
            let warning = report.contains("Not smart enough")
                || report.contains("Warning:")
                || report.contains("Identifiers formerly");
            warned += usize::from(warning && !failed);
            stopped += usize::from(failed);
            let result = match migrate(source) {
                Ok(r) => r,
                Err(e) => {
                    differences.push(format!("{name}: {e}"));
                    continue;
                }
            };
            if failed != result.failure.is_some()
                || (!failed && warning == result.warnings.is_empty())
            {
                differences.push(format!(
                    "{name}: expected failure={failed}, warning={warning}, got {:?} {:?}",
                    result.failure, result.warnings
                ));
            }
            if result.source != expected {
                let offset = result
                    .source
                    .chars()
                    .zip(expected.chars())
                    .take_while(|(a, b)| a == b)
                    .count();
                let excerpt = |s: &str| {
                    s.chars()
                        .skip(offset.saturating_sub(24))
                        .take(95)
                        .collect::<String>()
                };
                differences.push(format!(
                    "{name} at {offset}: {:?} vs upstream {:?}",
                    excerpt(&result.source),
                    excerpt(&expected)
                ));
            }
        }
        assert_eq!(result.status.code(), Some(i32::from(batch_failed)), "{log}");
    }
    eprintln!(
        "{} inputs, {warned} with warnings, {stopped} stopped",
        cases.len()
    );
    assert!(
        differences.is_empty(),
        "{} differences\n{}",
        differences.len(),
        differences.join("\n")
    );
}

fn collect(dir: &Path, cases: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if entry.file_type().unwrap().is_dir() {
            collect(&path, cases);
        } else if path.extension().is_some_and(|s| s == "ly") {
            cases.push((
                path.display().to_string(),
                fs::read_to_string(path).unwrap(),
            ));
        }
    }
}

#[test]
#[ignore = "requires the official tool and a local corpus of supported .ly files"]
fn historical_scores() {
    let mut cases = Vec::new();
    collect(
        Path::new(&env::var_os("OSSIA_TEST_CONVERT_LY_CORPUS").unwrap()),
        &mut cases,
    );
    // The upstream regex accepts a commented version or ignores an invalid
    // second declaration. These files are outside Ossia's input contract.
    cases.retain(|(path, source)| {
        if let Err(reason) = ossia_convert_ly::declared_version(source) {
            assert!(migrate(source).is_err());
            eprintln!("Rejected by declaration check: {path}: {reason}");
            return false;
        }
        true
    });
    cases.sort();
    assert!(!cases.is_empty());
    compare(&cases);
}

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT with the locked LilyPond distribution"]
fn official_rules() {
    let catalog = official()
        .args(["--show-rules", "--from", "2.14.0"])
        .output()
        .unwrap();
    assert!(catalog.status.success());
    let catalog = String::from_utf8(catalog.stdout).unwrap();
    let official_versions = catalog
        .lines()
        .filter_map(|line| line.split_once(':'))
        .map(|(key, _)| key)
        .filter(|key| key.starts_with("2."))
        .collect::<Vec<_>>();
    let versions = include_str!("fixtures/rules.txt")
        .lines()
        .map(|line| line.split_whitespace().next().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(official_versions, versions);
    let mut cases = vec![];
    let mut previous = "2.14.0";
    for line in include_str!("fixtures/rules.txt").lines() {
        let (version, body) = line.split_once(' ').unwrap_or((line, "{ c'4 }"));
        // The rule applies strictly after the declared version.
        for from in [previous, version] {
            cases.push((
                format!("{from} to {version}"),
                format!("\\version \"{from}\"\n{body}\n"),
            ));
        }
        previous = version;
    }
    for (from, body) in [
        ("2.14.0", r"#(ly:set-option 'old-relative)"),
        (
            "2.14.2",
            r"\context { \Score tempoWholesPerMinute = #(ly:make-moment 120 8) }",
        ),
        (
            "2.14.2",
            r"\override TextScript #'padding = #2 \times 2/3 { c'8 d' e' }",
        ),
        ("2.14.2", r"\set Timing.baseMoment = #(ly:make-moment 3 8)"),
        (
            "2.16.0",
            r#"\language "english" \language "italiano" \relative { c }"#,
        ),
        (
            "2.16.0",
            r#"\footnote #'(0 . 1) #'TimeSignature "Label" \default"#,
        ),
        ("2.18.0", "custom = \\with { }\n\\new Staff \\custom { c }"),
        ("2.18.0", r"\new Staff \new Voice \RemoveEmptyStaves { c }"),
        ("2.22.0", r"\override Foo.id = \computed"),
        ("2.24.0", r#"fonts = #(make-pango-font-tree "A" "B" "C" 1)"#),
        (
            "2.24.0",
            r#"  fonts = #(set-global-fonts #:factor 2 #:music "A" #:brace "B")"#,
        ),
        (
            "2.24.0",
            r#"\override #'(font-encoding . fetaMusic) { \lookup "noteheads.s2" } \lookup "brace1""#,
        ),
        (
            "2.24.0",
            r"maximumBeamSubdivisionInterval = #unknown ellipsis-direction",
        ),
        ("2.25.23", r"minimumBeamSubdivisionInterval = #unknown"),
        ("2.26.0", r"{ c4 }"),
        ("2.26.0", r#"\set stanza = "1.""#),
        ("2.27.0", r"(ly:book? b)"),
        ("2.27.3", r"ly:chord-name::after-line-breaking"),
        ("2.27.4", r"ledger-positions-function = #'(1 2)"),
        ("2.27.5", r"(ly:stem::pure-height grob start end)"),
        ("2.27.5", r"(define (ly:stem::pure-height x) x)"),
        ("2.27.5", r"\breakAlignInsert a b c \breakAlignInsert x b z"),
        (
            "2.27.5",
            r"\breakAlignInsert a b c / (breakAlignInsert x y z)",
        ),
        ("2.27.5", r"(ly:make-no-callback (foo bar))"),
    ] {
        cases.push((body.into(), format!("\\version \"{from}\"\n{body}\n")));
    }
    cases.push((
        "Sor Op. 35 No. 14".into(),
        include_str!("../../../tests/fixtures/playback/sor-original.ly").into(),
    ));
    compare(&cases);
}
