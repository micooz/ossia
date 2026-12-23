use super::engraved::moment_ticks;
use super::matching::{Attack, HeadAttack, HeadIndex};
use super::timing::seconds_at;
use super::{MidiFile, ScoreIndex, ScoreLayout, ONSET_EPSILON_SECONDS};
use crate::{SvgObject, TokenKind};
use ossia_types::PlaybackNote;
use std::collections::{HashMap, HashSet};

const PULSE_SECONDS: f64 = 0.065;
const MAX_ARPEGGIO_STEP: f64 = 0.025;

pub(super) fn midi_is_articulated(index: &ScoreIndex) -> bool {
    crate::tokenize(index.source())
        .iter()
        .any(|token| token.kind == TokenKind::Cmd && token.raw == "\\articulate")
}

fn owners<'a, 'b>(
    ornament: &SvgObject,
    attacks: &'b HeadIndex<'a>,
    offset: u64,
) -> Option<Vec<&'b HeadAttack<'a>>> {
    let mut found = Vec::new();
    let mut used = HashSet::new();
    for graphic in &ornament.owners {
        let owner = attacks.get(graphic.as_str())?.get(&offset)?;
        if owner.head.note.as_ref()?.grace_numerator != 0 {
            return None;
        }
        if used.insert(owner.attack) {
            found.push(owner);
        }
    }
    Some(found)
}

fn script(
    name: &str,
    owner: &HeadAttack<'_>,
    original: &PlaybackNote,
    window: f64,
) -> Option<Vec<PlaybackNote>> {
    let (lower, upper) = owner.head.ornament.as_deref()?.split_once(',')?;
    let neighbor = |delta: &str| {
        let pitch = f64::from(original.pitch) + delta.parse::<f64>().ok()?;
        (pitch.fract() == 0. && (0. ..=127.).contains(&pitch)).then_some(pitch as u8)
    };

    let trill;
    let (pattern, lengthened) = match name {
        "prallmordent" => (b"UPUPLP".as_slice(), None),
        "prallprall" => (b"UPUPUP".as_slice(), None),
        "downprall" => (b"UPUP".as_slice(), Some(0)),
        "prallup" => (b"UPUPUP".as_slice(), Some(4)),
        "turn" => (b"UPLP".as_slice(), None),
        "reverseturn" => (b"LPUP".as_slice(), None),
        "mordent" => (b"PLP".as_slice(), None),
        "prall" => (b"UPUP".as_slice(), None),
        "trill" => {
            let pairs = (window / (2. * PULSE_SECONDS)).floor().clamp(1., 512.) as usize;
            trill = b"UP".repeat(pairs);
            (trill.as_slice(), None)
        }
        _ => return None,
    };
    let pulse =
        PULSE_SECONDS.min(window / (pattern.len() + usize::from(lengthened.is_some())) as f64);
    if pulse <= ONSET_EPSILON_SECONDS {
        return None;
    }
    let mut offset = 0.;
    pattern
        .iter()
        .enumerate()
        .map(|(i, step)| {
            let pitch = match step {
                b'U' => neighbor(upper)?,
                b'L' => neighbor(lower)?,
                _ => original.pitch,
            };
            let duration = if i + 1 == pattern.len() {
                original.duration_seconds - offset
            } else {
                pulse * if lengthened == Some(i) { 2. } else { 1. }
            };
            let note = PlaybackNote {
                pitch,
                start_seconds: original.start_seconds + offset,
                duration_seconds: duration,
                ornament_anchor: Some(owner.anchor.to_owned()),
                ..original.clone()
            };
            offset += duration;
            Some(note)
        })
        .collect()
}

