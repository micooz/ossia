//! Managed Audiveris versions shared by the desktop and transcription service.
use std::path::{Path, PathBuf};

/// Compatible releases in preference order. Add a release here when upgrading.
pub const VERSIONS: &[&str] = &["5.11.0"];
/// Release offered for new installations and manual updates.
pub const TARGET_VERSION: &str = VERSIONS[VERSIONS.len() - 1];

/// Supported upstream installer and its expected size and SHA-256.
pub const INSTALLERS: &[(&str, u64, &str)] = &[
    (
        "macosx-arm64.dmg",
        84_929_243,
        "17491af8b6d40153b031dd1f0815e37213f0999ef23f10586af46706e59b2eb6",
    ),
    (
        "macosx-x86_64.dmg",
        87_065_977,
        "11794424c6f1698617836a77d2c5818c46405a3fe7388281c623c4e383fa33cb",
    ),
    (
        "windows-x86_64.msi",
        85_062_430,
        "ac221b0d39a90e32b7f43dbf9f5d5a45ff8b5424076af21b65278955688dac71",
    ),
];

/// Return the newest compatible installed release and its executable.
pub fn installed(home: &Path) -> Option<(&'static str, PathBuf)> {
    installed_from(home, VERSIONS)
}

fn installed_from<'a>(home: &Path, versions: &[&'a str]) -> Option<(&'a str, PathBuf)> {
    versions
        .iter()
        .rev()
        .find_map(|&version| executable(home, version).map(|path| (version, path)))
}

/// Locate the executable of a managed release.
pub fn executable(home: &Path, version: &str) -> Option<PathBuf> {
    let root = crate::model_paths::audiveris(home).join(version);
    #[cfg(target_os = "macos")]
    {
        let path = root.join("Audiveris.app/Contents/MacOS/Audiveris");
        path.is_file().then_some(path)
    }
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        find_windows_executable(&root)
    }
    #[cfg(not(any(
        target_os = "macos",
        all(target_os = "windows", target_arch = "x86_64")
    )))]
    {
        let _ = root;
        None
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
fn find_windows_executable(directory: &Path) -> Option<PathBuf> {
    for entry in std::fs::read_dir(directory).ok()?.flatten() {
        let kind = entry.file_type().ok()?;
        let path = entry.path();
        if kind.is_file() && entry.file_name().eq_ignore_ascii_case("Audiveris.exe") {
            return Some(path);
        }
        if kind.is_dir() {
            if let Some(executable) = find_windows_executable(&path) {
                return Some(executable);
            }
        }
    }
    None
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn keeps_using_old_version_until_new_version_is_installed() {
        let home = tempfile::tempdir().unwrap();
        let versions = ["5.11.0", "5.12.0"];
        let executable = |version: &str| {
            home.path()
                .join("models/omr/audiveris")
                .join(version)
                .join("Audiveris.app/Contents/MacOS/Audiveris")
        };
        for version in versions {
            let path = executable(version);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            if version == "5.11.0" {
                std::fs::write(path, b"old").unwrap();
            }
        }
        assert_eq!(installed_from(home.path(), &versions).unwrap().0, "5.11.0");
        std::fs::write(executable("5.12.0"), b"new").unwrap();
        assert_eq!(installed_from(home.path(), &versions).unwrap().0, "5.12.0");
        assert!(executable("5.11.0").exists());
    }
}
