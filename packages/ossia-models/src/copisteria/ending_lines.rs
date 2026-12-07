//! Locate ending brackets in the source image rather than the detected numeral box.
use super::{InkMask, RecognizedPage};

pub(super) fn attach_ending_spans(page: &mut RecognizedPage, mask: &InkMask, last_page: bool) {
    for index in 0..page.symbols.len() {
        let Some(reading) = page.readings.get(&index) else {
            continue;
        };
        if reading.real < 0.5
            || !reading
                .heads
                .get("cls")
                .and_then(|h| h.value.as_str())
                .is_some_and(|s| s.starts_with("ending_"))
        {
            continue;
        }
        let symbol = &page.symbols[index];
        let (Some(staff_id), Some(bar)) = (symbol.staff, symbol.bar) else {
            continue;
        };
        let Some(staff) = page.staves.get(staff_id) else {
            continue;
        };
        let Some(system) = staff.system.and_then(|i| page.systems.get(i)) else {
            continue;
        };
        let Some(local) = system.staves.iter().position(|&v| v == staff_id) else {
            continue;
        };
        let Some(columns) = system.columns.get(local) else {
            continue;
        };
        let Some(&start_column) = columns.get(bar) else {
            continue;
        };
        let sp = staff.spacing;
        let start = (symbol.bounds[2] + sp * 0.3).round().max(0.0) as usize;
        let right = staff.right.ceil().min(mask.width as f64) as usize;
        if start >= right || sp < 1.0 {
            continue;
        }
        let y0 = (symbol.bounds[1] - 2.0 * sp).floor().max(0.0) as usize;
        let y1 = (symbol.bounds[1] + 0.2 * sp).ceil().min(mask.height as f64) as usize;
        let mut best = start;
        for y in y0..y1 {
            if mask.data[y * mask.width + start] == 0 {
                continue;
            }
            let mut end = start;
            let mut gap = 0;
            for x in start..right {
                if mask.data[y * mask.width + x] != 0 {
                    end = x;
                    gap = 0;
                } else {
                    gap += 1;
                    if gap > (sp * 0.15).ceil() as usize {
                        break;
                    }
                }
            }
            best = best.max(end);
        }
        if (best - start) as f64 <= 2.0 * sp {
            continue;
        }
        let Some((end_bar, distance)) = staff
            .bars
            .iter()
            .enumerate()
            .skip(bar)
            .filter_map(|(i, &id)| {
                page.symbols
                    .get(id)
                    .map(|s| (i, (s.bounds[2] - best as f64).abs()))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
        else {
            continue;
        };
        if distance > sp * 1.5 {
            continue;
        }
        // A line reaching the end of a system may continue on the next system.
        if end_bar + 1 == staff.bars.len()
            && (!last_page || staff.system.is_some_and(|i| i + 1 < page.systems.len()))
        {
            continue;
        }
        let Some(&end_column) = columns.get(end_bar) else {
            continue;
        };
        if end_column < start_column {
            continue;
        }
        let span = end_column - start_column + 1;
        page.symbols[index]
            .attributes
            .insert("ossia_ending_span".into(), span.to_string());
    }
}
