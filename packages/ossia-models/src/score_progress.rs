use serde::{Deserialize, Serialize};

/// Stages reported by the isolated score recognition worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ScorePhase {
    PreparingScorePages,
    LoadingScoreModel,
    RecognizingScore,
    WritingScore,
}

/// A worker stage and optional completed and total page counts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoreProgress {
    pub phase: ScorePhase,
    pub completed: Option<u32>,
    pub total: Option<u32>,
}

/// Environment variable naming the worker's private progress file.
pub const PROGRESS_FILE_ENV: &str = "OSSIA_SCORE_PROGRESS_FILE";

/// Write a score worker progress snapshot when a progress file is configured.
#[cfg(any(feature = "copisteria", feature = "homr"))]
pub fn report(phase: ScorePhase, counts: Option<(u32, u32)>) -> anyhow::Result<()> {
    if let Some(path) = std::env::var_os(PROGRESS_FILE_ENV) {
        let (completed, total) = counts.map_or((None, None), |(c, t)| (Some(c), Some(t)));
        std::fs::write(
            path,
            serde_json::to_vec(&ScoreProgress {
                phase,
                completed,
                total,
            })?,
        )?;
    }
    Ok(())
}
