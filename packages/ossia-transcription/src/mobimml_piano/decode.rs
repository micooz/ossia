use anyhow::{bail, Result};

pub(super) struct Note {
    pub pitch: u8,
    pub start: f64,
    pub end: f64,
    pub velocity: u8,
}
#[derive(Default)]
pub(super) struct Events {
    pub notes: Vec<Note>,
    pub pedals: Vec<(f64, f64)>,
}

fn peaks(x: &[f32], threshold: f32, radius: usize) -> Vec<Option<f32>> {
    let mut result = vec![None; x.len()];
    if x.len() <= radius * 2 {
        return result;
    }
    for n in radius..x.len() - radius {
        if x[n] <= threshold
            || (0..radius).any(|i| x[n - i] < x[n - i - 1] || x[n + i] < x[n + i + 1])
        {
            continue;
        }
        let denom = if x[n - 1] > x[n + 1] {
            x[n] - x[n + 1]
        } else {
            x[n] - x[n - 1]
        };
        let shift = if denom == 0. {
            0.
        } else {
            (x[n + 1] - x[n - 1]) / denom / 2.
        };
        result[n] = Some(shift);
    }
    result
}
fn at(frame: usize, shift: f32, duration: f64) -> f64 {
    ((frame as f64 + f64::from(shift)) / 100.).clamp(0., duration)
}

/// Decode the reference regression outputs into notes and binary sustain events.
pub(super) fn decode(outputs: &[Vec<f32>], duration: f64) -> Result<Events> {
    if outputs.len() != 7 || !outputs[0].len().is_multiple_of(88) {
        bail!("invalid piano output shape");
    }
    let frames = outputs[0].len() / 88;
    if outputs[..4].iter().any(|x| x.len() != frames * 88)
        || outputs[4..].iter().any(|x| x.len() != frames)
    {
        bail!("inconsistent piano output lengths");
    }
    let mut events = Events::default();
    for key in 0..88 {
        let column = |i: usize| -> Vec<f32> {
            outputs[i]
                .as_chunks::<88>()
                .0
                .iter()
                .map(|r| r[key])
                .collect()
        };
        let onset = peaks(&column(0), 0.3, 2);
        let offset = peaks(&column(1), 0.3, 4);
        let frame = column(2);
        let velocity = column(3);
        let mut start: Option<usize> = None;
        let mut gone: Option<usize> = None;
        let mut end: Option<usize> = None;
        let mut add = |s: usize, e: usize, offset_shift: f32| {
            let a = at(s, onset[s].unwrap_or(0.), duration);
            let b = at(e, offset_shift, duration);
            if b > a {
                events.notes.push(Note {
                    pitch: key as u8 + 21,
                    start: a,
                    end: b,
                    velocity: (velocity[s] * 128.).clamp(1., 127.) as u8,
                });
            }
        };
        for i in 0..frames {
            if onset[i].is_some() {
                if let Some(s) = start {
                    add(s, i.saturating_sub(1), 0.);
                    gone = None;
                    end = None;
                }
                start = Some(i);
            }
            if let Some(s) = start {
                if i <= s {
                    continue;
                }
                if frame[i] <= 0.1 && gone.is_none() {
                    gone = Some(i);
                }
                if offset[i].is_some() && end.is_none() {
                    end = Some(i);
                }
                if let Some(g) = gone {
                    let e = end.filter(|&e| e - s > g.saturating_sub(e)).unwrap_or(g);
                    add(s, e, offset[e].unwrap_or(0.));
                    start = None;
                    gone = None;
                    end = None;
                } else if i - s >= 600 || i == frames - 1 {
                    add(s, i, offset[i].unwrap_or(0.));
                    start = None;
                    gone = None;
                    end = None;
                }
            }
        }
    }
    let offset = peaks(&outputs[5], 0.2, 4);
    let frame = &outputs[6];
    let mut start = None;
    let mut gone = None;
    for i in 1..frames {
        if frame[i] >= 0.5 && frame[i] > frame[i - 1] && start.is_none() {
            start = Some(i);
        }
        if let Some(s) = start {
            if i <= s {
                continue;
            }
            if frame[i] <= 0.5 && gone.is_none() {
                gone = Some(i);
            }
            let end = if offset[i].is_some() {
                Some(i)
            } else {
                gone.filter(|g| i - *g >= 10)
            };
            if let Some(e) = end {
                let a = at(s, 0., duration);
                let b = at(e, offset[e].unwrap_or(0.), duration);
                if b > a {
                    events.pedals.push((a, b));
                }
                start = None;
                gone = None;
            }
        }
    }
    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_notes_and_pedals_and_clips_end() {
        let n = 100;
        let mut output = vec![vec![0.; n * 88]; 4];
        output.extend([vec![0.; n], vec![0.; n], vec![0.; n]]);
        for (i, value) in [(19, 0.4), (20, 0.9), (21, 0.5)] {
            output[0][i * 88 + 39] = value;
        }
        for i in 20..70 {
            output[2][i * 88 + 39] = 0.9;
        }
        output[3][20 * 88 + 39] = 0.75;
        for (i, value) in [(59, 0.4), (60, 0.9), (61, 0.5)] {
            output[1][i * 88 + 39] = value;
        }
        output[6][30..80].fill(0.8);
        for (i, value) in [(74, 0.4), (75, 0.9), (76, 0.5)] {
            output[5][i] = value;
        }
        let events = decode(&output, 0.65).unwrap();
        assert_eq!(events.notes.len(), 1);
        assert_eq!(events.notes[0].pitch, 60);
        assert_eq!(events.notes[0].velocity, 96);
        assert!(events.notes[0].end <= 0.65);
        assert_eq!(events.pedals.len(), 1);
        assert_eq!(events.pedals[0].1, 0.65);
    }

    #[test]
    fn silent_input_and_bad_shapes() {
        let output = vec![
            vec![0.; 10 * 88],
            vec![0.; 10 * 88],
            vec![0.; 10 * 88],
            vec![0.; 10 * 88],
            vec![0.; 10],
            vec![0.; 10],
            vec![0.; 10],
        ];
        let events = decode(&output, 0.1).unwrap();
        assert!(events.notes.is_empty() && events.pedals.is_empty());
        assert!(decode(&output[..6], 0.1).is_err());
    }
}
