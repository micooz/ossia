use std::process::Command;

/// Provenance used by the updater's "only release builds replace themselves" rule.
fn build_stamp() -> String {
    if let Ok(stamp) = std::env::var("OSSIA_BUILD_STAMP") {
        let stamp = stamp.trim();
        if !stamp.is_empty() {
            return stamp.to_string();
        }
    }
    if let Some(tag) = git_output(["describe", "--tags", "--exact-match"]) {
        return tag;
    }
    if let Some(stamp) = git_output(["describe", "--tags", "--always", "--dirty"])
        .filter(|stamp| stamp.contains("-g") || stamp.ends_with("-dirty"))
    {
        return stamp;
    }
    format!(
        "{}-untagged",
        std::env::var("CARGO_PKG_VERSION").unwrap_or_default()
    )
}

fn git_output<const N: usize>(args: [&str; N]) -> Option<String> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8(output.stdout).ok()?.trim().to_string();
    (!value.is_empty()).then_some(value)
}

fn main() {
    // The Windows ORT archive includes DirectML even for CPU sessions.
    // Resolve it only on first use so older Windows can start every role.
    if std::env::var("TARGET").as_deref() == Ok("x86_64-pc-windows-msvc") {
        println!("cargo:rustc-link-arg-bin=ossia-desktop=/DELAYLOAD:DirectML.dll");
        println!("cargo:rustc-link-arg-bin=ossia-desktop=delayimp.lib");
    }
    println!("cargo:rerun-if-env-changed=OSSIA_BUILD_STAMP");
    println!("cargo:rerun-if-changed=icons/icon.icns");
    println!("cargo:rerun-if-changed=icons/32x32.png");
    let git = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.git");
    for file in ["HEAD", "refs/heads", "refs/tags", "packed-refs"] {
        println!("cargo:rerun-if-changed={}", git.join(file).display());
    }
    println!("cargo:rustc-env=OSSIA_BUILD_STAMP={}", build_stamp());
    #[cfg(feature = "gui")]
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "management_status",
            "management_take_website_score",
            "management_skills_state",
            "management_skills_change",
            "management_open_data_directory",
            "management_open_log_directory",
            "management_export_diagnostics",
            "management_open_service",
            "management_start",
            "management_stop",
            "management_doctor",
            "management_agents_state",
            "management_agent_manual_integration",
            "management_agents_change",
            "management_agents_forget",
            "management_preferences",
            "management_preferences_change",
            "management_muscriptor_status",
            "management_realesrgan_status",
            "management_realesrgan_set_enabled",
            "management_realesrgan_set_model",
            "management_realesrgan_delete",
            "management_realesrgan_update",
            "management_realesrgan_cancel",
            "management_mobimml_piano_status",
            "management_mobimml_piano_set_enabled",
            "management_mobimml_piano_cancel",
            "management_mobimml_piano_delete",
            "management_mobimml_piano_reinstall",
            "management_mobimml_piano_update",
            "management_sounds",
            "management_sound_change",
            "management_sound_preview",
            "management_beat_this_status",
            "management_beat_this_set_enabled",
            "management_beat_this_delete",
            "management_beat_this_update",
            "management_beat_this_cancel",
            "management_duet_status",
            "management_dettato_status",
            "management_scnet_status",
            "management_transkun_status",
            "management_basic_pitch_status",
            "management_rosvot_status",
            "management_duet_set_enabled",
            "management_dettato_set_enabled",
            "management_scnet_set_enabled",
            "management_transkun_set_enabled",
            "management_basic_pitch_set_enabled",
            "management_rosvot_set_enabled",
            "management_duet_delete",
            "management_dettato_delete",
            "management_scnet_delete",
            "management_transkun_delete",
            "management_basic_pitch_delete",
            "management_rosvot_delete",
            "management_duet_update",
            "management_dettato_update",
            "management_scnet_update",
            "management_transkun_update",
            "management_basic_pitch_update",
            "management_rosvot_update",
            "management_duet_cancel",
            "management_dettato_cancel",
            "management_scnet_cancel",
            "management_transkun_cancel",
            "management_basic_pitch_cancel",
            "management_rosvot_cancel",
            "management_copisteria_status",
            "management_copisteria_set_enabled",
            "management_copisteria_cancel",
            "management_copisteria_delete",
            "management_copisteria_reinstall",
            "management_copisteria_update",
            "management_homr_status",
            "management_homr_set_enabled",
            "management_homr_cancel",
            "management_homr_delete",
            "management_homr_reinstall",
            "management_homr_update",
            "management_muscriptor_set_enabled",
            "management_muscriptor_set_model",
            "management_muscriptor_cancel_download",
            "management_muscriptor_delete",
            "management_muscriptor_reinstall",
            "management_muscriptor_update",
            "management_audiveris_install_status",
            "management_audiveris_set_enabled",
            "management_audiveris_update",
            "management_audiveris_cancel",
            "management_audiveris_delete",
            "management_audiveris_languages_status",
            "management_audiveris_language_set_enabled",
            "management_audiveris_language_update",
            "management_audiveris_language_cancel",
            "management_audiveris_language_delete",
            "management_autostart_set",
            "management_lan",
            "management_storage_status",
            "management_storage_cleanup",
            "management_drop_score",
            "management_score_copy",
            "management_scores",
            "management_archived_scores",
            "management_score_preview",
            "management_rename_score",
            "management_archive_score",
            "management_restore_score",
            "management_delete_score",
            "management_open_score",
            "update_state",
            "update_check",
            "update_cancel",
            "release_notes",
            "update_apply",
            "update_token_set",
            "get_community_channels",
            "refresh_community_channels",
            "get_community_qrcode",
            "open_external_url",
        ]),
    ))
    .expect("build Tauri management permissions");
}
