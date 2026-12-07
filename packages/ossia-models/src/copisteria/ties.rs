//! Resolve predicted ties using note order and curve geometry.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::{EventKind, NotatedEvent, ScoreAssembly};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) struct Location(pub usize, pub usize, pub usize, pub usize);

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct TieMark {
    pub start: bool,
    pub stop: bool,
    pub alter: Option<i32>,
}

struct Pair {
    from: Location,
    to: Location,
    adjacent: bool,
}

type NoteGeometry = (usize, usize, [f64; 4], f64, f64, Option<usize>);

pub(super) fn event(score: &ScoreAssembly, loc: Location) -> &NotatedEvent {
    &score.parts[loc.0].measures[loc.1].staves[loc.2]
        .as_ref()
        .unwrap()
        .events[loc.3]
}
pub(super) fn geometry(score: &ScoreAssembly, loc: Location) -> Option<NoteGeometry> {
    let staff = score
        .parts
        .get(loc.0)?
        .measures
        .get(loc.1)?
        .staves
        .get(loc.2)?
        .as_ref()?;
    let note = staff.events.get(loc.3)?;
    if note.copied {
        return None;
    }
    let page = score.geometry.get(staff.page)?;
    let &(bounds, source_staff) = page.symbols.get(note.symbol)?;
    let staff_id = source_staff?;
    let &(spacing, right, system) = page.staves.get(staff_id)?;
    Some((staff.page, staff_id, bounds, spacing, right, system))
}
fn beside(curve: [f64; 4], note: [f64; 4], spacing: f64, reach: f64) -> bool {
    let y = (note[1] + note[3]) / 2.0;
    (curve[1] - y).max(y - curve[3]) <= 2.0 * spacing
        && note[0] - reach * spacing <= curve[0]
        && curve[0] <= note[2] + 1.5 * spacing
}

/// Resolve starts and stops without modifying raw model predictions.
pub(super) fn resolve_ties(score: &ScoreAssembly) -> HashMap<Location, TieMark> {
    let mut pairs = Vec::new();
    for (part_index, part) in score.parts.iter().enumerate() {
        let staff_count = part
            .measures
            .iter()
            .map(|m| m.staves.len())
            .max()
            .unwrap_or(0);
        for staff_index in 0..staff_count {
            let mut streams: BTreeMap<u8, Vec<Option<Location>>> = BTreeMap::new();
            for (measure_index, measure) in part.measures.iter().enumerate() {
                let Some(Some(staff)) = measure.staves.get(staff_index) else {
                    continue;
                };
                for (&voice, items) in &staff.voices.items {
                    let stream = streams.entry(voice).or_default();
                    stream.extend(items.iter().map(|item| {
                        item.event
                            .map(|index| Location(part_index, measure_index, staff_index, index))
                    }));
                }
            }
            for stream in streams.values() {
                let mut group = -1i64;
                let groups: Vec<_> = stream
                    .iter()
                    .map(|loc| {
                        if loc.is_none_or(|loc| {
                            let e = event(score, loc);
                            e.kind != EventKind::Note || !e.chord
                        }) {
                            group += 1;
                        }
                        group
                    })
                    .collect();
                for (index, &loc) in stream.iter().enumerate() {
                    let Some(from) = loc else {
                        continue;
                    };
                    let source = event(score, from);
                    if source.kind != EventKind::Note || !source.tie {
                        continue;
                    }
                    let partner = (index + 1..(index + 12).min(stream.len())).find_map(|i| {
                        let loc = stream[i]?;
                        let candidate = event(score, loc);
                        (candidate.kind == EventKind::Note
                            && candidate.step == source.step
                            && candidate.octave == source.octave)
                            .then_some((loc, groups[i] == groups[index] + 1))
                    });
                    if let Some((to, adjacent)) = partner {
                        pairs.push(Pair { from, to, adjacent });
                    }
                }
            }
        }
    }
    let mut edges = Vec::new();
    for (i, pair) in pairs.iter().enumerate() {
        let (
            Some((page, staff, a, spacing, right, system)),
            Some((end_page, _, z, _, _, end_system)),
        ) = (geometry(score, pair.from), geometry(score, pair.to))
        else {
            continue;
        };
        if spacing <= 0.0 {
            continue;
        }
        let across = page != end_page || system != end_system;
        for &curve_id in &score.geometry[page].curves {
            let (curve, curve_staff) = score.geometry[page].symbols[curve_id];
            if curve_staff != Some(staff) || !beside(curve, a, spacing, 0.5) {
                continue;
            }
            if across && curve[2] < right - 3.0 * spacing {
                continue;
            }
            if !across && !(z[0] - 1.5 * spacing <= curve[2] && curve[2] <= z[2] + 0.5 * spacing) {
                continue;
            }
            let cy = (curve[1] + curve[3]) / 2.0;
            let ay = (a[1] + a[3]) / 2.0;
            edges.push((
                (cy - ay).abs() / spacing + (curve[0] - a[2]).abs() / spacing,
                i,
                page,
                curve_id,
            ));
        }
    }
    edges.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then(a.1.cmp(&b.1))
            .then(a.2.cmp(&b.2))
            .then(a.3.cmp(&b.3))
    });
    let mut kept = HashSet::new();
    let mut used = HashSet::new();
    for (_, i, page, curve) in edges {
        if !kept.contains(&i) && !used.contains(&(page, curve)) {
            kept.insert(i);
            used.insert((page, curve));
        }
    }
    for (i, pair) in pairs.iter().enumerate() {
        if kept.contains(&i) {
            continue;
        }
        let (Some((page, staff, a, spacing, _, system)), Some((end_page, _, z, _, _, end_system))) =
            (geometry(score, pair.from), geometry(score, pair.to))
        else {
            if pair.adjacent {
                kept.insert(i);
            }
            continue;
        };
        let far = page != end_page || system != end_system || z[0] - a[2] > 6.0 * spacing;
        let slur = score.geometry[page].curves.iter().any(|&curve| {
            let (bounds, owner) = score.geometry[page].symbols[curve];
            !used.contains(&(page, curve))
                && owner == Some(staff)
                && beside(bounds, a, spacing, 1.5)
        });
        if (!far || pair.adjacent) && !slur {
            kept.insert(i);
        }
    }
    let mut output: HashMap<Location, TieMark> = HashMap::new();
    for (i, pair) in pairs.iter().enumerate() {
        if !kept.contains(&i) {
            continue;
        }
        let alter = output
            .get(&pair.from)
            .and_then(|v| v.alter)
            .unwrap_or(event(score, pair.from).alter);
        output.entry(pair.from).or_default().start = true;
        let end = output.entry(pair.to).or_default();
        end.stop = true;
        end.alter = Some(alter);
    }
    output
}

#[cfg(test)]
#[path = "../../tests/copisteria/ties.rs"]
mod tests;
