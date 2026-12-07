use crate::{failure, io_error, AppError, ErrorCode, RunContext};
use quick_xml::{events::Event, Reader};
use std::{collections::BTreeSet, fs, path::Path};

const MAX_INPUT_BYTES: u64 = 128 * 1024 * 1024;

pub(crate) fn unsupported_features(
    xml: &[u8],
    context: &RunContext,
) -> Result<Vec<&'static str>, AppError> {
    let mut reader = Reader::from_reader(xml);
    let mut features = BTreeSet::new();
    loop {
        context.check()?;
        match reader.read_event() {
            Ok(Event::Start(element) | Event::Empty(element)) => {
                let feature = match element.local_name().as_ref() {
                    "articulations" => Some("articulations"),
                    "dynamics" => Some("dynamics"),
                    "pedal" => Some("pedal markings"),
                    "repeat" => Some("repeats"),
                    "slur" => Some("slurs"),
                    _ => None,
                };
                features.extend(feature);
            }
            Ok(Event::Eof) => return Ok(features.into_iter().collect()),
            Ok(_) => {}
            Err(error) => return Err(AppError::invalid(format!("invalid MusicXML: {error}"))),
        }
    }
}

#[cfg(test)]
#[path = "../tests/musicxml_direct.rs"]
mod tests;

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
    let score = music21::musicxml::from_musicxml_for_lilypond(xml)
        .map_err(|error| failure("music21-musicxml", &error.to_string()))?;
    let text = music21::lily::to_lilypond_with_layout(
        &score,
        &music21::lily::LilyOptions::default(),
        ignore_page_layout,
    )
    .map_err(|error| failure("music21-lilypond", &error.to_string()))?;
    fs::write("converted.ly", text).map_err(io_error)
}
