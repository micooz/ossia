//! Pitch and voice events decoded from a staff's contextual symbol readings.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::{ModelMetadata, Reading, Symbol};
use anyhow::{bail, Context, Result};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Musical event category in a recognized measure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventKind {
    Note,
    Rest,
    MeasureRest,
}

/// Context-model probability distributions used for rhythm decoding.
#[derive(Clone, Debug)]
pub struct RhythmEvidence {
    pub beats: Vec<f64>,
    pub fractions: Vec<f64>,
    pub tuplets: Vec<f64>,
}

/// A notated event before rhythm, ties and directions are assembled.
#[derive(Clone, Debug)]
pub struct NotatedEvent {
    pub symbol: usize,
    pub x: f64,
    pub kind: EventKind,
    pub note_type: String,
    pub dots: u8,
    pub voice: u8,
    pub chord: bool,
    pub grace: String,
    pub tuplet: String,
    pub step: Option<char>,
    pub octave: Option<i32>,
    pub alter: i32,
    pub accidental: Option<String>,
    pub tie: bool,
    pub unpitched: bool,
    pub stem: Option<String>,
    /// Recognized articulations, techniques and ornaments attached to this note.
    pub marks: Vec<String>,
    pub onset: Option<f64>,
    pub onset_probability: f64,
    /// Rhythm evidence retained when a measure repeat copies this event.
    pub rhythm_evidence: Option<RhythmEvidence>,
    /// The event was copied from an earlier measure.
    pub copied: bool,
}

/// State and location of the measure being interpreted.
pub struct BarState<'a> {
    pub staff: usize,
    pub bar: usize,
    pub clef: &'a str,
    pub key: i32,
    pub spacing: f64,
}

fn head_str<'a>(reading: &'a Reading, name: &str) -> Result<&'a str> {
    reading
        .heads
        .get(name)
        .and_then(|v| v.value.as_str())
        .with_context(|| format!("missing {name} reading"))
}
fn head_int(reading: &Reading, name: &str) -> Result<i32> {
    Ok(reading
        .heads
        .get(name)
        .and_then(|v| v.value.as_i64())
        .with_context(|| format!("missing {name} reading"))? as i32)
}
fn cx(s: &Symbol) -> f64 {
    (s.bounds[0] + s.bounds[2]) / 2.0
}
fn cy(s: &Symbol) -> f64 {
    (s.bounds[1] + s.bounds[3]) / 2.0
}
fn center(clef: &str) -> i32 {
    match clef {
        "G2" => 34,
        "G1" => 36,
        "F4" => 22,
        "F3" => 24,
        "F5" => 20,
        "C1" => 32,
        "C2" => 30,
        "C3" => 28,
        "C4" => 26,
        "C5" => 24,
        "G2_8b" => 27,
        "G2_8a" => 41,
        "G2_15b" => 20,
        "G2_15a" => 48,
        "F4_8b" => 15,
        "F4_8a" => 29,
        "F4_15b" => 8,
        "F4_15a" => 36,
        _ => 34,
    }
}
fn pitch(clef: &str, pos: i32) -> (char, i32) {
    let i = center(clef) + pos;
    let step = ['C', 'D', 'E', 'F', 'G', 'A', 'B'][i.rem_euclid(7) as usize];
    (step, i.div_euclid(7))
}
fn key_alter(step: char, key: i32) -> i32 {
    if key > 0
        && "FCGDAEB"
            .chars()
            .take(key.min(7) as usize)
            .any(|s| s == step)
    {
        1
    } else if key < 0
        && "BEADGCF"
            .chars()
            .take((-key).min(7) as usize)
            .any(|s| s == step)
    {
        -1
    } else {
        0
    }
}
pub(super) fn note_type(class: &str) -> &str {
    let typ = class.split_once('_').map(|(_, v)| v).unwrap_or("quarter");
    if [
        "long", "breve", "whole", "half", "quarter", "eighth", "16th", "32nd", "64th", "128th",
        "256", "512",
    ]
    .contains(&typ)
    {
        typ
    } else {
        "quarter"
    }
}
fn accidental(kind: &str) -> Option<(i32, &'static str, f64)> {
    Some(match kind {
        "sharp" => (1, "sharp", 0.0),
        "flat" => (-1, "flat", 0.46),
        "natural" => (0, "natural", 0.0),
        "dsharp" => (2, "double-sharp", 0.0),
        "dflat" => (-2, "flat-flat", 0.46),
        "natsharp" => (1, "natural-sharp", 0.0),
        "natflat" => (-1, "natural-flat", 0.46),
        _ => return None,
    })
}

