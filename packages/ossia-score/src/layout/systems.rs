use super::svg::{BBox, SvgElement, SvgObject};
use crate::{AppError, StaffKind};
use serde::{Deserialize, Serialize};

mod ruled;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffGeometry {
    /// Zero-based source staff, independent of the visible row in this system.
    pub source_index: usize,
    pub top: f64,
    pub bot: f64,
    pub x0: f64,
    pub x1: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemGeometry {
    pub top: f64,
    pub bot: f64,
    pub staves: Vec<StaffGeometry>,
    pub bar_xs: Vec<f64>,
}

/// Extra vertical reach in staff spaces for playback and displaced rests.
pub(crate) const SYSTEM_PADDING: f64 = 1.2;

fn rounded(n: f64, d: f64) -> f64 {
    (n * d).round() / d
}

fn sorted_unique(mut n: Vec<f64>) -> Vec<f64> {
    n.sort_by(f64::total_cmp);
    n.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    n
}

impl SystemGeometry {
    /// Find a source staff if it is visible in this system.
    pub(crate) fn staff(&self, index: usize) -> Option<&StaffGeometry> {
        self.staves.iter().find(|staff| staff.source_index == index)
    }
}

pub(super) fn normalize_staff_indices<'a>(
    pages: impl Iterator<Item = &'a mut [SvgObject]>,
    staff_count: usize,
) {
    let pages: Vec<_> = pages.collect();
    // ChordNames and other non-pitched contexts can take an interaction staff ID.
    // Only the pitched staves contribute numbers, rests or measure boundaries.
    let mut pitched: Vec<_> = pages
        .iter()
        .flat_map(|page| page.iter())
        .filter(|object| {
            !object.hit_only
                && matches!(
                    object.kind.as_str(),
                    "NoteHead" | "TabNoteHead" | "Rest" | "MultiMeasureRest" | "BarLine"
                )
        })
        .filter_map(|object| object.staff_index)
        .collect();
    pitched.sort_unstable();
    pitched.dedup();
    if pitched.len() == staff_count {
        for object in pages.into_iter().flatten() {
            object.staff_index = object
                .staff_index
                .and_then(|staff| pitched.binary_search(&staff).ok());
        }
    }
}

