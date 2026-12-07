//! Infer missed measure lines from overfull voices and full-height ink strokes.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::{
    events::note_type, ink_run, voices::duration, BoxStaff, BoxSystem, InkMask, Reading, Symbol,
};
use anyhow::{bail, Context, Result};
use num_rational::Ratio;
use std::collections::BTreeMap;

struct Event {
    x: f64,
    bounds: [f64; 4],
    duration: Ratio<i64>,
}
fn bar_length(time: &str) -> Option<Ratio<i64>> {
    let (a, b) = time.split_once('/')?;
    let a: i64 = a.parse().ok()?;
    let b: i64 = b.parse().ok()?;
    if a <= 0 || b <= 0 {
        return None;
    }
    Some(Ratio::new(a.checked_mul(4)?, b))
}
fn head<'a>(reading: &'a Reading, name: &str) -> Result<&'a serde_json::Value> {
    Ok(&reading
        .heads
        .get(name)
        .with_context(|| format!("missing Copisteria {name} reading"))?
        .value)
}

/// Locate missed bar lines, keyed by the top staff of each system.
pub fn missed_bar_lines(
    symbols: &[Symbol],
    staves: &[BoxStaff],
    systems: &[BoxSystem],
    readings: &BTreeMap<usize, Reading>,
    mask: &InkMask,
) -> Result<BTreeMap<usize, Vec<f64>>> {
    if mask.width.checked_mul(mask.height) != Some(mask.data.len()) {
        bail!("invalid Copisteria revision ink mask");
    }
    let mut times = BTreeMap::new();
    let mut current = None;
    for (n, system) in systems.iter().enumerate() {
        if system.staves.len() != system.columns.len() {
            bail!("invalid Copisteria revision columns");
        }
        let count = 1 + system.columns.iter().flatten().copied().max().unwrap_or(0);
        for col in 0..count {
            for (pos, &k) in system.staves.iter().enumerate() {
                let staff = staves.get(k).context("invalid Copisteria revision staff")?;
                if staff.bars.len() != system.columns[pos].len() {
                    bail!("invalid Copisteria revision bars");
                }
                for (j, i) in staff.bars.iter().enumerate() {
                    if system.columns[pos][j] == col {
                        if let Some(time) = readings
                            .get(i)
                            .and_then(|r| r.heads.get("time"))
                            .and_then(|h| h.value.as_str())
                            .filter(|v| *v != "other")
                        {
                            current = Some(time.to_owned());
                        }
                    }
                }
            }
            times.insert((n, col), current.clone());
        }
    }
    let mut output: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
    for (n, system) in systems.iter().enumerate() {
        for (pos, &k) in system.staves.iter().enumerate() {
            let staff = &staves[k];
            for j in 0..staff.bars.len() {
                let Some(length) = times
                    .get(&(n, system.columns[pos][j]))
                    .and_then(|v| v.as_deref())
                    .and_then(bar_length)
                else {
                    continue;
                };
                let mut voices: BTreeMap<i64, Vec<Event>> = BTreeMap::new();
                let mut heads = Vec::new();
                for (i, symbol) in symbols.iter().enumerate() {
                    if symbol.staff != Some(k) || symbol.bar != Some(j) {
                        continue;
                    }
                    let Some(reading) = readings.get(&i).filter(|r| r.real >= 0.5) else {
                        continue;
                    };
                    let class = head(reading, "cls")?
                        .as_str()
                        .context("invalid Copisteria class reading")?;
                    let family = class.split('_').next().unwrap_or(class);
                    if family != "note" && family != "rest" {
                        continue;
                    }
                    if family == "note" {
                        heads.push(symbol.bounds);
                        if reading.chord.unwrap_or(0.0) > 0.5
                            || head(reading, "grace")?.as_str().unwrap_or("none") != "none"
                        {
                            continue;
                        }
                    }
                    let dots = head(reading, "dots")?
                        .as_u64()
                        .context("invalid Copisteria dots")?;
                    let dots = u8::try_from(dots).context("invalid Copisteria dots")?;
                    let tuplet = head(reading, "tup")?
                        .as_str()
                        .context("invalid Copisteria tuplet")?;
                    let voice = head(reading, "voice")?
                        .as_i64()
                        .context("invalid Copisteria voice")?;
                    voices.entry(voice).or_default().push(Event {
                        x: (symbol.bounds[0] + symbol.bounds[2]) / 2.0,
                        bounds: symbol.bounds,
                        duration: duration(note_type(class), dots, tuplet)?,
                    });
                }
                for events in voices.values_mut() {
                    events.sort_by(|a, b| a.x.total_cmp(&b.x));
                    let total: Ratio<i64> = events.iter().map(|e| e.duration).sum();
                    if total < length * Ratio::new(7, 4) {
                        continue;
                    }
                    let mut accumulated = Ratio::from_integer(0);
                    for pair in events.windows(2) {
                        accumulated += pair[0].duration;
                        if !(accumulated / length).is_integer() {
                            continue;
                        }
                        let mut candidates = Vec::new();
                        let from = pair[0].bounds[2].trunc() as isize;
                        let to = pair[1].bounds[0].trunc() as isize;
                        for x in from..=to {
                            if ink_run(mask, x as f64, staff.top + 1.0, staff.bottom - 1.0, 1)
                                >= 0.9
                                && !heads.iter().any(|h| {
                                    h[0] - 0.4 * staff.spacing <= x as f64
                                        && x as f64 <= h[2] + 0.4 * staff.spacing
                                })
                            {
                                candidates.push(x);
                            }
                        }
                        if candidates.is_empty() {
                            continue;
                        }
                        let x = candidates[candidates.len() / 2] as f64;
                        let others: Vec<_> = system.staves.iter().filter(|id| **id != k).collect();
                        let supported = others
                            .iter()
                            .filter(|id| {
                                let other = &staves[***id];
                                ink_run(mask, x, other.top + 1.0, other.bottom - 1.0, 2) >= 0.9
                            })
                            .count();
                        if others.is_empty() || supported as f64 >= others.len() as f64 / 2.0 {
                            output.entry(system.staves[0]).or_default().push(x);
                        }
                    }
                }
            }
        }
    }
    for values in output.values_mut() {
        values.sort_by(f64::total_cmp);
        values.dedup();
    }
    Ok(output)
}
