//! Attach detected curves to note endpoints as MusicXML slurs.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::ties::{event, geometry, Location, TieMark};
use super::{EventKind, ScoreAssembly};
use anyhow::{bail, Result};
use std::collections::HashMap;

type Mark = (&'static str, usize);

struct Note {
    location: Location,
    bounds: [f64; 4],
    page: usize,
    staff: usize,
    system: Option<usize>,
}

/// Resolve slur endpoints while leaving the detected note events unchanged.
pub(super) fn resolve_slurs(
    score: &ScoreAssembly,
    ties: &HashMap<Location, TieMark>,
) -> Result<HashMap<Location, Vec<Mark>>> {
    let mut notes = Vec::new();
    for (part_index, part) in score.parts.iter().enumerate() {
        for (measure_index, measure) in part.measures.iter().enumerate() {
            for (staff_index, staff) in measure.staves.iter().enumerate() {
                let Some(staff) = staff else { continue };
                for item in staff.voices.items.values().flatten() {
                    let Some(index) = item.event else { continue };
                    let loc = Location(part_index, measure_index, staff_index, index);
                    if event(score, loc).kind != EventKind::Note {
                        continue;
                    }
                    if let Some((page, staff, bounds, _, _, system)) = geometry(score, loc) {
                        notes.push(Note {
                            location: loc,
                            bounds,
                            page,
                            staff,
                            system,
                        });
                    }
                }
            }
        }
    }
    let center_x = |bounds: [f64; 4]| (bounds[0] + bounds[2]) / 2.0;
    let center_y = |bounds: [f64; 4]| (bounds[1] + bounds[3]) / 2.0;
    let mut pairs = Vec::new();
    for (page_index, page) in score.geometry.iter().enumerate() {
        let mut curves = page.curves.clone();
        curves.sort_by(|a, b| {
            let (a, staff_a) = page.symbols[*a];
            let (b, staff_b) = page.symbols[*b];
            staff_a.cmp(&staff_b).then(a[0].total_cmp(&b[0]))
        });
        for curve_id in curves {
            let (curve, Some(staff)) = page.symbols[curve_id] else {
                continue;
            };
            let Some(&(spacing, right, system)) = page.staves.get(staff) else {
                continue;
            };
            if spacing <= 0.0 {
                continue;
            }
            let cy = center_y(curve);
            let candidates: Vec<_> = notes
                .iter()
                .filter(|note| {
                    note.page == page_index
                        && note.staff == staff
                        && (center_y(note.bounds) - cy).abs() <= 7.0 * spacing
                })
                .collect();
            if candidates.is_empty() {
                continue;
            }
            let mut near: Vec<_> = candidates
                .iter()
                .filter(|note| {
                    let x = center_x(note.bounds);
                    x >= curve[0] - spacing && x <= curve[2] + spacing
                })
                .map(|note| center_y(note.bounds))
                .collect();
            near.sort_by(f64::total_cmp);
            let over = !near.is_empty() && cy < near[near.len() / 2];
            let yend = if over { curve[3] } else { curve[1] };
            let cost = |note: &&Note, x: f64| {
                ((center_x(note.bounds) - x).abs() + 0.5 * (center_y(note.bounds) - yend).abs())
                    / spacing
            };
            let from = *candidates
                .iter()
                .min_by(|a, b| cost(a, curve[0]).total_cmp(&cost(b, curve[0])))
                .unwrap();
            let mut to = *candidates
                .iter()
                .min_by(|a, b| cost(a, curve[2]).total_cmp(&cost(b, curve[2])))
                .unwrap();
            if (center_x(from.bounds) - curve[0]).abs() > 2.5 * spacing {
                continue;
            }
            if (center_x(to.bounds) - curve[2]).abs() > 2.5 * spacing {
                if curve[2] < right - 3.0 * spacing {
                    continue;
                }
                let Some(next_system) = system.and_then(|n| n.checked_add(1)) else {
                    continue;
                };
                let Some(next) = notes
                    .iter()
                    .filter(|note| {
                        note.page == page_index
                            && note.system == Some(next_system)
                            && note.location.0 == from.location.0
                            && note.location.2 == from.location.2
                    })
                    .min_by(|a, b| center_x(a.bounds).total_cmp(&center_x(b.bounds)))
                else {
                    continue;
                };
                to = next;
            }
            if from.location == to.location {
                continue;
            }
            let first = event(score, from.location);
            let last = event(score, to.location);
            if ties.get(&from.location).is_some_and(|mark| mark.start)
                && first.step == last.step
                && first.octave == last.octave
            {
                continue;
            }
            pairs.push((from.location, to.location));
        }
    }
    // musicxml2ly reads each measure staff by staff, so numbering must avoid
    // collisions in XML order, including overlapping slurs on different staves.
    let ranks: HashMap<_, _> = notes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.location, i))
        .collect();
    number_slurs(pairs, &ranks)
}

fn number_slurs(
    mut pairs: Vec<(Location, Location)>,
    ranks: &HashMap<Location, usize>,
) -> Result<HashMap<Location, Vec<Mark>>> {
    pairs.sort_by_key(|(a, b)| (a.0, ranks[a].min(ranks[b]), ranks[a].max(ranks[b])));
    let mut output: HashMap<Location, Vec<Mark>> = HashMap::new();
    let mut active: Vec<(usize, usize)> = Vec::new();
    let mut part = None;
    for (from, to) in pairs {
        if part != Some(from.0) {
            active.clear();
            part = Some(from.0);
        }
        let start = ranks[&from].min(ranks[&to]);
        let end = ranks[&from].max(ranks[&to]);
        active.retain(|(end, _)| *end >= start);
        let Some(number) = (1..=16).find(|number| !active.iter().any(|entry| entry.1 == *number))
        else {
            bail!("too many overlapping Copisteria slurs");
        };
        active.push((end, number));
        output.entry(from).or_default().push(("start", number));
        output.entry(to).or_default().push(("stop", number));
    }
    Ok(output)
}

#[cfg(test)]
#[path = "../../tests/copisteria/slurs.rs"]
mod tests;
