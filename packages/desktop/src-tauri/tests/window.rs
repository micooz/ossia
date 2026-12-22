use super::management_navigation;
use tauri::Url;

#[test]
fn management_allows_only_the_configured_page_and_its_reloads() {
    let dev = Url::parse("http://127.0.0.1:5173/main.html").unwrap();
    assert!(management_navigation(&dev, Some(&dev)));
    assert!(!management_navigation(&dev, None));
    for address in [
        "tauri://localhost/main.html",
        "http://tauri.localhost/main.html",
        "https://tauri.localhost/main.html",
    ] {
        assert!(management_navigation(&Url::parse(address).unwrap(), None));
    }
    for address in [
        "data:image/svg+xml,%3Csvg%2F%3E",
        "file:///tmp/preview.svg",
        "blob:http://localhost/preview",
        "http://192.168.1.20:3211/main.html",
        "http://127.0.0.1:5173/preview.svg",
        "tauri://localhost/index.html",
    ] {
        let url = Url::parse(address).unwrap();
        assert!(!management_navigation(&url, Some(&dev)), "{address}");
        assert!(!management_navigation(&url, None), "{address}");
    }
}
