//! Assemble note events into voices, chords and exact rhythmic durations.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::{decode_rhythm, EventKind, NotatedEvent, Reading, RhythmEvent};
use anyhow::{bail, Context, Result};
use num_rational::Ratio;
use std::collections::BTreeMap;

/// A voice event or a signed gap before the next event, in quarter notes.
#[derive(Debug, PartialEq, Eq)]
pub struct VoiceItem {
    /// Index into the caller's event array; `None` denotes a timing gap.
    pub event: Option<usize>,
    pub duration: Ratio<i64>,
    /// Start or stop of a written tuplet bracket, when present.
    pub tuplet_mark: Option<&'static str>,
}

/// Reconstructed voices and the rhythm scores used for meter inference.
pub struct Voices {
    pub items: BTreeMap<u8, Vec<VoiceItem>>,
    pub scores: Vec<f64>,
}

pub(super) fn duration(kind: &str, dots: u8, tuplet: &str) -> Result<Ratio<i64>> {
    let base = match kind {
        "long" => Ratio::from_integer(16),
        "breve" => Ratio::from_integer(8),
        "whole" => Ratio::from_integer(4),
        "half" => Ratio::from_integer(2),
        "quarter" => Ratio::from_integer(1),
        "eighth" => Ratio::new(1, 2),
        "16th" => Ratio::new(1, 4),
        "32nd" => Ratio::new(1, 8),
        "64th" => Ratio::new(1, 16),
        "128th" => Ratio::new(1, 32),
        "256" => Ratio::new(1, 64),
        "512" => Ratio::new(1, 128),
        _ => Ratio::from_integer(1),
    };
    if dots > 4 {
        bail!("invalid Copisteria dot count");
    }
    let scale = 1i64 << dots;
    let value = base * Ratio::new(2 * scale - 1, scale);
    let factor = match tuplet {
        "none" | "other" => Ratio::from_integer(1),
        "3/2" => Ratio::new(2, 3),
        "2/3" => Ratio::new(3, 2),
        "5/4" => Ratio::new(4, 5),
        "6/4" => Ratio::new(4, 6),
        "4/3" => Ratio::new(3, 4),
        "7/4" => Ratio::new(4, 7),
        _ => bail!("invalid Copisteria tuplet"),
    };
    Ok(value * factor)
}

