use super::ScoreIndex;
use ossia_types::{AppError, ErrorCode, LocatedRegion, LocationCapability, Locator};

/// Resolve a named voice on its home staff or a staff-wide selection where notes are printed.
pub fn resolve_locator(index: &ScoreIndex, locator: &Locator) -> Result<LocatedRegion, AppError> {
    if locator.measure_start == 0 || locator.measure_end < locator.measure_start {
        return Err(AppError::new(
            ErrorCode::InvalidRequest,
            "invalid measure range",
        ));
    }
    let staff = index
        .staves
        .get(locator.staff_index)
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "staff not found"))?;
    let names: Vec<_> = if let Some(name) = &locator.voice {
        if !staff.voices.contains(name) {
            return Err(AppError::new(
                ErrorCode::NotFound,
                "voice not found on staff",
            ));
        }
        vec![name]
    } else {
        staff.voices.iter().collect()
    };
    let mut spans = Vec::new();
    let mut reason = None;
    let rendered = index.rendered_measure_sequence();
    if !rendered.is_empty() {
        let start = (locator.measure_start - 1) as usize;
        let end = (locator.measure_end as usize).min(rendered.len());
        let mut seen = std::collections::HashSet::new();
        for measure in rendered.get(start..end).unwrap_or_default() {
            for item in &measure.measures {
                if names.contains(&&item.voice)
                    && seen.insert((item.span.byte_start, item.span.byte_end))
                {
                    spans.push(item.span);
                }
            }
        }
    } else {
        let in_range = |m: &&super::Measure| {
            m.measure_end >= locator.measure_start && m.measure_start <= locator.measure_end
        };
        for name in names {
            if let Some(voice) = index.voice(name) {
                if voice.capability != LocationCapability::Measure {
                    reason = voice.reason.clone();
                }
                spans.extend(
                    voice
                        .indexed_measures()
                        .filter(in_range)
                        .filter(|m| {
                            locator.voice.is_some()
                                || !index.display.split.contains(&m.span.byte_start)
                        })
                        .map(|m| m.span),
                );
            }
        }
        if locator.voice.is_none() {
            if let Some(display) = index.display.by_staff.get(&staff.staff_index) {
                spans.extend(display.iter().filter(in_range).map(|m| m.span));
                spans.sort_by_key(|span| span.byte_start);
            }
        }
    }
    let capability = if reason.is_some() {
        spans.clear();
        LocationCapability::AnchorOnly
    } else if spans.is_empty() {
        reason = Some("no-hit".into());
        LocationCapability::None
    } else {
        LocationCapability::Measure
    };
    Ok(LocatedRegion {
        locator: locator.clone(),
        spans,
        capability,
        reason,
    })
}
