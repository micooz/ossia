//! Draw notation-only ties without merging attacks in the playback voices.

use super::*;
use crate::notation::Placement;

fn direction(note: &Note) -> &'static str {
    match note.written_ties.placement {
        Some(Placement::Above) => "^",
        Some(Placement::Below) => "_",
        None => "",
    }
}

pub(super) fn ring(note: &Note) -> String {
    format!("{}\\laissezVibrer ", direction(note))
}

struct Endpoint<'a> {
    at: FloatType,
    length: FloatType,
    note: &'a Note,
    voice: &'a str,
}

pub(super) fn overlays(
    part: &Stream,
    staff: &str,
    owners: &HashMap<usize, (String, String)>,
) -> Result<Vec<Item>> {
    let mut endpoints = Vec::new();
    for (at, element) in part.leaves() {
        let notes = match element {
            StreamElement::Note(note) => std::slice::from_ref(note),
            StreamElement::Chord(chord) => chord.notes(),
            _ => continue,
        };
        for note in notes {
            let written = &note.written_ties;
            if note.hidden() || (written.start.is_none() && written.stop.is_none()) {
                continue;
            }
            let (_, voice) = &owners[&(element as *const StreamElement as usize)];
            endpoints.push(Endpoint {
                at,
                length: element.quarter_length(),
                note,
                voice,
            });
        }
    }
    endpoints.sort_by(|a, b| a.at.total_cmp(&b.at));
    let mut pending: HashMap<_, Vec<&Endpoint>> = HashMap::new();
    let mut items = Vec::new();
    for end in &endpoints {
        let note = end.note;
        // Match by sounding pitch (including enharmonic spellings), preferring
        // the same voice when simultaneous unisons have separate endpoints.
        let key = |number| (note.pitch().ps().to_bits(), number);
        if let Some(number) = note.written_ties.stop.as_deref()
            && let Some(starts) = pending.get_mut(&key(number))
            && let Some(index) = starts
                .iter()
                .rposition(|s| s.at < end.at && s.voice == end.voice)
                .or_else(|| starts.iter().rposition(|s| s.at < end.at))
        {
            let start = starts.remove(index);
            // A sounding tie already draws its own arc.
            if !start
                .note
                .tie()
                .is_some_and(|t| matches!(t.tie_type(), TieType::Start | TieType::Continue))
                && end.length > 0.0
            {
                items.push(Item::Text(overlay(staff, start, end)?));
            }
        }
        if let Some(number) = note.written_ties.start.as_deref() {
            pending.entry(key(number)).or_default().push(end);
        }
    }
    Ok(items)
}

// A silent voice spans the exact endpoints, including across voices and
// intervening arpeggio notes. Its noteheads are only anchors for the arc.
fn overlay(staff: &str, start: &Endpoint, end: &Endpoint) -> Result<String> {
    let skip = if start.at > 0.0 {
        format!("s{} ", scaled_duration(start.at)?)
    } else {
        String::new()
    };
    let pitch = |note: &Note| -> Result<String> {
        Ok(format!(
            "{}{}",
            base_name(note.pitch()),
            octave_marks(note.pitch())?
        ))
    };
    Ok(format!(
        r#"\context Staff = {staff} \new Voice \with {{ \remove "Note_performer" }} {{ \hideNotes \autoBeamOff \override NoteColumn.ignore-collision = ##t {skip}{}{}{}~ {}{} }} "#,
        pitch(start.note)?,
        scaled_duration(end.at - start.at)?,
        direction(start.note),
        pitch(end.note)?,
        scaled_duration(end.length)?
    ))
}
