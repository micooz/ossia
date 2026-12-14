//! Platform support shared by local ONNX audio models.

/// Whether the bundled local audio workers are available on this platform.
pub fn supported() -> bool {
    cfg!(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "windows", target_arch = "x86_64")
    ))
}

use std::path::{Path, PathBuf};

/// A compatible managed export.
pub struct Release {
    pub repository: &'static str,
    pub revision: &'static str,
    pub files: &'static [(&'static str, u64, &'static str)],
}

/// A set of compatible multi-file audio model releases, oldest first.
#[derive(Clone, Copy)]
pub struct Bundle {
    pub id: &'static str,
    pub releases: &'static [Release],
}

impl Bundle {
    pub fn target(self) -> &'static Release {
        &self.releases[self.releases.len() - 1]
    }

    pub fn release_dir(self, home: &Path, release: &Release) -> PathBuf {
        crate::model_paths::audio(home, self.id).join(release.revision)
    }

    pub fn installed_release(self, home: &Path) -> Option<&'static Release> {
        if !supported() {
            return None;
        }
        self.releases.iter().rev().find(|release| {
            let dir = self.release_dir(home, release);
            release.files.iter().all(|(name, size, _)| {
                std::fs::metadata(dir.join(name)).is_ok_and(|m| m.is_file() && m.len() == *size)
            })
        })
    }
}
