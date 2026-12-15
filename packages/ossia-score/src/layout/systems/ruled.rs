use super::{rounded, sorted_unique, AppError, StaffGeometry, StaffKind, SvgElement, SvgObject};

pub(super) fn groups(
    elements: &[SvgElement],
    objects: &[SvgObject],
    staff_kinds: &[StaffKind],
) -> Result<(f64, Vec<Vec<StaffGeometry>>), AppError> {
    let horizontal: Vec<_> = elements
        .iter()
        .filter(|e| {
            e.kind == "line" && (e.bbox.y1 - e.bbox.y0).abs() < 1e-6 && e.bbox.x1 - e.bbox.x0 > 5.
        })
        .collect();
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
    if ys.len() < 5 {
        return Err(AppError::unsupported("no five-line staff geometry"));
    }
    let gaps: Vec<_> = ys
        .windows(2)
        .map(|w| rounded(w[1] - w[0], 1000.))
        .filter(|n| *n > 0.)
        .collect();
    let unique = sorted_unique(gaps.clone());
    let staff_space = *unique
        .iter()
        .max_by(|a, b| {
            let ac = gaps.iter().filter(|g| (**g - **a).abs() < 1e-6).count();
            let bc = gaps.iter().filter(|g| (**g - **b).abs() < 1e-6).count();
            ac.cmp(&bc).then_with(|| b.total_cmp(a))
        })
        .ok_or_else(|| AppError::unsupported("staff spacing unavailable"))?;
    let mut runs: Vec<Vec<f64>> = vec![vec![ys[0]]];
    for &y in &ys[1..] {
        if y - runs.last().unwrap().last().unwrap() >= staff_space * 1.6 {
            runs.push(Vec::new());
        }
        runs.last_mut().unwrap().push(y);
    }
    let matches = |kind: StaffKind, lines: usize| match kind {
        StaffKind::Notation | StaffKind::Percussion => lines == 5,
        StaffKind::Tablature => (3..=8).contains(&lines),
    };
    let mut staves = Vec::new();
    for run in runs {
        if !staff_kinds.iter().any(|kind| matches(*kind, run.len())) {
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
                source_index: staves.len() % staff_kinds.len(),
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
            .chunk_by(|(_, upper), (_, lower)| joined(upper, lower, elements, staff_space))
            .collect::<Vec<_>>()
    } else {
        // Plain SVG and non-local engraving IDs only support complete systems.
        if !staves.len().is_multiple_of(staff_kinds.len()) {
            return Err(AppError::unsupported(
                "source staff mapping does not match SVG",
            ));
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
        result.push(group.iter().map(|(_, staff)| staff.clone()).collect());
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
    upper: &StaffGeometry,
    lower: &StaffGeometry,
    elements: &[SvgElement],
    space: f64,
) -> bool {
    elements.iter().any(|e| {
        e.kind == "rect"
            && e.bbox.x1 - e.bbox.x0 <= 0.5 * space
            && (e.bbox.x0 - upper.x0).abs() < 0.5 * space
            && (e.bbox.x0 - lower.x0).abs() < 0.5 * space
            && e.bbox.y0 <= upper.top + 0.25 * space
            && e.bbox.y1 >= lower.bot - 0.25 * space
    })
}