fn arpeggio(
    direction: &str,
    mut owners: Vec<&HeadAttack<'_>>,
    notes: &[Attack],
) -> Option<Vec<(usize, Vec<PlaybackNote>)>> {
    let first = owners.first()?.attack;
    if owners.len() < 2
        || owners
            .iter()
            .any(|owner| notes[owner.attack].1 != notes[first].1)
    {
        return None;
    }
    owners.sort_by_key(|owner| notes[owner.attack].0.pitch);
    if direction == "down" {
        owners.reverse();
    }
    let shortest = owners
        .iter()
        .map(|owner| notes[owner.attack].0.duration_seconds)
        .min_by(f64::total_cmp)?;
    let step = MAX_ARPEGGIO_STEP.min(shortest / (4 * (owners.len() - 1)) as f64);
    if step <= ONSET_EPSILON_SECONDS {
        return None;
    }
    Some(
        owners
            .into_iter()
            .enumerate()
            .map(|(i, owner)| {
                let original = &notes[owner.attack].0;
                let offset = i as f64 * step;
                (
                    owner.attack,
                    vec![PlaybackNote {
                        start_seconds: original.start_seconds + offset,
                        duration_seconds: original.duration_seconds - offset,
                        ornament_anchor: Some(owner.anchor.to_owned()),
                        ..original.clone()
                    }],
                )
            })
            .collect(),
    )
}

pub(super) fn collect<'a>(
    index: &ScoreIndex,
    layout: &'a ScoreLayout,
) -> (Vec<&'a SvgObject>, bool) {
    let mut ornaments = Vec::new();
    let mut has_graces = false;
    let mut seen = HashSet::new();
    for object in layout.pages.iter().flat_map(|page| &page.objects) {
        has_graces = has_graces || super::graces::is_marked(object);
        if !object.hit_only
            && matches!(object.kind.as_str(), "Script" | "TrillSpanner" | "Arpeggio")
            && object.ornament.is_some()
            && !super::fermatas::is_fermata(object)
            && object
                .graphic_id
                .as_deref()
                .is_some_and(|id| seen.insert(id))
        {
            ornaments.push(object);
        }
    }
    if (has_graces || !ornaments.is_empty()) && midi_is_articulated(index) {
        return (Vec::new(), false);
    }
    (ornaments, has_graces)
}

pub(super) fn expand(
    ornaments: Vec<&SvgObject>,
    attacks: &HeadIndex<'_>,
    midi: &MidiFile,
    ppqn: u64,
    notes: Vec<Attack>,
) -> Vec<Attack> {
    let mut claims = vec![0; notes.len()];
    let mut ornaments_to_apply = Vec::new();
    for ornament in ornaments {
        let Some(visits) = ornament
            .owners
            .first()
            .and_then(|id| attacks.get(id.as_str()))
        else {
            continue;
        };
        for &offset in visits.keys() {
            let Some(owners) = owners(ornament, attacks, offset) else {
                continue;
            };
            let name = ornament.ornament.as_deref().unwrap();
            let changes: Option<Vec<_>> = if ornament.kind == "Arpeggio" {
                arpeggio(name, owners, &notes)
            } else {
                owners
                    .iter()
                    .map(|owner| {
                        let (original, tick, ..) = &notes[owner.attack];
                        let timing = owner.head.timing?;
                        let length = moment_ticks(
                            timing.duration_numerator.into(),
                            timing.duration_denominator,
                            ppqn,
                        )?;
                        let written =
                            seconds_at(tick + length, ppqn, midi) - original.start_seconds;
                        let sequence = script(
                            name,
                            owner,
                            original,
                            written.min(original.duration_seconds),
                        )?;
                        Some((owner.attack, sequence))
                    })
                    .collect()
            };
            if let Some(changes) = changes {
                for (index, _) in &changes {
                    claims[*index] += 1;
                }
                ornaments_to_apply.push(changes);
            }
        }
    }

    let mut changes = ornaments_to_apply
        .into_iter()
        .filter(|edits| edits.iter().all(|(i, _)| claims[*i] == 1))
        .flatten()
        .collect::<HashMap<_, _>>();
    let mut expanded = Vec::new();
    for (index, (note, tick, track, channel)) in notes.into_iter().enumerate() {
        if let Some(sequence) = changes.remove(&index) {
            expanded.extend(
                sequence
                    .into_iter()
                    .map(|note| (note, tick, track, channel)),
            );
        } else {
            expanded.push((note, tick, track, channel));
        }
    }
    expanded
}
