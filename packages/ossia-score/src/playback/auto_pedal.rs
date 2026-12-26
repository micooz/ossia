use super::ONSET_EPSILON_SECONDS as EPS;
use crate::{MidiFile, ScoreIndex, ScoreLayout, StaffKind};
use ossia_types::{
    GeometryPage, PlaybackNote, PlaybackNoteGroup, SampleInstrument, ScorePlayback, SelectionTarget,
};
use std::collections::HashSet;

// Only add resonance inside a single measured pulse. Beat boundaries remain
// dry even when the next bar repeats or jumps to another section.
pub(super) fn apply(
    index: &ScoreIndex,
    layout: &ScoreLayout,
    pages: &[GeometryPage],
    midi: &MidiFile,
    playback: &mut ScorePlayback,
) {
    let [upper, lower] = index.staves.as_slice() else {
        return;
    };
    let [part] = playback.parts.as_slice() else {
        return;
    };
    let Some(beats) = playback.beats.as_deref() else {
        return;
    };
    if beats.is_empty()
        || !midi.sustain.is_empty()
        || index.source().contains(r"\sustain")
        || upper.piano_group.is_none()
        || upper.piano_group != lower.piano_group
        || upper.kind != StaffKind::Notation
        || lower.kind != StaffKind::Notation
        || part.instrument != SampleInstrument::Piano
        || part.midi_program.is_some_and(|p| p > 3)
        || playback
            .notes
            .iter()
            .any(|n| n.instrument != SampleInstrument::Piano || n.part_id != part.id)
    {
        return;
    }
    let objects = layout
        .pages
        .iter()
        .flat_map(|page| &page.objects)
        .filter(|o| !o.hit_only);
    if !objects.clone().any(|o| {
        matches!(
            o.kind.as_str(),
            "Slur" | "PhrasingSlur" | "Hairpin" | "Arpeggio"
        )
    }) {
        return;
    }
    // Preserve written articulations, even when the MIDI performer has left
    // their full key-down lengths intact.
    let scripted = objects
        .filter(|o| o.kind == "Script")
        .flat_map(|o| &o.owners)
        .collect::<HashSet<_>>();
    let blocked = pages
        .iter()
        .flat_map(|page| &page.elements)
        .filter_map(|e| {
            let SelectionTarget::Element { element_id } = &e.region.target else {
                return None;
            };
            e.graphic_ids
                .iter()
                .any(|id| scripted.contains(id))
                .then_some(element_id.as_str())
        })
        .collect();
    // Both lists are in performance order, including repeat visits.
    // Without a following beat there is no verified lift at the ending.
    for pair in beats.windows(2) {
        let start = pair[0].start_seconds;
        let end = pair[1].start_seconds;
        if end <= start {
            continue;
        }
        let note_at = |t: f64| {
            playback
                .notes
                .partition_point(|n| n.start_seconds < t - EPS)
        };
        let group_at = |t: f64| {
            playback
                .groups
                .partition_point(|g| g.start_seconds < Some(t - EPS))
        };
        let range = note_at(start)..note_at(end);
        let events = &playback.groups[group_at(start)..group_at(end)];
        shape_beat(&mut playback.notes[range], events, &blocked, start, end);
    }
}

