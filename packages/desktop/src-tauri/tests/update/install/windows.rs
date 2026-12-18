use super::*;

#[test]
fn passive_installer_reports_process_conflicts_and_preserves_slashes() {
    let args = [
        "--public-url",
        "https://example.org:3000/path",
        "--home",
        "C:/Ossia",
        "--dev-origin",
        "http://localhost:5173",
    ]
    .map(String::from);
    assert_eq!(
        installer_args(true, &args),
        r#"/P /UPDATE /R /ARGS --public-url "https://example.org:3000/path" --home "C:/Ossia" --dev-origin "http://localhost:5173""#
    );
    assert_eq!(installer_args(true, &[]), "/P /UPDATE /R");
    assert_eq!(installer_args(false, &args), "/P /UPDATE");
}
