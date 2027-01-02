//! Keep sound choices local to a downloaded edition.
use super::*;
use ossia_types::{Reverb, SampleInstrument, ScoreSettings};

/// One preference from the reader. Null restores automatic sound or dry playback.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SoundChange {
    Instrument {
        part_id: String,
        value: Option<SampleInstrument>,
    },
    Reverb(Option<Reverb>),
}

impl Library {
    /// Publish settings and their verified audio references together. A failed
    /// download leaves both the open reader and the saved edition untouched.
    pub fn save_sound(
        &self,
        edition: Uuid,
        change: SoundChange,
        progress: impl Fn(usize, usize) + Sync,
    ) -> Result<ScoreSettings, Error> {
        let _download = self.downloads.lock().map_err(|_| Error::Storage)?;
        let audio = self.reader.current_audio(edition)?;
        let mut replacement = None;
        if let SoundChange::Instrument {
            part_id,
            value: Some(id),
        } = &change
            && let Some(timeline) = audio.missing_bank(&self.root, part_id, *id)?
        {
            let record = self
                .records()?
                .into_iter()
                .find(|r| r.folder == edition)
                .ok_or(Error::VersionChanged)?;
            let link = record.connect()?;
            replacement = Some(audio.extend(&self.root, &link, &timeline, *id, progress)?);
        }

        let _writer = self.writer.lock().map_err(|_| Error::Storage)?;
        let mut records = self.records()?;
        let record = records
            .iter_mut()
            .find(|r| r.folder == edition)
            .ok_or(Error::VersionChanged)?;
        let mut old_manifest = None;
        let audio = if let Some(next) = replacement {
            old_manifest = record
                .audio
                .as_ref()
                .map(|hash| record.audio_file(&self.root, hash));
            record.save_audio(&self.root.join(edition.to_string()), &next)?;
            Arc::new(next)
        } else {
            audio
        };
        match change {
            SoundChange::Reverb(reverb) => record.settings.reverb = reverb,
            SoundChange::Instrument { part_id, value } => {
                if let Some(id) = value {
                    record.settings.instruments.insert(part_id, id);
                } else {
                    record.settings.instruments.remove(&part_id);
                }
            }
        }
        record.settings.revision += 1;
        let record = record.clone();
        self.persist(&records)?;
        self.reader.attach_audio(&record, Some(audio))?;
        if let Some(path) = old_manifest {
            let _ = fs::remove_file(path);
        }
        Ok(record.settings)
    }
}

#[cfg(test)]
#[path = "../../tests/library/sounds.rs"]
mod tests;