// Require a wide chord or a broken triad. The lower staff must stay
// on the original harmony while the upper line can move independently.
fn shape_beat(
    notes: &mut [PlaybackNote],
    groups: &[PlaybackNoteGroup],
    blocked: &HashSet<&str>,
    start: f64,
    end: f64,
) {
    if !(0.625..=1.6).contains(&(end - start)) || notes.len() < 3 || notes.len() > 32 {
        return;
    }
    let mut upper = Vec::new();
    let mut lower = Vec::new();
    let mut onsets = Vec::new();
    for g in groups {
        let Some(t) = g.start_seconds else { return };
        if g.pitches.is_empty()
            || g.element_ids.iter().any(|id| blocked.contains(id.as_str()))
            || g.playhead_seconds.is_some()
        {
            return;
        }
        let staff = match g.staff_index {
            Some(0) => &mut upper,
            Some(1) => &mut lower,
            _ => return,
        };
        staff.extend(g.pitches.iter().map(|&pitch| (t, pitch)));
        onsets.push(t);
    }
    onsets.sort_by(f64::total_cmp);
    onsets.dedup_by(|a, b| (*a - *b).abs() <= EPS);
    if !(2..=4).contains(&onsets.len())
        || onsets.windows(2).any(|w| w[1] - w[0] < 0.18)
        || !lower.iter().any(|&(t, _)| (t - onsets[1]).abs() <= EPS)
    {
        return;
    }
    let first = |&(t, _): &(f64, u8)| (t - start).abs() <= EPS;
    let Some(low) = lower.iter().filter(|p| first(p)).map(|p| p.1).min() else {
        return;
    };
    let Some(top) = upper.iter().filter(|p| first(p)).map(|p| p.1).max() else {
        return;
    };
    if low > 52 || top < low + 12 || lower.iter().any(|&(_, p)| p < low) {
        return;
    }
    let established = |p: u8| {
        lower
            .iter()
            .filter(|n| first(n))
            .any(|&(_, q)| p % 12 == q % 12)
    };
    let intervals = lower
        .iter()
        .map(|&(_, p)| (p - low) % 12)
        .collect::<HashSet<_>>();
    let triad = intervals.iter().all(|i| matches!(i, 0 | 3 | 4 | 7))
        && !(intervals.contains(&3) && intervals.contains(&4));
    if lower.iter().any(|&(_, p)| !established(p)) && !triad {
        return;
    }
    if lower.iter().filter(|p| first(p)).count() + upper.iter().filter(|p| first(p)).count() < 3
        && !(onsets.len() >= 3 && triad && intervals.contains(&7))
    {
        return;
    }

    // A new upper chord can change the harmony over a static bass.
    // Allow a single moving pitch class (including melody in octaves).
    for &time in &onsets[1..] {
        let mut moving = None;
        for &(at, pitch) in &upper {
            if (at - time).abs() <= EPS
                && !established(pitch)
                && !upper
                    .iter()
                    .filter(|n| first(n))
                    .any(|&(_, q)| pitch % 12 == q % 12)
                && moving
                    .replace(pitch % 12)
                    .is_some_and(|other| other != pitch % 12)
            {
                return;
            }
        }
    }

    // Detached gates, ornaments and independent rhythms stay dry. An
    // arpeggio may move the key down slightly while keeping a shared release.
    let aligned = |t: f64| onsets.iter().any(|&x| (x - t).abs() <= EPS);
    if notes.iter().any(|n| {
        n.tremolo.is_some()
            || n.duration_seconds < 0.16
            || (!aligned(n.start_seconds) && n.ornament_anchor.is_none())
            || (n.start_seconds + n.duration_seconds < end - EPS
                && !aligned(n.start_seconds + n.duration_seconds))
    }) {
        return;
    }
    for i in 0..notes.len() {
        let n = &notes[i];
        let release = n.start_seconds + n.duration_seconds;
        if release >= end - EPS {
            continue;
        }
        // Carry the bass and chord tones. Give the top line only a short
        // connection, and release before a repeated key or semitone clash.
        let melody = upper
            .iter()
            .any(|&(t, p)| p == n.pitch && (t - n.start_seconds).abs() <= EPS)
            && !upper
                .iter()
                .any(|&(t, p)| p > n.pitch && (t - n.start_seconds).abs() <= EPS);
        let cap = if melody {
            0.12
        } else if n.pitch < 41 {
            0.4
        } else {
            0.55
        };
        let lift = notes[i + 1..]
            .iter()
            .find(|next| n.pitch.abs_diff(next.pitch) <= 1)
            .map_or(end, |next| next.start_seconds);
        if lift - release > EPS {
            notes[i].piano_sustain_seconds = Some((lift - release).min(cap));
        }
    }
}

#[cfg(test)]
#[path = "../../tests/playback/auto_pedal.rs"]
mod tests;
