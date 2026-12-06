use super::*;

#[test]
fn windows_display_paths_use_backslashes() {
    assert_eq!(
        normalize_path(r"\\?\E:/Projects/ossia/.ossia"),
        r"E:\Projects\ossia\.ossia"
    );
    assert_eq!(
        normalize_path(r"E:\Projects/ossia\.ossia"),
        r"E:\Projects\ossia\.ossia"
    );
}
