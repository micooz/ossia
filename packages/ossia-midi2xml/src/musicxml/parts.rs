use super::{write_part, KeySignature, TimeSignature};
use crate::{NotationInstrument, QuantizedNote};
use ossia_types::AppError;
use std::fmt::Write;

/// One instrument on a shared notation grid.
pub struct NotationPart<'a> {
    pub notes: &'a [QuantizedNote],
    pub instrument: NotationInstrument,
    /// Optional zero-based staff for each note.
    pub staves: Option<&'a [u8]>,
}

/// Write one or more instrument parts on the same meter and tempo grid.
pub fn write_musicxml_parts(
    parts: &[NotationPart<'_>],
    signatures: &[TimeSignature],
    pickup_ticks: u64,
    title: Option<&str>,
    tempos: &[(u64, f64)],
) -> Result<String, AppError> {
    write_musicxml_parts_with_keys(parts, signatures, pickup_ticks, title, tempos, &[])
}

/// Write parts with bar-aligned key signatures.
pub fn write_musicxml_parts_with_keys(
    parts: &[NotationPart<'_>],
    signatures: &[TimeSignature],
    pickup_ticks: u64,
    title: Option<&str>,
    tempos: &[(u64, f64)],
    keys: &[KeySignature],
) -> Result<String, AppError> {
    if parts.is_empty() {
        return Err(AppError::invalid("a score needs at least one part"));
    }
    // Pad early-ending voices with rests through the last shared bar.
    let score_end = parts
        .iter()
        .flat_map(|part| part.notes)
        .map(|n| n.end_tick)
        .max()
        .unwrap_or(0);
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="4.0">"#,
    );
    if let Some(title) = title {
        let escaped = title
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&apos;");
        write!(xml, "<work><work-title>{escaped}</work-title></work>").unwrap();
    }
    xml.push_str("<part-list>");
    let mut bodies = Vec::with_capacity(parts.len());
    for (index, part) in parts.iter().enumerate() {
        let (definition, body) = write_part(
            part,
            index + 1,
            signatures,
            pickup_ticks,
            if index == 0 { tempos } else { &[] },
            keys,
            score_end,
        )?;
        xml.push_str(&definition);
        bodies.push(body);
    }
    xml.push_str("</part-list>");
    xml.extend(bodies);
    xml.push_str("</score-partwise>");
    Ok(xml)
}
