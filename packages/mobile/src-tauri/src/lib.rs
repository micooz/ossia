mod commands;
mod error;
mod library;
mod marks;
mod playback;
mod png_export;
mod protocol;
mod source;

// Tauri proxies the mobile development server through its own local origin.
const READER_ORIGIN: &str = if cfg!(mobile) || !cfg!(dev) {
    "tauri://localhost"
} else {
    "http://127.0.0.1:5183"
};

/// Start the standalone reader with local assets and the native score bridge.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default().plugin(
        tauri::plugin::Builder::<tauri::Wry>::new("reader-navigation")
            .on_navigation(|_, url| &url[..url::Position::BeforePath] == READER_ORIGIN)
            .build(),
    );
    #[cfg(target_os = "ios")]
    let builder = builder.plugin(tauri_plugin_ossia_native::init());
    commands::register(builder)
        .run(tauri::generate_context!())
        .expect("failed to run Ossia");
}
