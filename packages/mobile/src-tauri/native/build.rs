fn main() {
    tauri_plugin::Builder::new(&["scan", "share", "library", "thumbnail"])
        .ios_path("ios")
        .build();
}
