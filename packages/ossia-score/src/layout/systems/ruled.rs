use super::{rounded, sorted_unique, AppError, StaffGeometry, StaffKind, SvgElement, SvgObject};

pub(super) fn groups(
    elements: &[SvgElement],
    objects: &[SvgObject],
    staff_kinds: &[StaffKind],
) -> Result<(f64, Vec<Vec<StaffGeometry>>), AppError> {
    let mut horizontal: Vec<_> = elements
        .iter()
        .filter(|e| {
            e.kind == "line" && (e.bbox.y1 - e.bbox.y0).abs() < 1e-6 && e.bbox.x1 - e.bbox.x0 > 5.
        })
        .collect();
    // One-line percussion has no interline spacing. Identify it by a
    // short engraved bar centered on the rule, independently of five-line runs.
    let mut singles = Vec::new();
    if staff_kinds.contains(&StaffKind::Percussion) {
        horizontal.retain(|line| {
            let rule = line.bbox;
            let Some(bar) = objects.iter().find(|o| {
                !o.hit_only
                    && o.kind == "BarLine"
                    && o.staff_index.and_then(|i| staff_kinds.get(i))
                        == Some(&StaffKind::Percussion)
                    && (o.bbox.center().1 - rule.y0).abs() < 0.1
                    && o.bbox.y1 - o.bbox.y0 < 3.
                    && (o.bbox.x1 - rule.x1).abs() < 0.5
            }) else {
                return true;
            };
            singles.push((
                1,
                StaffGeometry {
                    source_index: 0,
                    top: bar.bbox.y0,
                    bot: bar.bbox.y1,
                    x0: rule.x0,
                    x1: rule.x1,
                },
            ));
            false
        });
    }
    // Staff rules share horizontal endpoints; isolated tuplet brackets or ledger
    // lines near a staff must not become extra staff rules.
    let lines: Vec<_> = horizontal
        .iter()
        .copied()
        .filter(|line| {
            sorted_unique(
                horizontal
                    .iter()
                    .filter(|other| {
                        (other.bbox.x0 - line.bbox.x0).abs() < 0.01
                            && (other.bbox.x1 - line.bbox.x1).abs() < 0.01
                    })
                    .map(|other| rounded(other.bbox.y0, 1000.))
                    .collect(),
            )
            .len()
                >= 3
        })
        .collect();
    let ys = sorted_unique(lines.iter().map(|e| rounded(e.bbox.y0, 1000.)).collect());
    if ys.len() < 5 && singles.is_empty() {
        return Err(AppError::unsupported("no five-line staff geometry"));
    }
    let gaps: Vec<_> = ys
        .windows(2)
        .map(|w| rounded(w[1] - w[0], 1000.))
        .filter(|n| *n > 0.)
        .collect();
    let unique = sorted_unique(gaps.clone());
    // LilyPond uses staff spaces as SVG units, including on single-line pages.
    let staff_space = unique
        .iter()
        .max_by(|a, b| {
            let ac = gaps.iter().filter(|g| (**g - **a).abs() < 1e-6).count();
            let bc = gaps.iter().filter(|g| (**g - **b).abs() < 1e-6).count();
            ac.cmp(&bc).then_with(|| b.total_cmp(a))
        })
        .copied()
        .unwrap_or(1.);
    let mut runs: Vec<Vec<f64>> = Vec::new();
    for &y in &ys {
        if runs.is_empty() || y - runs.last().unwrap().last().unwrap() >= staff_space * 1.6 {
            runs.push(Vec::new());
        }
        runs.last_mut().unwrap().push(y);
    }
    let matches = |kind: StaffKind, lines: usize| match kind {
        StaffKind::Notation => lines == 5,
        StaffKind::Percussion => matches!(lines, 1 | 5),
        StaffKind::Tablature => (3..=8).contains(&lines),
    };
    let mut staves = Vec::new();
    for run in runs {
        if run.len() == 1 || !staff_kinds.iter().any(|kind| matches(*kind, run.len())) {
            continue;
        }
        let line_count = run.len();
        let top = run[0];
        let bot = run[line_count - 1];
        let ls: Vec<_> = lines
            .iter()
            .filter(|l| (l.bbox.y0 - top).abs() < 1e-3 || (l.bbox.y0 - bot).abs() < 1e-3)
            .collect();
        staves.push((
            line_count,
            StaffGeometry {
                source_index: 0,
                top,
                bot,
                x0: ls.iter().map(|l| l.bbox.x0).fold(f64::INFINITY, f64::min),
                x1: ls
                    .iter()
                    .map(|l| l.bbox.x1)
                    .fold(f64::NEG_INFINITY, f64::max),
            },
        ));
    }
    if !singles.is_empty() {
        staves.extend(singles);
        staves.sort_by(|a, b| a.1.top.total_cmp(&b.1.top));
    }
    let engraved = (staff_kinds.len() > 1)
        .then(|| {
            staves
                .iter()
                .map(|(_, staff)| barline_staff(staff, objects, staff_kinds.len()))
                .collect::<Option<Vec<_>>>()
        })
        .flatten();
    let groups = if let Some(indices) = engraved {
        for ((_, staff), index) in staves.iter_mut().zip(indices) {
            staff.source_index = index;
        }
        // LilyPond joins the visible rows with a system-start bar. A single
        // visible staff has no connector, even between two multi-staff systems.
        staves
            .chunk_by(|upper, lower| joined(upper, lower, elements, staff_space))
            .collect::<Vec<_>>()
    } else {
        // Plain SVG and non-local engraving IDs only support complete systems.
        if !staves.len().is_multiple_of(staff_kinds.len()) {
            return Err(AppError::unsupported(
                "source staff mapping does not match SVG",
            ));
        }
        for (i, (_, staff)) in staves.iter_mut().enumerate() {
            staff.source_index = i % staff_kinds.len();
        }
        staves.chunks(staff_kinds.len()).collect()
    };
    let mut result = Vec::new();
    for group in groups {
        if group
            .windows(2)
            .any(|pair| pair[0].1.source_index >= pair[1].1.source_index)
            || group
                .iter()
                .any(|(lines, staff)| !matches(staff_kinds[staff.source_index], *lines))
        {
            return Err(AppError::unsupported(
                "source staff mapping does not match SVG",
            ));
        }
        let mut rows: Vec<_> = group.iter().map(|(_, staff)| staff.clone()).collect();
        if rows.len() < staff_kinds.len() {
            add_unruled_staves(&mut rows, elements, objects, staff_kinds, staff_space);
        }
        result.push(rows);
    }
    Ok((staff_space, result))
}

