//! Attach octave and pedal lines to notes on their source staff.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::ties::{event, geometry, Location};
use super::{Direction, EventKind, ScoreAssembly};
use std::collections::HashMap;

type StaffNotes = HashMap<(usize, usize), Vec<(Location, [f64; 4])>>;

#[derive(Default)]
pub(super) struct Effect {
    pub before: Vec<Direction>,
    pub after: Vec<Direction>,
    pub octave_shift: i32,
}

pub(super) fn resolve_spanners(score: &ScoreAssembly) -> HashMap<Location, Effect> {
    let mut notes = StaffNotes::new();
    for (p, part) in score.parts.iter().enumerate() {
        for (m, measure) in part.measures.iter().enumerate() {
            for (s, staff) in measure.staves.iter().enumerate() {
                let Some(staff) = staff else { continue };
                for item in staff.voices.items.values().flatten() {
                    let Some(i) = item.event else { continue };
                    let loc = Location(p, m, s, i);
                    if event(score, loc).kind != EventKind::Note {
                        continue;
                    }
                    if let Some((page, staff, bounds, _, _, _)) = geometry(score, loc) {
                        notes.entry((page, staff)).or_default().push((loc, bounds));
                    }
                }
            }
        }
    }
    for staff in notes.values_mut() {
        staff.sort_by(|a, b| event(score, a.0).x.total_cmp(&event(score, b.0).x));
    }
    let mut effects: HashMap<Location, Effect> = HashMap::new();
    for (page_index, page) in score.geometry.iter().enumerate() {
        for (id, class) in &page.spanners {
            let (bounds, Some(staff)) = page.symbols[*id] else {
                continue;
            };
            let Some(&(spacing, _, _)) = page.staves.get(staff) else {
                continue;
            };
            if class == "repeatMark_segno" || class == "repeatMark_coda" {
                let center = (bounds[0] + bounds[2]) / 2.0;
                if let Some((location, _)) = notes
                    .get(&(page_index, staff))
                    .into_iter()
                    .flatten()
                    .min_by(|a, b| {
                        let ax = (a.1[0] + a.1[2]) / 2.0;
                        let bx = (b.1[0] + b.1[2]) / 2.0;
                        (ax - center).abs().total_cmp(&(bx - center).abs())
                    })
                {
                    effects
                        .entry(*location)
                        .or_default()
                        .before
                        .push(Direction {
                            x: center,
                            kind: if class == "repeatMark_segno" {
                                "segno"
                            } else {
                                "coda"
                            },
                            value: String::new(),
                            below: Some(false),
                        });
                }
                continue;
            }
            let inside: Vec<_> = notes
                .get(&(page_index, staff))
                .into_iter()
                .flatten()
                .filter(|(_, b)| {
                    let x = (b[0] + b[2]) / 2.0;
                    bounds[0] - spacing <= x && x <= bounds[2] + spacing
                })
                .collect();
            let (Some(first), Some(last)) = (inside.first(), inside.last()) else {
                continue;
            };
            let (kind, value, shift, below) = match class.as_str() {
                "pedal" => ("pedal", "start".to_owned(), 0, true),
                "octave_8a" => ("octave", "down/8".to_owned(), 1, false),
                "octave_8b" => ("octave", "up/8".to_owned(), -1, true),
                "octave_15a" => ("octave", "down/15".to_owned(), 2, false),
                "octave_15b" => ("octave", "up/15".to_owned(), -2, true),
                "octave_8" if (bounds[1] + bounds[3]) / 2.0 < page.staff_midpoints[staff] => {
                    ("octave", "down/8".to_owned(), 1, false)
                }
                "octave_8" => ("octave", "up/8".to_owned(), -1, true),
                _ => continue,
            };
            for (loc, _) in &inside {
                effects.entry(*loc).or_default().octave_shift += shift;
            }
            let end_value = if kind == "octave" {
                format!("stop/{}", value.split_once('/').unwrap().1)
            } else {
                "stop".to_owned()
            };
            effects.entry(first.0).or_default().before.push(Direction {
                x: bounds[0],
                kind,
                value,
                below: Some(below),
            });
            effects.entry(last.0).or_default().after.push(Direction {
                x: bounds[2],
                kind,
                value: end_value,
                below: Some(below),
            });
        }
    }
    effects
}
