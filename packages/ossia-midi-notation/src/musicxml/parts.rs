use super::{write_part, TimeSignature};
use crate::{NotationInstrument, QuantizedNote};
use ossia_types::AppError;

/// One instrument on a shared notation grid.
pub struct NotationPart<'a> {
    pub notes: &'a [QuantizedNote],
    pub instrument: NotationInstrument,
}

/// Write one or more instrument parts on the same meter and tempo grid.
pub fn write_musicxml_parts(
    parts: &[NotationPart<'_>],
    signatures: &[TimeSignature],
    pickup_ticks: u64,
    title: Option<&str>,
    tempos: &[(u64, f64)],
) -> Result<String, AppError> {
    if parts.is_empty() {
        return Err(AppError::invalid("a score needs at least one part"));
    }
    let mut part_list = String::new();
    let mut bodies = String::new();
    let mut prefix = String::new();
    for (index, part) in parts.iter().enumerate() {
        let xml = write_part(
            part.notes,
            signatures,
            pickup_ticks,
            part.instrument,
            title,
            if index == 0 { tempos } else { &[] },
        )?;
        let list_start = xml.find("<part-list>").unwrap();
        let list_end = xml.find("</part-list>").unwrap();
        if index == 0 {
            prefix.push_str(&xml[..list_start]);
        }
        let id = index + 1;
        part_list.push_str(
            &xml[list_start + "<part-list>".len()..list_end]
                .replace("id=\"P1\"", &format!("id=\"P{id}\""))
                .replace("id=\"I1\"", &format!("id=\"I{id}\"")),
        );
        let body_start = list_end + "</part-list>".len();
        let body_end = xml.find("</score-partwise>").unwrap();
        bodies.push_str(&xml[body_start..body_end].replacen(
            "id=\"P1\"",
            &format!("id=\"P{id}\""),
            1,
        ));
    }
    Ok(format!(
        "{prefix}<part-list>{part_list}</part-list>{bodies}</score-partwise>"
    ))
}
