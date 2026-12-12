//! Convert MusicXML text into LilyPond source without filesystem or process access.
//!
//! Archive extraction, validation limits and process supervision are caller
//! responsibilities. The notation model and parser are implementation details.

use std::fmt;

/// Controls how the converter handles the MusicXML source.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Options {
    /// Omit imported page and system breaks.
    pub ignore_page_layout: bool,
}

/// The stage that failed and its diagnostic.
#[derive(Debug)]
pub enum Error {
    /// The input could not be read as a supported MusicXML score.
    Read(String),
    /// The score could not be represented as LilyPond source.
    Write(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(message) | Self::Write(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for Error {}

/// Convert uncompressed UTF-8 MusicXML to LilyPond source.
///
/// # Errors
///
/// Returns a read error for malformed or unsupported MusicXML, or a write
/// error if the parsed score cannot be represented by this converter.
pub fn convert(xml: &str, options: Options) -> Result<String, Error> {
    let score = crate::musicxml::from_musicxml_for_lilypond(xml)
        .map_err(|error| Error::Read(error.to_string()))?;
    crate::lily::to_lilypond_with_layout(
        &score,
        &crate::lily::LilyOptions::default(),
        options.ignore_page_layout,
    )
    .map_err(|error| Error::Write(error.to_string()))
}

#[cfg(test)]
#[path = "../tests/conversion.rs"]
mod tests;
