//! Interpret directions and bar markers belonging to a staff measure.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::{BoxStaff, Reading, Symbol};
use anyhow::{Context, Result};
use std::collections::BTreeMap;

/// A direction positioned horizontally in a recognised measure.
#[derive(Debug, Clone, PartialEq)]
pub struct Direction {
    pub x: f64,
    /// `dyn`, `wedge`, or `clef`.
    pub kind: &'static str,
    pub value: String,
    pub below: Option<bool>,
}

/// Bar markers and directions recognized in a staff measure.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct MeasureAnnotations {
    pub left_repeat: bool,
    pub right_bar: Option<String>,
    pub endings: Vec<String>,
    /// Number of measure columns covered by the detected ending line.
    pub ending_span: Option<usize>,
    pub multirest: bool,
    pub repeat_bar: bool,
    pub has_meter: bool,
    pub end_clef: Option<String>,
    pub directions: Vec<Direction>,
}

/// Identify printed directions and bar markers in one staff measure.
pub fn measure_annotations(
    symbols: &[Symbol],
    readings: &BTreeMap<usize, Reading>,
    staff_index: usize,
    staff: &BoxStaff,
    bar: usize,
) -> Result<MeasureAnnotations> {
    let measure = symbols
        .get(*staff.bars.get(bar).context("invalid annotation measure")?)
        .context("invalid annotation measure symbol")?;
    let mut selected: Vec<_> = symbols
        .iter()
        .enumerate()
        .filter(|(i, s)| {
            s.staff == Some(staff_index)
                && s.bar == Some(bar)
                && readings.get(i).is_some_and(|r| r.real >= 0.5)
        })
        .collect();
    let cx = |s: &Symbol| (s.bounds[0] + s.bounds[2]) / 2.0;
    selected.sort_by(|a, b| cx(a.1).total_cmp(&cx(b.1)));
    let class = |i: usize| -> Result<&str> {
        readings
            .get(&i)
            .and_then(|r| r.heads.get("cls"))
            .and_then(|h| h.value.as_str())
            .context("missing annotation class")
    };
    let first = selected
        .iter()
        .filter_map(|(i, s)| {
            class(*i)
                .ok()
                .filter(|v| v.starts_with("note_") || v.starts_with("rest_"))
                .map(|_| cx(s))
        })
        .reduce(f64::min)
        .unwrap_or(f64::INFINITY);
    let middle = (staff.top + staff.bottom) / 2.0;
    let bar_middle = (measure.bounds[0] + measure.bounds[2]) / 2.0;
    let dynamics = [
        "p", "pp", "ppp", "pppp", "ppppp", "mp", "mf", "f", "ff", "fff", "ffff", "fffff", "fp",
        "fz", "sf", "sfz", "sffz", "sfp", "sfpp", "rf", "rfz", "pf",
    ];
    let clefs = [
        "G2", "G1", "F4", "F3", "F5", "C1", "C2", "C3", "C4", "C5", "G2_8b", "G2_8a", "G2_15b",
        "G2_15a", "F4_8b", "F4_8a", "F4_15b", "F4_15a", "perc", "other",
    ];
    let mut result = MeasureAnnotations::default();
    for (i, symbol) in selected {
        let name = class(i)?;
        let family = name.split('_').next().unwrap_or(name);
        let x = cx(symbol);
        let below = (symbol.bounds[1] + symbol.bounds[3]) / 2.0 > middle;
        match family {
            "multiRest" => result.multirest = true,
            "mRpt" | "multiRpt" => result.repeat_bar = true,
            "meterSig" => result.has_meter = true,
            "dynam" => {
                if let Some(value) = name.strip_prefix("dynam_").filter(|v| dynamics.contains(v)) {
                    result.directions.push(Direction {
                        x,
                        kind: "dyn",
                        value: value.to_owned(),
                        below: Some(below),
                    });
                }
            }
            "hairpin" => {
                let value = match name {
                    "hairpin_cres" => "crescendo",
                    "hairpin_dim" => "diminuendo",
                    _ => continue,
                };
                result.directions.push(Direction {
                    x: symbol.bounds[0],
                    kind: "wedge",
                    value: value.into(),
                    below: Some(below),
                });
                result.directions.push(Direction {
                    x: symbol.bounds[2],
                    kind: "wedge",
                    value: "stop".into(),
                    below: Some(below),
                });
            }
            "barLine" => {
                if name == "barLine_repeat_start" && x < bar_middle {
                    result.left_repeat = true;
                } else if [
                    "barLine_double",
                    "barLine_final",
                    "barLine_repeat_end",
                    "barLine_dashed",
                    "barLine_dotted",
                ]
                .contains(&name)
                    && x >= bar_middle
                {
                    result.right_bar = Some(name.to_owned());
                }
            }
            "ending" => {
                result
                    .endings
                    .push(name.strip_prefix("ending_").unwrap_or("").to_owned());
                result.ending_span = symbol
                    .attributes
                    .get("ossia_ending_span")
                    .and_then(|v| v.parse().ok());
            }
            "clef" if x > first => {
                let value = name.strip_prefix("clef_").unwrap_or("");
                let value = if clefs.contains(&value) {
                    value
                } else {
                    "other"
                };
                result.end_clef = Some(value.to_owned());
                result.directions.push(Direction {
                    x,
                    kind: "clef",
                    value: value.to_owned(),
                    below: None,
                });
            }
            _ => {}
        }
    }
    Ok(result)
}
