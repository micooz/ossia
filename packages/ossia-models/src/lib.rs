//! Shared model adapters, input preprocessing, execution and output validation.
//! Service selection, job management and model installation belong to callers.

pub mod audiveris;
pub mod formats;
pub mod musicxml;

/// Progress messages exchanged with the local audio worker.
pub mod audio_progress;

/// Progress messages exchanged with the local score recognition worker.
pub mod score_progress;

/// Native ONNX inference for the Copisteria symbol detector.
#[cfg(feature = "copisteria")]
pub mod copisteria;

/// Local homr score transcription.
#[cfg(feature = "homr")]
pub mod homr;

/// Real-ESRGAN image enhancement adapter.
#[cfg(feature = "image-enhancement")]
pub mod realesrgan;

#[cfg(feature = "local-audio")]
mod audio;

#[cfg(feature = "local-audio")]
mod stft;

type Result<T> = std::result::Result<T, ossia_types::AppError>;

/// Local MuScriptor audio transcription adapter.
#[cfg(feature = "local-audio")]
pub mod muscriptor;

/// Dettato multi-instrument transcription and track grouping.
#[cfg(feature = "local-audio")]
pub mod dettato;

/// Local piano audio transcription adapter.
#[cfg(feature = "local-audio")]
pub mod mobimml_piano;

/// Beat This! audio feature and beat activation inference.
#[cfg(feature = "local-audio")]
pub mod beat_this;

/// DuET performance MIDI interpretation and score inference.
#[cfg(feature = "local-audio")]
pub mod duet;

/// Local SCNet 4-stem music source separation adapter.
#[cfg(feature = "local-audio")]
pub mod scnet;

/// Local Transkun v2 piano audio transcription adapter.
#[cfg(feature = "local-audio")]
pub mod transkun;

/// Local Spotify Basic Pitch general-purpose audio transcription adapter.
#[cfg(feature = "local-audio")]
pub mod basic_pitch;

/// Local ROSVOT singing voice melody transcription adapter.
#[cfg(feature = "local-audio")]
pub mod rosvot;