/// Interpret note, rest and accidental glyphs assigned to one staff measure.
pub fn bar_events(
    symbols: &[Symbol],
    readings: &BTreeMap<usize, Reading>,
    meta: &ModelMetadata,
    state: BarState<'_>,
) -> Result<Vec<NotatedEvent>> {
    let BarState {
        staff,
        bar,
        clef,
        key,
        spacing,
    } = state;
    if !spacing.is_finite() || spacing <= 0.0 || !(-7..=7).contains(&key) {
        bail!("invalid Copisteria measure state");
    }
    let mut selected: Vec<usize> = symbols
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            (s.staff == Some(staff)
                && s.bar == Some(bar)
                && readings.get(&i).is_some_and(|r| r.real >= 0.5)
                && meta
                    .class(s.class_id)
                    .is_some_and(|c| !c.starts_with("measure")))
            .then_some(i)
        })
        .collect();
    selected.sort_by(|a, b| cx(&symbols[*a]).total_cmp(&cx(&symbols[*b])));
    let class_of = |i: usize| head_str(&readings[&i], "cls");
    let first = selected
        .iter()
        .filter(|i| class_of(**i).is_ok_and(|c| c.starts_with("note_") || c.starts_with("rest_")))
        .map(|i| cx(&symbols[*i]))
        .reduce(f64::min)
        .unwrap_or(f64::INFINITY);
    let clefs: Vec<(f64, &str)> = selected
        .iter()
        .filter_map(|i| {
            class_of(*i)
                .ok()
                .and_then(|c| c.strip_prefix("clef_"))
                .filter(|_| cx(&symbols[*i]) > first)
                .map(|c| (cx(&symbols[*i]), c))
        })
        .collect();
    let mut result = Vec::new();
    for &i in &selected {
        let r = &readings[&i];
        let class = class_of(i)?;
        let fam = class.split('_').next().unwrap_or(class);
        let kind = match fam {
            "note" => EventKind::Note,
            "rest" => EventKind::Rest,
            "mRest" | "multiRest" => EventKind::MeasureRest,
            _ => continue,
        };
        if kind == EventKind::MeasureRest {
            result.push(NotatedEvent {
                symbol: i,
                x: cx(&symbols[i]),
                kind,
                note_type: "quarter".into(),
                dots: 0,
                voice: 1,
                chord: false,
                grace: "none".into(),
                tuplet: "none".into(),
                step: None,
                octave: None,
                alter: 0,
                accidental: None,
                tie: false,
                unpitched: false,
                stem: None,
                marks: Vec::new(),
                onset: None,
                onset_probability: 0.0,
                rhythm_evidence: None,
                copied: false,
            });
            continue;
        }
        let mut active = clef;
        for (x, c) in &clefs {
            if *x < cx(&symbols[i]) {
                active = c;
            }
        }
        let (step, octave) = if kind == EventKind::Note {
            let (s, o) = pitch(active, head_int(r, "pos")?);
            (Some(s), Some(o))
        } else {
            (None, None)
        };
        let alter = if let Some(step) = step {
            let value = &r.heads.get("alter").context("missing alter reading")?.value;
            if value == "key" {
                key_alter(step, key)
            } else {
                value.as_i64().context("invalid alteration")? as i32
            }
        } else {
            0
        };
        let stem = symbols[i]
            .attributes
            .get("stem_dir")
            .filter(|v| *v == "up" || *v == "down")
            .cloned();
        result.push(NotatedEvent {
            symbol: i,
            x: cx(&symbols[i]),
            note_type: note_type(class).into(),
            dots: head_int(r, "dots")? as u8,
            voice: head_int(r, "voice")? as u8,
            chord: kind == EventKind::Note && r.chord.unwrap_or(0.0) > 0.5,
            grace: if kind == EventKind::Note {
                head_str(r, "grace")?.into()
            } else {
                "none".into()
            },
            tuplet: head_str(r, "tup")?.into(),
            step,
            octave,
            alter,
            accidental: None,
            tie: kind == EventKind::Note && r.tie.unwrap_or(0.0) > 0.5,
            unpitched: kind == EventKind::Note && active == "perc",
            stem,
            marks: Vec::new(),
            onset: r.onset,
            onset_probability: r.onset_probability.unwrap_or(0.0),
            rhythm_evidence: Some(RhythmEvidence {
                beats: r.onset_beats.clone(),
                fractions: r.onset_fractions.clone(),
                tuplets: r.tuplets.clone(),
            }),
            copied: false,
            kind,
        });
    }
    let mut pairs = Vec::new();
    for &i in &selected {
        let class = class_of(i)?;
        let Some(kind) = class.strip_prefix("accid_") else {
            continue;
        };
        let Some((alter, glyph, anchor)) = accidental(kind) else {
            continue;
        };
        let s = &symbols[i];
        let ay = cy(s) + anchor * spacing;
        for (j, e) in result
            .iter()
            .enumerate()
            .filter(|(_, e)| e.kind == EventKind::Note && !e.unpitched)
        {
            let n = &symbols[e.symbol];
            let gap = n.bounds[0] - s.bounds[2];
            let dy = (cy(n) - ay).abs();
            if -0.5 * spacing < gap && gap < 5.0 * spacing && dy < 0.4 * spacing {
                pairs.push(((3.0 * dy + gap.max(0.0)) / spacing, i, j, alter, glyph));
            }
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut used = HashSet::new();
    let mut glyphs = HashMap::new();
    for (_, source, event, alter, glyph) in pairs {
        if used.contains(&source) || glyphs.contains_key(&event) {
            continue;
        }
        used.insert(source);
        glyphs.insert(event, (alter, glyph));
    }
    let mut held = HashMap::new();
    for (i, e) in result
        .iter_mut()
        .enumerate()
        .filter(|(_, e)| e.kind == EventKind::Note && !e.unpitched)
    {
        let line = (e.step.unwrap(), e.octave.unwrap());
        let (rule, glyph) = if let Some((alter, glyph)) = glyphs.get(&i) {
            held.insert(line, *alter);
            (*alter, Some(*glyph))
        } else if let Some(alter) = held.get(&line) {
            (*alter, None)
        } else {
            continue;
        };
        if rule != e.alter && readings[&e.symbol].heads["alter"].probability < 0.97 {
            e.alter = rule;
        }
        if rule == e.alter {
            e.accidental = glyph.map(str::to_string);
        }
    }
    const MARKS: &[&str] = &[
        "artic_stacc",
        "artic_acc",
        "artic_ten",
        "artic_marc",
        "artic_stacciss",
        "artic_acc-soft",
        "artic_upbow",
        "artic_dnbow",
        "artic_harm",
        "artic_open",
        "artic_stop",
        "artic_snap",
        "trill",
        "mordent",
        "fermata",
    ];
    for &i in &selected {
        let class = class_of(i)?;
        let x = cx(&symbols[i]);
        let after = class == "breath" || class == "caesura";
        let candidate = result
            .iter()
            .enumerate()
            .filter(|(_, event)| {
                event.kind == EventKind::Note
                    && if after {
                        event.x < x && x - event.x < 5.0 * spacing
                    } else {
                        MARKS.contains(&class) && (event.x - x).abs() < 1.5 * spacing
                    }
            })
            .min_by(|(_, a), (_, b)| (a.x - x).abs().total_cmp(&(b.x - x).abs()))
            .map(|(index, _)| index);
        if let Some(index) = candidate {
            result[index].marks.push(class.to_owned());
        }
    }
    Ok(result)
}
