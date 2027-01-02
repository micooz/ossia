#[path = "src/playback/checksums.rs"]
mod checksums;

fn main() {
    checksums::generate();
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "save_marks",
            "sync_marks",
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
