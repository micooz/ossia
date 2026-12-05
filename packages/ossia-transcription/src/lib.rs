//! Transcription input validation and shared model adapters.

pub mod audiveris;
pub mod formats;

type Result<T> = std::result::Result<T, ossia_types::AppError>;

/// Local MuScriptor audio transcription adapter.
#[cfg(feature = "muscriptor")]
pub mod muscriptor;

/// Local piano audio transcription adapter.
#[cfg(feature = "muscriptor")]
pub mod mobimml_piano;
