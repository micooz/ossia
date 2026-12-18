use crate::{failure, io_error, AppError, ErrorCode, RunContext};
use quick_xml::{events::Event, Reader};
use std::{collections::BTreeSet, fs, path::Path};

const MAX_INPUT_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Default)]
pub(crate) struct Preflight {
    pub overfull: Vec<String>,
    pub parts: usize,
    pub measures: usize,
    pub notes: usize,
}

/// Count pitched and percussion notes while checking the encoded timeline.
pub(crate) fn preflight(xml: &[u8], context: &RunContext) -> Result<Preflight, AppError> {
    let mut summary = Preflight::default();
    let mut bars = 0;
    let mut reader = Reader::from_reader(xml);
    let mut stack: Vec<String> = Vec::new();
    let (mut divisions, mut beats, mut beat_type) = (0_i64, 0_i64, 0_i64);
    let mut beat_components = 0;
    let (mut cursor, mut maximum, mut duration) = (0_i64, 0_i64, 0_i64);
    let mut chord = false;
    let mut comparable = true;
    let mut measure = String::new();
    let found = &mut summary.overfull;
    loop {
        context.check()?;
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                let tag = element.local_name().as_ref().to_owned();
                match tag.as_str() {
                    "part" => {
                        summary.parts += 1;
                        bars = 0;
                        divisions = 0;
                        beats = 0;
                        beat_type = 0;
                        beat_components = 0;
                    }
                    "measure" => {
                        bars += 1;
                        summary.measures = summary.measures.max(bars);
                        cursor = 0;
                        maximum = 0;
                        comparable = true;
                        measure = element
                            .attributes()
                            .flatten()
                            .find(|a| a.key.local_name().as_ref() == "number")
                            .map(|a| a.value.to_string())
                            .unwrap_or_else(|| "?".into());
                    }
                    "pitch" | "unpitched" => summary.notes += 1,
                    "note" => {
                        duration = 0;
                        chord = false;
                    }
                    "time" => {
                        if cursor != 0 || maximum != 0 {
                            comparable = false;
                        }
                        beats = 0;
                        beat_type = 0;
                        beat_components = 0;
                    }
                    "backup" | "forward" => duration = 0,
                    "chord" => chord = true,
                    _ => {}
                }
                stack.push(tag);
            }
            Ok(Event::Empty(element)) if element.local_name().as_ref() == "chord" => chord = true,
            Ok(Event::Text(value)) => {
                if let Ok(value) = value.as_ref().trim().parse::<i64>() {
                    match stack.last().map(String::as_str) {
                        Some("divisions") => {
                            if (cursor != 0 || maximum != 0) && divisions != value {
                                comparable = false;
                            }
                            divisions = value;
                        }
                        Some("beats") => {
                            beats = value;
                            beat_components += 1;
                        }
                        Some("beat-type") => beat_type = value,
                        Some("duration") => duration = value.max(0),
                        _ => {}
                    }
                }
            }
            Ok(Event::End(element)) => {
                match element.local_name().as_ref() {
                    "note" if !chord => cursor = cursor.saturating_add(duration),
                    "backup" => cursor = cursor.saturating_sub(duration),
                    "forward" => cursor = cursor.saturating_add(duration),
                    "measure"
                        if comparable
                            && divisions > 0
                            && beats > 0
                            && beat_type > 0
                            && beat_components == 1
                            && found.len() < 8
                            && maximum.saturating_mul(beat_type)
                                > divisions.saturating_mul(beats).saturating_mul(4) =>
                    {
                        found.push(measure.clone())
                    }
                    _ => {}
                }
                maximum = maximum.max(cursor);
                stack.pop();
            }
            Ok(Event::Eof) => return Ok(summary),
            Ok(_) => {}
            Err(error) => return Err(AppError::invalid(format!("invalid MusicXML: {error}"))),
        }
    }
}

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
                    "non-arpeggiate" => Some("arpeggio brackets"),
                    "arpeggiate"
                        if element.attributes().flatten().any(|attribute| {
                            matches!(attribute.key.local_name().as_ref(), "direction" | "number")
                        }) =>
                    {
                        Some("directed or cross-staff arpeggios")
                    }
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

pub(crate) fn decode_input(input: &[u8]) -> Result<std::borrow::Cow<'_, str>, AppError> {
    ossia_musicxml2ly::decode_musicxml(input)
        .map_err(|error| AppError::new(ErrorCode::InvalidEncoding, error.to_string()))
}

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
    let xml = decode_input(&bytes)?;
    let options = ossia_musicxml2ly::Options { ignore_page_layout };
    let result =
        ossia_musicxml2ly::convert_with_diagnostics(&xml, options).map_err(
            |error| match error {
                ossia_musicxml2ly::Error::Read(message) => failure("ossia-musicxml", &message),
                ossia_musicxml2ly::Error::Write(message) => failure("ossia-lilypond", &message),
            },
        )?;
    // The supervisor incorporates worker warnings into the import loss report.
    for diagnostic in result.diagnostics.iter().take(8) {
        eprintln!("warning: {diagnostic}");
    }
    if result.diagnostics.len() > 8 {
        eprintln!(
            "warning: {} additional MusicXML diagnostics",
            result.diagnostics.len() - 8
        );
    }
    fs::write("converted.ly", result.source).map_err(io_error)
}

#[cfg(test)]
#[path = "../tests/musicxml_direct/drum_import.rs"]
mod drum_import;
