use super::{engraved::tick, ONSET_EPSILON_SECONDS};
use crate::{ScoreLayout, SvgObject};
use ossia_types::{
    GeometryPage, PlaybackNote, PlaybackNoteGroup, SampleInstrument, SelectionTarget,
};
use std::collections::{BTreeMap, HashMap, HashSet};

pub(super) type Attack = (PlaybackNote, u64, usize, u8);

pub(super) struct HeadAttack<'a> {
    pub anchor: &'a str,
    pub head: &'a SvgObject,
    pub attack: usize,
    pub group: usize,
}

/// A printed graphic may sound once per pass. Group related heads by the
/// same tick displacement so ornaments never join different visits.
pub(super) type HeadIndex<'a> = HashMap<&'a str, BTreeMap<u64, HeadAttack<'a>>>;

// Repeated piano chords (q) can share a single source anchor across
// separate pitch groups. A merged unison may have no separate attack, but
// every candidate must belong to this piano and the same printed chord.
fn chord_attack(
    candidates: impl Iterator<Item = (usize, usize)>,
    notes: &[Attack],
    printed: &HashSet<u8>,
    pitch: u8,
) -> Option<(usize, usize)> {
    let mut exact = None;
    let mut part = None;
    for (i, group) in candidates {
        let note = &notes[i].0;
        if note.instrument != SampleInstrument::Piano
            || !printed.contains(&note.pitch)
            || part
                .replace(&note.part_id)
                .is_some_and(|other| other != &note.part_id)
        {
            return None;
        }
        if note.pitch == pitch
            && exact
                .replace((i, group))
                .is_some_and(|(other, _)| other != i)
        {
            return None;
        }
    }
    exact
}

/// Index engraved heads only when their group and MIDI attack agree.
pub(super) fn head_attacks<'a>(
    layout: &'a ScoreLayout,
    pages: &'a [GeometryPage],
    groups: &[PlaybackNoteGroup],
    notes: &[Attack],
    ppqn: u64,
    midi_origin: u64,
    visits: &super::repeats::TickOffsets,
) -> HeadIndex<'a> {
    #[cfg(test)]
    tests::BUILDS.set(tests::BUILDS.get() + 1);
    let heads = layout
        .pages
        .iter()
        .flat_map(|page| &page.objects)
        .filter(|object| !object.hit_only && object.note.is_some())
        .filter_map(|object| Some((object.graphic_id.as_deref()?, object)))
        .collect::<HashMap<_, _>>();
    let mut groups_by_anchor = HashMap::<_, Vec<_>>::new();
    for (i, group) in groups.iter().enumerate() {
        for anchor in &group.element_ids {
            groups_by_anchor.entry(anchor.as_str()).or_default().push(i);
        }
    }
    let mut by_attack = HashMap::<_, Vec<_>>::new();
    for (i, (note, tick, ..)) in notes.iter().enumerate() {
        by_attack.entry((*tick, note.pitch)).or_default().push(i);
    }
    pages
        .iter()
        .flat_map(|page| &page.elements)
        .filter_map(|element| {
            let SelectionTarget::Element { element_id } = &element.region.target else {
                return None;
            };
            let groups_for_head = groups_by_anchor.get(element_id.as_str())?;
            Some(element.graphic_ids.iter().map(move |id| {
                (
                    id.as_str(),
                    element_id.as_str(),
                    groups_for_head,
                    &element.graphic_ids,
                )
            }))
        })
        .flatten()
        .filter_map(|(id, anchor, groups_for_head, graphics)| {
            let &head = heads.get(id)?;
            let engraved = head.note.as_ref()?;
            if engraved.pitch.fract() != 0. || !(0. ..=127.).contains(&engraved.pitch) {
                return None;
            }
            let written = tick(engraved, ppqn, midi_origin)?;
            let matches = visits
                .at(written)
                .iter()
                .filter_map(|&offset| {
                    let time = written.checked_add(offset)?;
                    let mut matching = groups_for_head.iter().flat_map(|&i| {
                        let group = &groups[i];
                        let pitch = match group.pitches.as_slice() {
                            [pitch] => Some(*pitch),
                            pitches => pitches
                                .contains(&(engraved.pitch as u8))
                                .then_some(engraved.pitch as u8),
                        };
                        pitch
                            .and_then(|pitch| by_attack.get(&(time, pitch)))
                            .into_iter()
                            .flatten()
                            .copied()
                            .filter(move |&attack| {
                                let (note, ..) = &notes[attack];
                                note.unpitched.is_some() == engraved.unpitched.is_some()
                                    && group.start_seconds.is_some_and(|start| {
                                        (note.start_seconds - start).abs() <= ONSET_EPSILON_SECONDS
                                    })
                                    && group.part_id.as_ref() == Some(&note.part_id)
                            })
                            .map(move |attack| (attack, i))
                    });
                    let first = matching.next()?;
                    let (attack, group) = if matching.clone().any(|(other, _)| other != first.0) {
                        let printed = graphics
                            .iter()
                            .filter_map(|id| {
                                let h = heads.get(id.as_str())?;
                                let n = h.note.as_ref()?;
                                (h.staff_index == head.staff_index
                                    && n.pitch.fract() == 0.
                                    && (0. ..=127.).contains(&n.pitch)
                                    && tick(n, ppqn, midi_origin) == Some(written))
                                .then_some(n.pitch as u8)
                            })
                            .collect();
                        chord_attack(
                            std::iter::once(first).chain(matching),
                            notes,
                            &printed,
                            engraved.pitch as u8,
                        )?
                    } else {
                        first
                    };
                    Some((
                        offset,
                        HeadAttack {
                            anchor,
                            head,
                            attack,
                            group,
                        },
                    ))
                })
                .collect::<BTreeMap<_, _>>();
            (!matches.is_empty()).then_some((id, matches))
        })
        .collect()
}

#[cfg(test)]
#[path = "../../tests/playback/matching.rs"]
mod tests;
