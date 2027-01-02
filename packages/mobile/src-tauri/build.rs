#[path = "src/playback/checksums.rs"]
mod checksums;

fn main() {
    checksums::generate();
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "list_libraries",
            "probe_library",
            "request_pairing",
            "poll_pairing",
            "cancel_pairing",
            "list_remote",
            "import_score",
            "sync_score",
            "storage_bytes",
            "removal_plan",
            "remove_scores",
            "save_marks",
            "sync_marks",
            "quantize_page",
            "first_page",
            "list_scores",
            "open_link",
            "open_saved",
            "reopen_score",
            "refresh_score",
            "prepare_score",
            "save_sound",
            "clean_storage",
            "close_score",
            "verify_scores",
        ]),
    ))
    .expect("build Tauri mobile permissions");
}
