use super::check_version;

#[test]
fn checks_only_real_top_level_declarations() {
    for source in [
        "\\version \"2.13.99\"",
        "{ c'1 }",
        "\\version 2.24",
        "\\version \"2.24.0\" \\version \"2.25.0\"",
        "\\version \"2.27.0\"",
    ] {
        assert!(check_version(source, "2.26.0").is_err(), "{source}");
    }
    for source in [
        "\\version \"2.14.0\"",
        "\\version \"2.23.99\"",
        "\\version \"2.24.0\"",
        "\\version \"2.26.0\"",
        "%{ \\version \"2.14.0\" %}\n\\version \"2.24.1\"",
        "title = \"\\\\version 2.14.0\"\n\\version \"2.24.0\"",
    ] {
        assert!(check_version(source, "2.26.0").is_ok(), "{source}");
    }
}