pub(super) fn systems(
    elements: &[SvgElement],
    objects: &[SvgObject],
    staff_kinds: &[StaffKind],
    jianpu: bool,
) -> Result<(f64, Vec<SystemGeometry>), AppError> {
    if staff_kinds.is_empty() {
        return Err(AppError::unsupported(
            "source staff mapping does not match SVG",
        ));
    }
    let (staff_space, groups) = if jianpu {
        let mut staves: Vec<_> = objects
            .iter()
            .filter(|object| object.kind == "JianpuStaff" && !object.hit_only)
            .map(|object| StaffGeometry {
                source_index: 0,
                top: object.bbox.y0,
                bot: object.bbox.y1,
                x0: object.bbox.x0,
                x1: object.bbox.x1,
            })
            .collect();
        staves.sort_by(|a, b| a.top.total_cmp(&b.top));
        if !staves.len().is_multiple_of(staff_kinds.len()) {
            return Err(AppError::unsupported(
                "source staff mapping does not match SVG",
            ));
        }
        for (i, staff) in staves.iter_mut().enumerate() {
            staff.source_index = i % staff_kinds.len();
        }
        // LilyPond emits coordinates in staff spaces.
        (
            1.,
            staves
                .chunks(staff_kinds.len())
                .map(<[_]>::to_vec)
                .collect(),
        )
    } else {
        ruled::groups(elements, objects, staff_kinds)?
    };
    if groups.is_empty() {
        return Err(AppError::unsupported(
            "source staff mapping does not match SVG",
        ));
    }
    let mut result = Vec::new();
    let is_rhythmic = |object: &SvgObject| {
        !object.hit_only
            && matches!(
                object.kind.as_str(),
                "NoteHead" | "TabNoteHead" | "Rest" | "MultiMeasureRest"
            )
    };
    let has_rhythmic_objects = objects.iter().any(is_rhythmic);
    let mut rhythmic_xs = vec![Vec::new(); groups.len()];
    if has_rhythmic_objects {
        for object in objects.iter().filter(|object| is_rhythmic(object)) {
            let (x, y) = object.bbox.center();
            let mut closest = None;
            for (system_index, group) in groups.iter().enumerate() {
                // Engraving staff ids are not guaranteed to be local zero-based indices.
                let distance = match object
                    .staff_index
                    .and_then(|index| group.iter().find(|staff| staff.source_index == index))
                {
                    Some(staff) => Some(vertical_distance(staff, y)),
                    None => group
                        .iter()
                        .map(|staff| vertical_distance(staff, y))
                        .min_by(f64::total_cmp),
                };
                if let Some(distance) = distance {
                    if closest.is_none_or(|(_, closest_distance)| distance < closest_distance) {
                        closest = Some((system_index, distance));
                    }
                }
            }
            if let Some((system_index, _)) = closest {
                rhythmic_xs[system_index].push(x);
            }
        }
    }
    for (system_index, group) in groups.into_iter().enumerate() {
        let mut system = SystemGeometry {
            top: group[0].top,
            bot: group.last().unwrap().bot,
            staves: group,
            bar_xs: Vec::new(),
        };
        let bars: Vec<_> = objects
            .iter()
            .filter(|o| o.kind == "BarLine" && o.bbox.y1 >= system.top && o.bbox.y0 <= system.bot)
            .map(|o| o.bbox.x0)
            .collect();
        if has_rhythmic_objects && rhythmic_xs[system_index].is_empty() {
            continue;
        }
        system.bar_xs = if bars.is_empty() {
            barlines(elements, &system)
        } else {
            sorted_unique(bars)
        };
        let left = system
            .staves
            .iter()
            .map(|s| s.x0)
            .fold(f64::INFINITY, f64::min);
        if let Some(first) = system.bar_xs.first().copied() {
            // Only rhythmic content before the first barline forms a leading measure;
            // anchored clefs, keys and time signatures before an opening barline do not.
            let has_leading_music = if has_rhythmic_objects {
                rhythmic_xs[system_index]
                    .iter()
                    .any(|&x| x >= left && x < first)
            } else {
                elements.iter().any(|e| {
                    let (x, y) = e.bbox.center();
                    e.anchor.as_ref().is_some_and(|a| a.byte.is_some())
                        && x >= left
                        && x < first
                        && y >= system.top - staff_space * 2.
                        && y <= system.bot + staff_space * 2.
                })
            } || (jianpu
                && objects.iter().any(|object| {
                    let (x, y) = object.bbox.center();
                    object.note.is_some()
                        && object.span.is_some()
                        && x >= left
                        && x < first
                        && y >= system.top
                        && y <= system.bot
                }));
            if first - left > staff_space && has_leading_music {
                system.bar_xs.insert(0, left);
            }
        }
        if let Some(last) = system.bar_xs.last().copied() {
            let right = system
                .staves
                .iter()
                .map(|s| s.x1)
                .fold(f64::NEG_INFINITY, f64::max);
            // A final partial measure can end with the staff rather than a barline.
            if right - last > staff_space
                && objects.iter().any(|object| {
                    let (x, y) = object.bbox.center();
                    object.span.is_some()
                        && matches!(
                            object.kind.as_str(),
                            "NoteHead" | "TabNoteHead" | "Rest" | "MultiMeasureRest"
                        )
                        && x > last + staff_space * 0.5
                        && x < right
                        && system
                            .staves
                            .iter()
                            .any(|staff| vertical_distance(staff, y) <= staff_space * 2.)
                })
            {
                system.bar_xs.push(right);
            }
        }
        result.push(system);
    }
    if jianpu {
        fit_jianpu_staves(&mut result, objects, staff_space);
    }
    Ok((staff_space, result))
}

