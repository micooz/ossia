//! Reject an ambiguous empty measure when a multi-rest resembles a percussion clef.
use super::{InkMask, RecognizedPage};
use anyhow::{bail, Result};

pub(super) fn reject_suspected_multirest(page: &RecognizedPage, mask: &InkMask) -> Result<()> {
    for (index, symbol) in page.symbols.iter().enumerate() {
        let Some(reading) = page.readings.get(&index) else {
            continue;
        };
        if symbol.probability < 0.5
            || reading.heads.get("cls").and_then(|h| h.value.as_str()) != Some("clef_perc")
        {
            continue;
        }
        let (Some(staff_id), Some(bar)) = (symbol.staff, symbol.bar) else {
            continue;
        };
        let Some(staff) = page.staves.get(staff_id) else {
            continue;
        };
        let Some(measure) = staff.bars.get(bar).and_then(|&id| page.symbols.get(id)) else {
            continue;
        };
        let x = (symbol.bounds[0] + symbol.bounds[2]) * 0.5;
        let width = measure.bounds[2] - measure.bounds[0];
        if width <= 0.0
            || x < measure.bounds[0] + width * 0.3
            || x > measure.bounds[2] - width * 0.3
        {
            continue;
        }
        let has_music = page.symbols.iter().enumerate().any(|(i, s)| {
            s.staff == Some(staff_id)
                && s.bar == Some(bar)
                && page.readings.get(&i).is_some_and(|r| {
                    r.real >= 0.5
                        && r.heads
                            .get("cls")
                            .and_then(|h| h.value.as_str())
                            .is_some_and(|c| {
                                c.starts_with("note_")
                                    || c.starts_with("rest_")
                                    || c.starts_with("mRest")
                            })
                })
        });
        if has_music {
            continue;
        }
        let left = (symbol.bounds[0] - staff.spacing * 0.5).floor().max(0.0) as usize;
        let right = (symbol.bounds[2] + staff.spacing * 0.5)
            .ceil()
            .min(mask.width as f64) as usize;
        let top = (staff.top - 3.0 * staff.spacing).floor().max(0.0) as usize;
        let bottom = (staff.top - 0.3 * staff.spacing)
            .ceil()
            .clamp(0.0, mask.height as f64) as usize;
        if left >= right || top >= bottom {
            continue;
        }
        let ink = (top..bottom)
            .map(|y| {
                mask.data[y * mask.width + left..y * mask.width + right]
                    .iter()
                    .filter(|&&v| v != 0)
                    .count()
            })
            .sum::<usize>();
        if ink as f64 >= staff.spacing * 0.5 {
            bail!("Copisteria detected a possible multi-measure rest but cannot read its count; use another recognition service");
        }
    }
    Ok(())
}