/// Group events into voices and assign rhythmic durations using context predictions.
/// Event onsets, chord membership and tuplet values are updated in place.
pub fn assemble_voices(
    events: &mut [NotatedEvent],
    readings: &BTreeMap<usize, Reading>,
    spacing: f64,
    single_staff_part: bool,
    bar_length_ticks: Option<usize>,
) -> Result<Voices> {
    if !spacing.is_finite() || spacing <= 0.0 || events.iter().any(|e| !e.x.is_finite()) {
        bail!("invalid Copisteria voice geometry");
    }
    let mut sorted: Vec<_> = (0..events.len()).collect();
    sorted.sort_by(|a, b| events[*a].x.total_cmp(&events[*b].x));
    let mut groups: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
    let mut voice_order = Vec::new();
    for i in sorted {
        if !groups.contains_key(&events[i].voice) {
            voice_order.push(events[i].voice);
        }
        groups.entry(events[i].voice).or_default().push(i);
    }
    let strict = single_staff_part && groups.len() == 1;
    let mut result = BTreeMap::new();
    let mut scores_by_voice = BTreeMap::new();
    for (voice, list) in groups {
        let roots: Vec<_> = list
            .iter()
            .copied()
            .filter(|i| {
                events[*i].kind == EventKind::Note
                    && events[*i].grace == "none"
                    && !events[*i].chord
            })
            .collect();
        let mut members: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        let mut order = Vec::new();
        for i in list {
            if events[i].kind == EventKind::Note && events[i].chord && events[i].grace == "none" {
                let root = roots
                    .iter()
                    .copied()
                    .filter(|r| (events[*r].x - events[i].x).abs() <= 1.5 * spacing)
                    .min_by(|a, b| {
                        (events[*a].x - events[i].x)
                            .abs()
                            .total_cmp(&(events[*b].x - events[i].x).abs())
                    });
                if let Some(root) = root {
                    members.entry(root).or_default().push(i);
                    continue;
                }
                events[i].chord = false;
            }
            order.push(i);
        }
        let mut rhythm_indices = Vec::new();
        let mut rhythm = Vec::new();
        for &i in &order {
            let event = &events[i];
            if event.grace != "none" || event.kind == EventKind::MeasureRest {
                continue;
            }
            let (beats, fractions, tuplets) = if let Some(evidence) = &event.rhythm_evidence {
                (&evidence.beats, &evidence.fractions, &evidence.tuplets)
            } else {
                let r = readings
                    .get(&event.symbol)
                    .context("missing Copisteria event reading")?;
                (&r.onset_beats, &r.onset_fractions, &r.tuplets)
            };
            if beats.is_empty() || fractions.is_empty() {
                continue;
            }
            rhythm_indices.push(i);
            rhythm.push(RhythmEvent {
                note_type: event.note_type.clone(),
                dots: event.dots,
                tuplet: event.tuplet.clone(),
                beat_probabilities: beats.clone(),
                fraction_probabilities: fractions.clone(),
                tuplet_probabilities: (!tuplets.is_empty()).then(|| tuplets.clone()),
                onset: event.onset,
                onset_probability: event.onset_probability,
            });
        }
        if let Some(score) = decode_rhythm(&mut rhythm, strict, bar_length_ticks)? {
            scores_by_voice.insert(voice, score);
        }
        for (i, decoded) in rhythm_indices.into_iter().zip(rhythm) {
            events[i].onset = decoded.onset;
            events[i].onset_probability = decoded.onset_probability;
            events[i].tuplet = decoded.tuplet;
        }
        let mut output = Vec::new();
        let mut cursor = Ratio::from_integer(0);
        for i in order {
            let event = &events[i];
            let dur = if event.grace != "none" {
                Ratio::from_integer(0)
            } else {
                duration(&event.note_type, event.dots, &event.tuplet)?
            };
            if event.grace == "none" && event.onset_probability >= 0.6 {
                if let Some(onset) = event.onset {
                    if !onset.is_finite() || !(-1000.0..=1000.0).contains(&onset) {
                        bail!("invalid Copisteria onset");
                    }
                    let at = Ratio::new((onset * 48.0).round_ties_even() as i64, 48);
                    if at != cursor {
                        output.push(VoiceItem {
                            event: None,
                            duration: at - cursor,
                            tuplet_mark: None,
                        });
                        cursor = at;
                    }
                }
            }
            output.push(VoiceItem {
                event: Some(i),
                duration: dur,
                tuplet_mark: None,
            });
            cursor += dur;
            if let Some(group) = members.get(&i) {
                let tuplet = events[i].tuplet.clone();
                for &member in group {
                    events[member].tuplet.clone_from(&tuplet);
                    output.push(VoiceItem {
                        event: Some(member),
                        duration: dur,
                        tuplet_mark: None,
                    });
                }
            }
        }
        mark_tuplets(&mut output, events)?;
        result.insert(voice, output);
    }
    let scores = voice_order
        .into_iter()
        .filter_map(|voice| scores_by_voice.get(&voice).copied())
        .collect();
    Ok(Voices {
        items: result,
        scores,
    })
}

fn mark_tuplets(output: &mut [VoiceItem], events: &[NotatedEvent]) -> Result<()> {
    let mut run: Vec<usize> = Vec::new();
    let mut nominal = Ratio::from_integer(0);
    let mut target = Ratio::from_integer(0);
    let mut last_tuplet = String::new();
    fn close(output: &mut [VoiceItem], run: &mut Vec<usize>) {
        if run.len() > 1 {
            output[*run.last().unwrap()].tuplet_mark = Some("stop");
        } else if let Some(&i) = run.first() {
            output[i].tuplet_mark = None;
        }
        run.clear();
    }
    for i in 0..output.len() {
        let Some(index) = output[i].event else {
            close(output, &mut run);
            continue;
        };
        let event = &events[index];
        if event.chord || event.grace != "none" {
            continue;
        }
        if event.tuplet == "none" || event.tuplet == "other" {
            close(output, &mut run);
            continue;
        }
        let count: i64 = event
            .tuplet
            .split('/')
            .next()
            .unwrap()
            .parse()
            .context("invalid tuplet")?;
        if run.is_empty() || last_tuplet != event.tuplet {
            close(output, &mut run);
            nominal = Ratio::from_integer(0);
            target = duration(&event.note_type, 0, "none")? * count;
            output[i].tuplet_mark = Some("start");
            last_tuplet.clone_from(&event.tuplet);
        }
        run.push(i);
        nominal += duration(&event.note_type, event.dots, "none")?;
        if nominal >= target {
            close(output, &mut run);
        }
    }
    close(output, &mut run);
    Ok(())
}
