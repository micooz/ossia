use super::{BBox, ScoreLayout};
use crate::{selection::bounds, ScoreIndex};
use ossia_types::{DifferenceKind, MeasureDifference, PageDifference, PageMark};
use similar::{capture_diff_slices, Algorithm, DiffTag};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(PartialEq, Eq, Hash)]
struct Content {
    text: String,
    glyphs: Vec<u64>,
}

struct Item {
    content: Content,
    mark: PageMark,
    source: Option<usize>,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Group {
    kind: String,
    staff: Option<usize>,
    change: Option<usize>,
}

type Groups = BTreeMap<Group, Vec<Item>>;

pub(super) fn compared_kind(kind: &str) -> bool {
    kind.starts_with("header-")
        || matches!(
            kind,
            "InstrumentName"
                | "ShortInstrumentName"
                | "TextScript"
                | "TextMark"
                | "SectionLabel"
                | "RehearsalMark"
                | "MetronomeMark"
                | "ChordName"
                | "Script"
                | "DynamicText"
                | "MultiMeasureRestScript"
                | "TextSpanner"
        )
}

fn items(layout: &ScoreLayout, spans: &[(usize, usize, usize)]) -> Groups {
    let mut groups = Groups::new();
    let mut repeated = HashSet::new();
    for page in &layout.pages {
        let mut graphics = HashMap::<&str, String>::new();
        for run in &page.printed.runs {
            let text = run.text.split_whitespace().collect::<Vec<_>>().join(" ");
            if text.is_empty() {
                continue;
            }
            if let Some(id) = run.graphic.as_deref() {
                let entry = graphics.entry(id).or_default();
                if !entry.is_empty() {
                    entry.push(' ');
                }
                entry.push_str(&text);
                continue;
            }
            // Untagged numbers include automatically generated bar and page numbers.
            if text.chars().all(|c| c.is_ascii_digit()) || run.size <= 0. {
                continue;
            }
            // Standalone markup has a baseline but no stencil bounds in LilyPond SVG.
            let width = text
                .chars()
                .map(|c| if c.is_ascii() { 0.56 } else { 1. })
                .sum::<f64>()
                * run.size;
            let x = run.origin.x0;
            let y = run.origin.y0;
            let bbox = BBox {
                x0: x,
                y0: y - run.size,
                x1: x + width,
                y1: y + 0.25 * run.size,
            };
            groups
                .entry(Group {
                    kind: "PageText".into(),
                    staff: None,
                    change: None,
                })
                .or_default()
                .push(Item {
                    content: Content {
                        text,
                        glyphs: Vec::new(),
                    },
                    mark: PageMark {
                        page: page.page,
                        bounds: bounds(bbox),
                    },
                    source: None,
                });
        }
        for obj in &page.objects {
            let kind = obj.kind.as_str();
            if obj.hit_only || !compared_kind(kind) {
                continue;
            }
            let Some(id) = obj.graphic_id.as_deref() else {
                continue;
            };
            let text = graphics.get(id).cloned().unwrap_or_default();
            let glyphs = page.printed.glyphs.get(id).cloned().unwrap_or_default();
            if text.is_empty() && glyphs.is_empty() {
                continue;
            }
            let staff = obj.staff_index;
            let source = obj.span.map(|s| s.byte_start);
            if (kind.starts_with("header-")
                || matches!(kind, "InstrumentName" | "ShortInstrumentName"))
                && !repeated.insert((kind, staff, source, text.clone(), glyphs.clone()))
            {
                continue;
            }
            // Anchor before matching so repeated marks in unchanged bars cannot
            // consume a deletion or insertion in a different bar.
            let change = source.and_then(|start| {
                let n = spans.partition_point(|s| s.0 <= start);
                spans[..n].last().filter(|s| start < s.1).map(|s| s.2)
            });
            groups
                .entry(Group {
                    kind: kind.into(),
                    staff,
                    change,
                })
                .or_default()
                .push(Item {
                    content: Content { text, glyphs },
                    mark: PageMark {
                        page: page.page,
                        bounds: bounds(obj.bbox),
                    },
                    source,
                });
        }
    }
    for (key, group) in &mut groups {
        let kind = key.kind.as_str();
        // SVG paint order need not agree with the reading order of music.
        group.sort_by(|a, b| {
            let (x, y) = (&a.mark, &b.mark);
            x.page
                .cmp(&y.page)
                .then_with(|| {
                    if kind == "PageText" || kind.starts_with("header-") {
                        x.bounds.y0.total_cmp(&y.bounds.y0)
                    } else {
                        a.source.cmp(&b.source)
                    }
                })
                .then_with(|| x.bounds.x0.total_cmp(&y.bounds.x0))
        });
    }
    groups
}

// Link marks to existing changed bars by their source location, never by vertical proximity.
fn covered(
    index: &ScoreIndex,
    differences: &[MeasureDifference],
    left: bool,
) -> Vec<(usize, usize, usize)> {
    let mut spans = Vec::new();
    let sequence = index.rendered_measure_sequence();
    let mut by_staff = HashMap::<usize, Vec<_>>::new();
    for (i, diff) in differences.iter().enumerate() {
        if matches!(
            (&diff.kind, left),
            (DifferenceKind::LeftOnly, false) | (DifferenceKind::RightOnly, true)
        ) {
            continue;
        }
        let range = if left { &diff.left } else { &diff.right };
        if sequence.is_empty() {
            for &staff in &diff.staves {
                by_staff.entry(staff).or_default().push((range, i));
            }
        } else {
            for bar in sequence
                .iter()
                .take(range.end as usize)
                .skip(range.start.saturating_sub(1) as usize)
            {
                for m in &bar.measures {
                    spans.push((m.span.byte_start, m.span.byte_end, i));
                }
            }
        }
    }
    // Differences are in measure order. Scan each affected voice only once.
    for staff in &index.staves {
        let Some(ranges) = by_staff.get(&staff.staff_index) else {
            continue;
        };
        for voice in staff.voices.iter().filter_map(|name| index.voice(name)) {
            for m in voice.indexed_measures() {
                let n = ranges.partition_point(|(r, _)| r.end < m.measure_start);
                if let Some(&(range, i)) = ranges.get(n) {
                    if range.start <= m.measure_end {
                        spans.push((m.span.byte_start, m.span.byte_end, i));
                    }
                }
            }
        }
    }
    spans.sort_unstable();
    spans
}

/// Compare printed content without treating page positions or generated graphic IDs as identity.
/// A missing page invalidates sequence alignment, so return None instead of reporting false deletions.
pub fn compare_pages(
    left: (&ScoreIndex, &ScoreLayout),
    right: (&ScoreIndex, &ScoreLayout),
    differences: &[MeasureDifference],
) -> Option<Vec<PageDifference>> {
    for (index, layout) in [left, right] {
        if layout.source_hash != index.source_hash
            || layout.pages.is_empty()
            || layout.pages.iter().any(|p| p.view_box.is_none())
        {
            return None;
        }
    }
    let mut a = items(left.1, &covered(left.0, differences, true));
    let mut b = items(right.1, &covered(right.0, differences, false));
    let mut result = Vec::new();
    for key in a
        .keys()
        .chain(b.keys())
        .cloned()
        .collect::<std::collections::BTreeSet<_>>()
    {
        let x = a.remove(&key).unwrap_or_default();
        let y = b.remove(&key).unwrap_or_default();
        let xs = x.iter().map(|v| &v.content).collect::<Vec<_>>();
        let ys = y.iter().map(|v| &v.content).collect::<Vec<_>>();
        for op in capture_diff_slices(Algorithm::Myers, &xs, &ys) {
            if op.tag() == DiffTag::Equal {
                continue;
            }
            let mut l = op.old_range();
            let mut r = op.new_range();
            if key.kind == "PageText" {
                let words = |items: &[Item]| {
                    items
                        .iter()
                        .flat_map(|i| i.content.text.split_whitespace())
                        .collect::<Vec<_>>()
                        .join(" ")
                };
                if words(&x[l.clone()]) == words(&y[r.clone()]) {
                    continue;
                }
            }
            while !l.is_empty() || !r.is_empty() {
                let p = l.next().map(|i| &x[i]);
                let q = r.next().map(|i| &y[i]);
                result.push(PageDifference {
                    kind: if p.is_none() {
                        DifferenceKind::RightOnly
                    } else if q.is_none() {
                        DifferenceKind::LeftOnly
                    } else {
                        DifferenceKind::Modified
                    },
                    element_kind: key.kind.clone(),
                    left: p.map(|i| i.mark.clone()),
                    right: q.map(|i| i.mark.clone()),
                    measure_index: key.change,
                });
            }
        }
    }
    Some(result)
}
