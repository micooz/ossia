//! Keep overlapping voices separate and complete tuplets on one voice.

use super::{triplets, Chord, NotationInstrument, QuantizedNote};
use ossia_types::AppError;

pub(super) fn allocate(
    notes: &[QuantizedNote],
    instrument: NotationInstrument,
    staves: Option<&[u8]>,
) -> Result<[Vec<Vec<Chord>>; 2], AppError> {
    let follow_lines = instrument == NotationInstrument::Piano
        && notes.iter().any(|note| note.piano_staff.is_some());
    let mut sorted: Vec<_> = notes
        .iter()
        .enumerate()
        .map(|(index, note)| (*note, staves.map(|s| s[index])))
        .collect();
    // Keep sustained notes first so a simultaneous triplet can start a
    // separate voice without splitting the long note into tied pieces.
    sorted.sort_by_key(|(note, staff)| {
        (
            note.start_tick,
            *staff,
            triplets::kind(note.end_tick - note.start_tick).is_some(),
            note.pitch,
            note.end_tick,
        )
    });
    let mut groups: [Vec<Chord>; 2] = [Vec::new(), Vec::new()];
    for (note, assigned_staff) in sorted {
        let staff = assigned_staff.map(usize::from).unwrap_or_else(|| {
            if instrument == NotationInstrument::Piano {
                usize::from(note.staff_index())
            } else {
                0
            }
        });
        if let Some(chord) = groups[staff].last_mut().filter(|chord| {
            let step = note.end_tick - note.start_tick;
            chord.start_tick == note.start_tick
                && !(triplets::kind(step).is_some()
                    && chord
                        .pitches
                        .iter()
                        .all(|(_, end)| *end - chord.start_tick >= 3 * step))
        }) {
            chord.staccato &= note.staccato && chord.end_tick == note.end_tick;
            chord.end_tick = chord.end_tick.max(note.end_tick);
            chord.pitches.push((note.pitch, note.end_tick));
            continue;
        }
        groups[staff].push(Chord {
            start_tick: note.start_tick,
            end_tick: note.end_tick,
            pitches: vec![(note.pitch, note.end_tick)],
            staccato: note.staccato,
            triplet: None,
        });
    }
    let mut voices: [Vec<Vec<Chord>>; 2] = [Vec::new(), Vec::new()];
    for (staff, mut groups) in groups.into_iter().enumerate() {
        triplets::mark(&mut groups)?;
        let mut chords = groups.into_iter();
        while let Some(chord) = chords.next() {
            // A free lower-numbered voice may just have stopped. Prefer
            // a touching continuation by step on the same melodic line.
            let available = voices[staff]
                .iter()
                .enumerate()
                .filter_map(|(index, voice)| {
                    let prior = voice.last()?;
                    if prior.end_tick > chord.start_tick {
                        return None;
                    }
                    let distance = if follow_lines
                        && prior.end_tick == chord.start_tick
                        && prior.pitches.len() == 1
                        && chord.pitches.len() == 1
                    {
                        prior.pitches[0].0.abs_diff(chord.pitches[0].0).min(6)
                    } else {
                        6
                    };
                    Some((distance, index))
                })
                .min()
                .map(|(_, index)| index);
            let voice = available.unwrap_or_else(|| {
                voices[staff].push(Vec::new());
                voices[staff].len() - 1
            });
            let triplet = chord.triplet.is_some();
            voices[staff][voice].push(chord);
            if triplet {
                // A sustained voice can become available mid-group.
                voices[staff][voice].extend(chords.by_ref().take(2));
            }
        }
    }
    Ok(voices)
}
