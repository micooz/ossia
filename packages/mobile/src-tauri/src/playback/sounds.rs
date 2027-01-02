//! Extend an edition's local catalog without replacing its original timeline.
use super::*;

fn bank_error(reason: Reason) -> Error {
    match reason {
        Reason::Missing => Error::SoundMissing,
        Reason::Disabled => Error::SoundDisabled,
        Reason::Interrupted => Error::Interrupted,
        Reason::SourceChanged => Error::SourceChanged,
        Reason::Storage => Error::Storage,
        Reason::NoSpace => Error::NoSpace,
        Reason::Damaged | Reason::Timeline => Error::Corrupt,
    }
}

impl Audio {
    /// Check the requested part against this edition before contacting its source.
    pub(crate) fn missing_bank(
        &self,
        root: &Path,
        part: &str,
        instrument: SampleInstrument,
    ) -> Result<Option<ScorePlayback>, Error> {
        let bytes = read(root, &self.playback).ok_or(Error::Corrupt)?;
        let timeline: ScorePlayback = serde_json::from_slice(&bytes).map_err(|_| Error::Corrupt)?;
        if !timeline
            .parts
            .iter()
            .any(|p| p.id == part && p.instrument.compatible_with(instrument))
        {
            return Err(Error::Invalid);
        }
        if self.samples.iter().any(|s| s.instrument == instrument) {
            return Ok(None);
        }
        Ok(Some(timeline))
    }

    /// Add the new bank alongside existing ones so playback, old selections
    /// and the automatic assignment remain available until and after commit.
    pub(crate) fn extend(
        &self,
        root: &Path,
        link: &Link,
        timeline: &ScorePlayback,
        instrument: SampleInstrument,
        progress: impl Fn(usize, usize) + Sync,
    ) -> Result<Self, Error> {
        let get = link.requests(Duration::from_secs(300))?;
        self.extend_with(root, link, timeline, instrument, progress, get)
    }

    fn extend_with(
        &self,
        root: &Path,
        link: &Link,
        timeline: &ScorePlayback,
        instrument: SampleInstrument,
        progress: impl Fn(usize, usize) + Sync,
        get: impl Fn(String, u64) -> Result<Vec<u8>, Error> + Sync,
    ) -> Result<Self, Error> {
        let bytes = read(root, &self.catalog).ok_or(Error::Corrupt)?;
        let mut catalog: Value = serde_json::from_slice(&bytes).map_err(|_| Error::Corrupt)?;
        let base = link.audio_base();
        let data = get(format!("{base}manifest.json"), 4 * MIB)?;
        let mut remote: Value = serde_json::from_slice(&data).map_err(|_| Error::Corrupt)?;
        if remote["version"] != 1 || !remote["instruments"].is_object() {
            return Err(Error::Corrupt);
        }
        let key = instrument.catalog_key();
        let mut downloads = Vec::new();
        catalog["instruments"][key] = link
            .bank(
                remote["instruments"][key].take(),
                instrument,
                timeline,
                &base,
                &mut downloads,
            )
            .map_err(bank_error)?;
        download_samples(root, &downloads, progress, get)
            .map_err(|issue| bank_error(issue.reason))?;
        let bytes = serde_json::to_vec(&catalog).map_err(|_| Error::Corrupt)?;
        let mut next = self.clone();
        next.catalog = ContentHash::of(&bytes);
        store(&root.join("audio"), &bytes, &next.catalog)?;
        next.samples.extend(downloads.into_iter().map(|d| d.sample));
        Ok(next)
    }
}

#[cfg(test)]
#[path = "../../tests/playback/sounds.rs"]
mod tests;
