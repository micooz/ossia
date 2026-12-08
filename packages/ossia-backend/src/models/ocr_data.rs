//! Supported Tesseract language data releases.
use ossia_types::AudiverisLanguage;
use std::path::{Path, PathBuf};

/// A compatible tessdata release and its verified language files.
pub struct Release {
    pub version: &'static str,
    pub english: (u64, &'static str),
    pub chinese: (u64, &'static str),
}

/// Releases in preference order; append a release when updating language data.
pub const RELEASES: &[Release] = &[Release {
    version: "4.1.0",
    english: (
        23_466_654,
        "daa0c97d651c19fba3b25e81317cd697e9908c8208090c94c3905381c23fc047",
    ),
    chinese: (
        44_366_093,
        "fc05d89ab31d8b4e226910f16a8bcbf78e43bae3e2580bb5feefd052efdab363",
    ),
}];

/// The release offered for new downloads and manual updates.
pub fn target() -> &'static Release {
    &RELEASES[RELEASES.len() - 1]
}

/// Tesseract's language code.
pub fn code(language: AudiverisLanguage) -> &'static str {
    match language {
        AudiverisLanguage::Eng => "eng",
        AudiverisLanguage::ChiSim => "chi_sim",
    }
}

/// Expected byte length and SHA-256 of a language file.
pub fn metadata(release: &Release, language: AudiverisLanguage) -> (u64, &'static str) {
    match language {
        AudiverisLanguage::Eng => release.english,
        AudiverisLanguage::ChiSim => release.chinese,
    }
}

/// Location used by Audiveris for managed language data.
pub fn path(home: &Path, language: AudiverisLanguage) -> PathBuf {
    crate::model_paths::tessdata(home).join(format!("{}.traineddata", code(language)))
}

/// Whether the file has the length of a supported release.
pub fn installed(home: &Path, language: AudiverisLanguage) -> bool {
    std::fs::metadata(path(home, language)).is_ok_and(|file| {
        file.is_file()
            && RELEASES
                .iter()
                .any(|release| metadata(release, language).0 == file.len())
    })
}

/// Identify a language data release by its size and checksum.
pub fn version_from(
    home: &Path,
    language: AudiverisLanguage,
    releases: &'static [Release],
) -> Option<&'static str> {
    use sha2::{Digest, Sha256};
    use std::{fs, io::Read};
    let mut file = fs::File::open(path(home, language)).ok()?;
    let size = file.metadata().ok()?.len();
    if !releases
        .iter()
        .any(|release| metadata(release, language).0 == size)
    {
        return None;
    }
    let mut hash = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let count = file.read(&mut buffer).ok()?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
    }
    let digest: String = hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    releases
        .iter()
        .rev()
        .find(|release| metadata(release, language) == (size, digest.as_str()))
        .map(|release| release.version)
}
