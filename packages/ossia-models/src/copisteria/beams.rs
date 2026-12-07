//! Attach detected beam groups to written notes.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::ties::{event, geometry, Location};
use super::{EventKind, ScoreAssembly};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Default)]
pub(super) struct Beams {
    pub marks: Vec<(usize, &'static str)>,
    pub stem: Option<&'static str>,
}

struct Note {
    loc: Location,
    page: usize,
    staff: usize,
    system: Option<usize>,
    bounds: [f64; 4],
    level: usize,
}

fn level(kind: &str) -> Option<usize> {
    match kind {
        "eighth" => Some(1),
        "16th" => Some(2),
        "32nd" => Some(3),
        "64th" => Some(4),
        "128th" => Some(5),
        _ => None,
    }
}

pub(super) fn resolve_beams(score: &ScoreAssembly) -> HashMap<Location, Beams> {
    let mut notes = Vec::new();
    for (p, part) in score.parts.iter().enumerate() {
        for (m, measure) in part.measures.iter().enumerate() {
            for (s, staff) in measure.staves.iter().enumerate() {
                let Some(staff) = staff else { continue };
                for item in staff.voices.items.values().flatten() {
                    let Some(i) = item.event else { continue };
                    let loc = Location(p, m, s, i);
                    let e = event(score, loc);
                    if e.kind != EventKind::Note || e.chord || e.grace != "none" {
                        continue;
                    }
                    let Some(level) = level(&e.note_type) else {
                        continue;
                    };
                    if let Some((page, staff, bounds, _, _, system)) = geometry(score, loc) {
                        notes.push(Note {
                            loc,
                            page,
                            staff,
                            system,
                            bounds,
                            level,
                        });
                    }
                }
            }
        }
    }
    let mut output = HashMap::<Location, Beams>::new();
    let mut claimed = HashSet::new();
    for (page_index, page) in score.geometry.iter().enumerate() {
        let mut beams = page.beams.clone();
        beams.sort_by(|a, b| page.symbols[*a].0[0].total_cmp(&page.symbols[*b].0[0]));
        for id in beams {
            let (beam, Some(staff)) = page.symbols[id] else {
                continue;
            };
            let Some(&(spacing, _, system)) = page.staves.get(staff) else {
                continue;
            };
            let cy = (beam[1] + beam[3]) / 2.0;
            let owner_part = notes
                .iter()
                .find(|n| n.page == page_index && n.staff == staff)
                .map(|n| n.loc.0);
            let mut voices: BTreeMap<u8, Vec<&Note>> = BTreeMap::new();
            for n in &notes {
                if n.page != page_index
                    || n.system != system
                    || Some(n.loc.0) != owner_part
                    || n.staff.abs_diff(staff) > 1
                    || claimed.contains(&n.loc)
                {
                    continue;
                }
                let ny = (n.bounds[1] + n.bounds[3]) / 2.0;
                let x = if cy < ny { n.bounds[2] } else { n.bounds[0] };
                if x < beam[0] - 0.7 * spacing
                    || x > beam[2] + 0.7 * spacing
                    || (ny - cy).abs() > (if n.staff == staff { 8.0 } else { 4.5 }) * spacing
                {
                    continue;
                }
                voices.entry(event(score, n.loc).voice).or_default().push(n);
            }
            let Some((_, mut group)) = voices
                .into_iter()
                .max_by_key(|(voice, group)| (group.len(), std::cmp::Reverse(*voice)))
            else {
                continue;
            };
            if group.len() < 2 {
                continue;
            }
            group.sort_by(|a, b| event(score, a.loc).x.total_cmp(&event(score, b.loc).x));
            let maximum = group.iter().map(|n| n.level).max().unwrap();
            for beam_level in 1..=maximum {
                for (i, n) in group.iter().enumerate() {
                    if n.level < beam_level {
                        continue;
                    }
                    let previous = i > 0 && group[i - 1].level >= beam_level;
                    let next = i + 1 < group.len() && group[i + 1].level >= beam_level;
                    let mut value = match (previous, next) {
                        (true, true) => "continue",
                        (false, true) => "begin",
                        (true, false) => "end",
                        (false, false) if i + 1 < group.len() => "forward hook",
                        (false, false) => "backward hook",
                    };
                    if beam_level == 1 && value.ends_with("hook") {
                        value = if i == 0 { "begin" } else { "end" };
                    }
                    output
                        .entry(n.loc)
                        .or_default()
                        .marks
                        .push((beam_level, value));
                }
            }
            for n in group {
                claimed.insert(n.loc);
                let ny = (n.bounds[1] + n.bounds[3]) / 2.0;
                output.entry(n.loc).or_default().stem = Some(if cy < ny { "up" } else { "down" });
            }
        }
    }
    output
}
