use super::*;

#[test]
fn serve_options_are_parsed_and_invalid_commands_are_rejected() {
    let args = Args::try_parse_from([
        "ossia-api",
        "serve",
        "--home",
        "/tmp/api",
        "--listen",
        "127.0.0.1:9000",
    ])
    .unwrap();
    let Command::Serve { home, listen } = args.command;
    assert_eq!(home, Some(PathBuf::from("/tmp/api")));
    assert_eq!(listen.as_deref(), Some("127.0.0.1:9000"));
    assert!(Args::try_parse_from(["ossia-api"]).is_err());
    assert!(Args::try_parse_from(["ossia-api", "unknown"]).is_err());
    assert!(Args::try_parse_from(["ossia-api", "serve", "--unknown"]).is_err());
}
