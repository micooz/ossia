use serde::{Deserialize, Serialize};

/// Completed and total model inference windows.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioProgress {
    pub completed: u32,
    pub total: u32,
}

/// Environment variable naming the worker's private progress file.
pub const PROGRESS_FILE_ENV: &str = "OSSIA_AUDIO_PROGRESS_FILE";

#[cfg(feature = "local-audio")]
pub(crate) fn report(completed: usize, total: usize) -> anyhow::Result<()> {
    if let Some(path) = std::env::var_os(PROGRESS_FILE_ENV) {
        let progress = AudioProgress {
            completed: completed.try_into()?,
            total: total.try_into()?,
        };
        std::fs::write(path, serde_json::to_vec(&progress)?)?;
    }
    Ok(())
}
