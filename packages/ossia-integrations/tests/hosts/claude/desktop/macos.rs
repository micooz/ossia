use super::*;

#[test]
fn reads_desktop_version_from_the_app_bundle() {
    let root = tempfile::tempdir().unwrap();
    let contents = root.path().join("Claude.app/Contents");
    fs::create_dir_all(contents.join("MacOS")).unwrap();
    let executable = contents.join("MacOS/Claude");
    let info = plist::Value::Dictionary(plist::Dictionary::from_iter([(
        String::from("CFBundleShortVersionString"),
        plist::Value::String("1.25927.0".into()),
    )]));
    info.to_file_xml(contents.join("Info.plist")).unwrap();
    assert_eq!(app_version(&executable).as_deref(), Some("1.25927.0"));
    assert_eq!(app_version(&root.path().join("missing")), None);
}