fn fit_jianpu_staves(systems: &mut [SystemGeometry], objects: &[SvgObject], space: f64) {
    // Staff markers identify each row, but their height covers the largest chord
    // anywhere in the score. Use the engraved bounds of this system instead.
    #[derive(Clone, Default)]
    struct StaffInk {
        music: Option<(f64, f64)>,
        bars: Option<(f64, f64)>,
    }
    let mut ink = systems
        .iter()
        .map(|system| vec![StaffInk::default(); system.staves.len()])
        .collect::<Vec<_>>();
    for object in objects.iter().filter(|object| {
        !object.hit_only
            && matches!(
                object.kind.as_str(),
                "BarLine"
                    | "NoteHead"
                    | "Rest"
                    | "MultiMeasureRest"
                    | "Slur"
                    | "PhrasingSlur"
                    | "Tie"
                    | "Script"
                    | "MultiMeasureRestScript"
                    | "Arpeggio"
            )
    }) {
        let Some(staff_index) = object.staff_index else {
            continue;
        };
        let (x, y) = object.bbox.center();
        let system = systems
            .iter()
            .enumerate()
            .filter_map(|(i, system)| {
                let staff = system.staves.get(staff_index)?;
                (x >= staff.x0 && x <= staff.x1)
                    .then_some((i, (y - (staff.top + staff.bot) / 2.).abs()))
            })
            .min_by(|(_, a), (_, b)| a.total_cmp(b));
        if let Some((i, _)) = system {
            let staff = &mut ink[i][staff_index];
            let bounds = if object.kind == "BarLine" {
                &mut staff.bars
            } else {
                &mut staff.music
            };
            let (top, bot) = bounds.unwrap_or((object.bbox.y0, object.bbox.y1));
            *bounds = Some((top.min(object.bbox.y0), bot.max(object.bbox.y1)));
        }
    }
    for (system, ink) in systems.iter_mut().zip(ink) {
        // Bar heights can reflect voices used only on other systems.
        let ink: Vec<_> = ink
            .into_iter()
            .map(|staff| staff.music.or(staff.bars))
            .collect();
        let padding = space * 0.5;
        for (i, staff) in system.staves.iter_mut().enumerate() {
            if let Some((top, bot)) = ink[i] {
                let top_padding = i
                    .checked_sub(1)
                    .and_then(|previous| ink[previous])
                    .map_or(padding, |(_, above)| {
                        padding.min((top - above).max(0.) / 2.)
                    });
                let bot_padding = ink
                    .get(i + 1)
                    .and_then(|next| *next)
                    .map_or(padding, |(below, _)| {
                        padding.min((below - bot).max(0.) / 2.)
                    });
                staff.top = top - top_padding;
                staff.bot = bot + bot_padding;
            }
        }
        system.top = system
            .staves
            .iter()
            .map(|s| s.top)
            .fold(f64::INFINITY, f64::min);
        system.bot = system
            .staves
            .iter()
            .map(|s| s.bot)
            .fold(f64::NEG_INFINITY, f64::max);
    }
}

fn barlines(elements: &[SvgElement], system: &SystemGeometry) -> Vec<f64> {
    let left = system
        .staves
        .iter()
        .map(|s| s.x0)
        .fold(f64::INFINITY, f64::min);
    let right = system
        .staves
        .iter()
        .map(|s| s.x1)
        .fold(f64::NEG_INFINITY, f64::max);
    let mut rects: Vec<_> = elements
        .iter()
        .filter(|e| {
            e.kind == "rect"
                && e.bbox.x1 - e.bbox.x0 <= 0.45
                && e.bbox.x0 >= left - 1.
                && e.bbox.x0 <= right + 1.
        })
        .collect();
    rects.sort_by(|a, b| a.bbox.x0.total_cmp(&b.bbox.x0));
    let mut clusters: Vec<(f64, Vec<BBox>)> = Vec::new();
    for rect in rects {
        if let Some((x, boxes)) = clusters
            .iter_mut()
            .find(|(x, _)| (*x - rect.bbox.x0).abs() <= 0.25)
        {
            boxes.push(rect.bbox);
            *x = (*x * (boxes.len() - 1) as f64 + rect.bbox.x0) / boxes.len() as f64;
        } else {
            clusters.push((rect.bbox.x0, vec![rect.bbox]));
        }
    }
    clusters
        .into_iter()
        .filter(|(_, boxes)| {
            system.staves.iter().all(|s| {
                let mut intervals: Vec<_> = boxes
                    .iter()
                    .map(|b| (b.y0.max(s.top - 0.5), b.y1.min(s.bot + 0.5)))
                    .filter(|(a, b)| b > a)
                    .collect();
                intervals.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut merged: Vec<(f64, f64)> = Vec::new();
                for (a, b) in intervals {
                    if let Some(last) = merged.last_mut().filter(|last| a <= last.1 + 0.5) {
                        last.1 = last.1.max(b);
                    } else {
                        merged.push((a, b));
                    }
                }
                merged.iter().map(|(a, b)| b - a).sum::<f64>() >= (s.bot - s.top) * 0.85
            })
        })
        .map(|(x, _)| rounded(x, 100.))
        .collect()
}

fn vertical_distance(staff: &StaffGeometry, y: f64) -> f64 {
    if y < staff.top {
        staff.top - y
    } else if y > staff.bot {
        y - staff.bot
    } else {
        0.
    }
}

#[cfg(test)]
#[path = "../../tests/layout/systems.rs"]
mod tests;
