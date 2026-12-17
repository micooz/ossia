//! In-memory MusicXML 4.0 encoding for LilyPond notation events.
use diagnostics::Warnings;
use ossia_score::SourceMap;
use ossia_types::{AppError, ErrorCode};

mod attributes;
mod diagnostics;
mod directions;
mod events;
mod graces;
mod harmony;
mod marks;
mod measures;
mod note_xml;
mod notes;
mod score;
mod slurs;
mod tablature;
mod tuplets;
mod unpitched;
mod write;

#[cfg(test)]
#[path = "../tests/unpitched.rs"]
mod unpitched_tests;

type Result<T> = std::result::Result<T, AppError>;
type Check<'a> = dyn Fn() -> Result<()> + 'a;

/// Maximum length of either the notation stream or the encoded document.
pub const MAX_NOTATION_BYTES: u64 = 32 * 1024 * 1024;

/// LilyPond listeners matching the event schema consumed by this crate.
pub const EXTRACT_ILY: &str = include_str!("../resources/extract.ily");
/// Tablature support included by the extraction script.
pub const TABLATURE_ILY: &str = include_str!("../resources/tablature.ily");

/// Controls how incomplete notation is handled. Strict by default.
#[derive(Clone, Copy, Debug, Default)]
pub struct ExportOptions {
    /// Record unmatched slur endpoints as warnings and omit them from the score.
    pub omit_unpaired_slurs: bool,
}

/// A complete uncompressed MusicXML document and its export diagnostics.
#[derive(Debug)]
pub struct ExportResult {
    /// UTF-8 score-partwise document.
    pub musicxml: Vec<u8>,
    /// Messages also embedded in the document's ossia:export-warning fields.
    pub warnings: Vec<String>,
    /// Source-located warnings for callers displaying or reporting conversion losses.
    pub diagnostics: Vec<ossia_types::MusicXmlDiagnostic>,
}

/// Encode the JSON Lines stream extracted from the supplied LilyPond source.
pub fn convert(source: &str, notation: &str, options: ExportOptions) -> Result<ExportResult> {
    convert_with_check(source, notation, options, || Ok(()))
}

/// Encode events while periodically polling the caller for cancellation or timeout.
/// The first error from the callback is returned unchanged.
pub fn convert_with_check(
    source: &str,
    notation: &str,
    options: ExportOptions,
    check: impl Fn() -> Result<()>,
) -> Result<ExportResult> {
    check()?;
    if notation.len() as u64 > MAX_NOTATION_BYTES {
        return Err(failure(
            "output-limit",
            "invalid or oversized MusicXML event stream",
        ));
    }
    let events = events::Notation::read(notation, source, &check)?;
    let score = score::Score::build(events, source, &check, options.omit_unpaired_slurs)?;
    let musicxml = write::encode(&score, &check)?;
    check()?;
    if musicxml.len() as u64 > MAX_NOTATION_BYTES {
        return Err(failure("output-limit", "MusicXML output exceeds 32 MiB"));
    }
    Ok(ExportResult {
        musicxml,
        warnings: score
            .warnings
            .iter()
            .map(|w| w.diagnostic.message.clone())
            .collect(),
        diagnostics: score.warnings,
    })
}

fn failure(reason: &str, message: &str) -> AppError {
    AppError {
        code: ErrorCode::CompileFailed,
        message: message.into(),
        detail: Some(serde_json::json!({"reason":reason})),
    }
}

fn io_error(error: std::io::Error) -> AppError {
    failure(
        &format!("io-{:?}", error.kind()),
        "MusicXML buffer write failed",
    )
}

fn unsupported(source: &str, location: &[usize], feature: impl std::fmt::Display) -> AppError {
    source_error(
        source,
        location,
        format!("MusicXML export does not support {feature}"),
    )
}

fn source_error(source: &str, location: &[usize], message: String) -> AppError {
    let position = if let [line, column] = location {
        let map = SourceMap::new(source);
        map.display_byte(*line, column.saturating_add(1))
            .and_then(|byte| map.position(byte).ok())
    } else {
        None
    };
    AppError {
        code: ErrorCode::UnsupportedSource,
        message,
        detail: position.map(|position| serde_json::json!({"position": position})),
    }
}

fn invalid_events() -> AppError {
    failure(
        "musicxml-events",
        "invalid or incomplete LilyPond notation events",
    )
}
