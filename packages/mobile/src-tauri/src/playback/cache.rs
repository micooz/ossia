//! Content-addressed recordings shared across all downloaded editions.
use super::*;
use std::io::Write;
use tempfile::NamedTempFile;
pub(super) fn read(root: &Path, hash: &ContentHash) -> Option<Vec<u8>> {
    let path = root.join("audio").join(hash.as_str());
    let bytes = fs::read(path).ok()?;
    (ContentHash::of(&bytes) == *hash).then_some(bytes)
}

// Each file commits independently, so another attempt or another score can
// reuse everything that finished before a network or process interruption.
pub(super) fn store(dir: &Path, bytes: &[u8], hash: &ContentHash) -> Result<(), Error> {
    let mut file = NamedTempFile::new_in(dir)?;
    file.write_all(bytes)?;
    file.persist(dir.join(hash.as_str()))
        .map_err(|e| Error::from(e.error))?;
    Ok(())
}

impl Audio {
    pub(crate) fn hashes(&self) -> impl Iterator<Item = &ContentHash> {
        [&self.playback, &self.catalog]
            .into_iter()
            .chain(self.samples.iter().map(|s| &s.hash))
    }

    /// Recheck the actual local data before advertising offline playback.
    pub(crate) fn verify(&self, root: &Path) -> Result<(), Vec<Issue>> {
        let mut issues = Vec::new();
        if read(root, &self.playback).is_none() {
            issues.push(Issue::new(None, Reason::Timeline));
        }
        if read(root, &self.catalog).is_none() {
            issues.push(Issue::new(None, Reason::Damaged));
        }
        for sample in &self.samples {
            let issue = Issue::new(sample.instrument, Reason::Damaged);
            if !issues.contains(&issue) && read(root, &sample.hash).is_none() {
                issues.push(issue);
            }
        }
        if issues.is_empty() {
            Ok(())
        } else {
            Err(issues)
        }
    }

    /// Resolve only exact names from this score, never arbitrary filesystem paths.
    pub(crate) fn resource(&self, root: &Path, name: &str) -> Option<(&'static str, Vec<u8>)> {
        let (mime, hash) = match name {
            "playback.json" => ("application/json", &self.playback),
            "audio/manifest.json" => ("application/json", &self.catalog),
            _ => {
                let digest = name.strip_prefix("audio/")?.strip_suffix(".mp3")?;
                let sample = self.samples.iter().find(|s| s.hash.as_str() == digest)?;
                ("audio/mpeg", &sample.hash)
            }
        };
        Some((mime, read(root, hash)?))
    }
}
