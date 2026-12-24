use ossia_convert_ly::{migrate, TARGET};

fn current(body: &str) -> String {
    format!("\\version \"{TARGET}\"\n{body}")
}

#[test]
fn triplet() {
    let result = migrate("\\version \"2.14.0\"\n{ \\times 2/3 { c'4 d' e' } }\n").unwrap();
    assert!(result.failure.is_none(), "{result:?}");
    assert_eq!(result.source, current("{ \\tuplet 3/2 { c'4 d' e' } }\n"));
}

#[test]
fn reads_only_consistent_top_level_versions() {
    let (prefix, patch) = TARGET.rsplit_once('.').unwrap();
    let next = patch.parse::<u32>().unwrap() + 1;
    for source in [
        "{ c'4 }",
        "% \\version \"2.14.0\"",
        "%{ \\version \"2.14.0\" %}",
        "\\version \"2.23.7\"\n\\version \"foobar\"",
        "\\version \"2.14.0\" \\version \"2.16.0\"",
        "\\version \"2.14\"",
        "\\version \"2.13.99\"",
        &format!("\\version \"{prefix}.{next}\""),
        "\\version \"2.24.0.1\"",
    ] {
        assert!(migrate(source).is_err(), "{source}");
    }
    let input = concat!(
        "% \\version \"2.26.0\"\r\n",
        "\\version \"2.14.0\"\r\n\\version \"2.14.0\"\n",
        "{ \\times 2/3 { c4 d e } }"
    );
    let migrated = migrate(input).unwrap();
    assert_eq!(
        migrated.source,
        format!(
            "% \\version \"2.26.0\"\n{}",
            current(&current("{ \\tuplet 3/2 { c4 d e } }"))
        )
    );
    assert_eq!(migrate(&migrated.source).unwrap().source, migrated.source);
}

#[test]
fn chains_property_and_duration_rules_in_version_order() {
    let input = r#"\version "2.14.2"
\override Staff.TextScript #'padding = #2
\set Timing.baseMoment = #(ly:make-moment 4 8)
\set Timing.measureLength = #(ly:make-moment 3 8)
\set gridInterval = \musicLength 4..*2/3
\set completionUnit = #ZERO-MOMENT"#;
    let migrated = migrate(input).unwrap();
    assert!(
        migrated.failure.is_none() && migrated.warnings.is_empty(),
        "{migrated:?}"
    );
    assert_eq!(
        migrated.source,
        current(
            r"\override Staff.TextScript.padding = #2
\set Timing.beatBase = #4/8
\set Timing.measureLength = #3/8
\set gridInterval = #7/24
\set completionUnit = 0"
        )
    );
}

#[test]
fn retains_the_last_complete_step_on_failure() {
    let result = migrate(
        "\\version \"2.24.0\"\nellipsis-direction maximumBeamSubdivisionInterval = #unknown",
    )
    .unwrap();
    assert!(result.failure.unwrap().contains("2.25.25"));
    assert_eq!(
        result.source,
        "\\version \"2.25.24\"\nellipsis-direction maximumBeamSubdivisionInterval = #unknown"
    );
    let result = migrate("\\version \"2.14.2\"\n#(ly:set-option 'old-relative)").unwrap();
    assert!(result.failure.unwrap().contains("old-relative"));
    assert!(result.source.contains("2.17.14"));
}

#[test]
fn warns_without_blocking_when_semantics_require_review() {
    let result = migrate("\\version \"2.24.0\"\n\\set subdivideBeams = ##t").unwrap();
    assert!(result.failure.is_none());
    assert!(result
        .warnings
        .iter()
        .any(|s| s.contains("subdivideBeams") && s.contains("2.25.8")));
    assert!(result.source.contains(TARGET));
}

#[test]
fn rejects_unrepresentable_rationals_and_checks_cancellation() {
    for value in [
        "1*3/0",
        "0",
        "999999999999999999999999999999999999999999",
        &format!("8{}", ".".repeat(130)),
    ] {
        let source = format!("\\version \"2.24.0\"\nbaseMoment = \\musicLength {value}");
        assert!(migrate(&source).unwrap().failure.is_some(), "{value}");
    }
    let mut count = 0;
    let result = ossia_convert_ly::migrate_with_cancel("\\version \"2.14.0\"", || {
        count += 1;
        count == 4
    });
    assert!(result.unwrap_err().contains("cancelled"));
}

#[test]
fn scheme_exporters_do_not_leak_between_scores() {
    let first =
        migrate("\\version \"2.14.0\"\n#(define (chant x) (ly:export x)) #(chant x)").unwrap();
    assert!(first.source.contains("$(chant x)"));
    let second = migrate("\\version \"2.14.0\"\n#(chant x)").unwrap();
    assert!(second.source.contains("#(chant x)"));
}
