//! Attach recognized arpeggio marks to their chord notes.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::ties::{event, geometry, Location};
use super::{EventKind, ScoreAssembly};
use std::collections::HashSet;

pub(super) fn resolve_arpeggios(score: &ScoreAssembly) -> HashSet<Location> {
    let mut result = HashSet::new();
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
                    let Some((page, staff, bounds, spacing, _, _)) = geometry(score, loc) else {
                        continue;
                    };
                    let x = (bounds[0] + bounds[2]) / 2.0;
                    let y = (bounds[1] + bounds[3]) / 2.0;
                    if score.geometry[page].arpeggios.iter().any(|index| {
                        let (arpeggio, owner) = score.geometry[page].symbols[*index];
                        owner == Some(staff)
                            && x >= arpeggio[2] - 0.5 * spacing
                            && x <= arpeggio[2] + 3.0 * spacing
                            && y >= arpeggio[1] - spacing
                            && y <= arpeggio[3] + spacing
                    }) {
                        result.insert(loc);
                    }
                }
            }
        }
    }
    result
}
