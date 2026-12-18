use super::*;
use ossia_types::{Diagnostic, MusicXmlDiagnostic, MusicXmlWarningKind, Severity};

#[test]
fn export_summary_only_counts_warning_kinds_and_actual_recovery() {
    let mut fields = json!({});
    let warnings = [
        MusicXmlWarningKind::Slur,
        MusicXmlWarningKind::Slur,
        MusicXmlWarningKind::TerminalGrace,
    ]
    .map(|kind| MusicXmlDiagnostic {
        kind,
        diagnostic: Diagnostic {
            message: "private score text".into(),
            severity: Severity::Warning,
            raw_position: None,
            position: None,
        },
    });
    record_musicxml_warnings(&mut fields, &warnings, true);
    assert_eq!(
        fields,
        json!({"warningCount":3,"warningKinds":{"slur":2,"terminal-grace":1},"recoveryApplied":true})
    );
    record_musicxml_warnings(&mut fields, &warnings[2..], true);
    assert_eq!(fields["recoveryApplied"], false);
    record_musicxml_warnings(&mut fields, &[], true);
    assert_eq!(
        fields,
        json!({"warningCount":0,"warningKinds":{},"recoveryApplied":false})
    );
}
