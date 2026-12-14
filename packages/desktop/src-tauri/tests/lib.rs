use super::*;

#[test]
fn startup_error_message_only_mentions_preferences_when_relevant() {
    let (title, message) = startup_error_message("tray unavailable", None, UiLanguage::ZhCn);
    assert_eq!(title, "Ossia 无法启动");
    assert!(message.contains("tray unavailable"));
    assert!(!message.contains("配置文件"));
    assert!(!message.contains("目录权限"));

    let (_, message) = startup_error_message(
        "invalid preferences",
        Some(std::path::Path::new("/data/preferences.json")),
        UiLanguage::EnUs,
    );
    assert!(message.contains("invalid preferences"));
    assert!(message.contains("Preferences file: /data/preferences.json"));
}
