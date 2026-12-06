use crate::{failure, io_error, AppError, ErrorCode};
use std::{fs, path::Path};

const MAX_INPUT_BYTES: u64 = 128 * 1024 * 1024;

/// Convert the fixed MusicXML file in the worker's private working directory.
///
/// The desktop process invokes this in a supervised child process so malformed
/// or expensive scores cannot block the resident backend's job cancellation.
pub fn run_worker(ignore_page_layout: bool) -> Result<(), AppError> {
    let path = Path::new("input.musicxml");
    let metadata = fs::symlink_metadata(path).map_err(io_error)?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAX_INPUT_BYTES {
        return Err(AppError::invalid("MusicXML input is missing or too large"));
    }
    let bytes = fs::read(path).map_err(io_error)?;
    let xml = std::str::from_utf8(&bytes)
        .map_err(|_| AppError::new(ErrorCode::InvalidEncoding, "MusicXML must be UTF-8"))?;
    let score = music21::musicxml::from_musicxml(xml)
        .map_err(|error| failure("music21-musicxml", &error.to_string()))?;
    let text = music21::lily::to_lilypond_with_layout(
        &score,
        &music21::lily::LilyOptions::default(),
        ignore_page_layout,
    )
    .map_err(|error| failure("music21-lilypond", &error.to_string()))?;
    fs::write("converted.ly", text).map_err(io_error)
}