// Unlike ledger-line notes, barlines are centered on their own staff.
fn barline_staff(staff: &StaffGeometry, objects: &[SvgObject], count: usize) -> Option<usize> {
    let mut bars = objects.iter().filter(|o| {
        !o.hit_only && o.kind == "BarLine" && (staff.top..=staff.bot).contains(&o.bbox.center().1)
    });
    let index = bars.next()?.staff_index?;
    (index < count && bars.all(|bar| bar.staff_index == Some(index))).then_some(index)
}

fn joined(
    (upper_lines, upper): &(usize, StaffGeometry),
    (lower_lines, lower): &(usize, StaffGeometry),
    elements: &[SvgElement],
    space: f64,
) -> bool {
    // A system connector ends on the outer rule, even when the bar
    // extends above or below a single percussion line.
    let top = if *upper_lines == 1 {
        (upper.top + upper.bot) / 2.
    } else {
        upper.top
    };
    let bot = if *lower_lines == 1 {
        (lower.top + lower.bot) / 2.
    } else {
        lower.bot
    };
    elements.iter().any(|e| {
        e.kind == "rect"
            && e.bbox.x1 - e.bbox.x0 <= 0.5 * space
            && (e.bbox.x0 - upper.x0).abs() < 0.5 * space
            && (e.bbox.x0 - lower.x0).abs() < 0.5 * space
            && e.bbox.y0 <= top + 0.25 * space
            && e.bbox.y1 >= bot - 0.25 * space
    })
}

// A staff with an omitted StaffSymbol still has barlines. Require a shared
// system connector and a matching right edge so cutaway staves stay absent.
fn add_unruled_staves(
    rows: &mut Vec<StaffGeometry>,
    elements: &[SvgElement],
    objects: &[SvgObject],
    kinds: &[StaffKind],
    space: f64,
) {
    let (x0, x1) = (rows[0].x0, rows[0].x1);
    let Some(connector) = elements.iter().find(|e| {
        e.kind == "rect"
            && e.bbox.x1 - e.bbox.x0 <= 0.5 * space
            && (e.bbox.x0 - x0).abs() < 0.5 * space
            && e.bbox.y0 <= rows[0].top + 0.25 * space
            && e.bbox.y1 >= rows.last().unwrap().bot - 0.25 * space
    }) else {
        return;
    };
    for (index, kind) in kinds.iter().enumerate() {
        if *kind != StaffKind::Notation || rows.iter().any(|row| row.source_index == index) {
            continue;
        }
        let mut bars = objects.iter().filter(|o| {
            !o.hit_only
                && o.kind == "BarLine"
                && o.staff_index == Some(index)
                && (o.bbox.x1 - x1).abs() < 0.5 * space
                && (connector.bbox.y0..=connector.bbox.y1).contains(&o.bbox.center().1)
        });
        let Some(bar) = bars.next() else { continue };
        let (top, bot) = (bar.bbox.y0, bar.bbox.y1);
        if bars.next().is_some()
            || rows.iter().any(|row| {
                if row.source_index < index {
                    row.bot >= top
                } else {
                    row.top <= bot
                }
            })
        {
            continue;
        }
        let pos = rows.partition_point(|row| row.source_index < index);
        rows.insert(
            pos,
            StaffGeometry {
                source_index: index,
                top,
                bot,
                x0,
                x1,
            },
        );
    }
}
