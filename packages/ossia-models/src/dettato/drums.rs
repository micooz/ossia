// Adapted from Dettato © 2026 KobiMusic (Apache-2.0). See LICENSE.upstream and NOTICE.
use super::*;

#[derive(Default)]
pub struct Hits {
    pub drums: Vec<Note>,
    pub timpani: Vec<Note>,
}

fn peaks(pr: &[f32], vel: &[f32], lanes: usize, key: i32) -> Vec<Note> {
    let mut last = vec![-10; lanes];
    let mut hits = vec![];
    for (i, &v) in pr.iter().enumerate() {
        let t = (i / lanes) as i32;
        let l = i % lanes;
        if v < 0.5
            || t - last[l] < 3
            || i >= lanes && v < pr[i - lanes]
            || i + lanes < pr.len() && v < pr[i + lanes]
        {
            continue;
        }
        last[l] = t;
        let on = t as f32 / 50.;
        hits.push(Note {
            on,
            off: on + 0.1,
            key: key + l as i32,
            slot: 0,
            conf: vel[i].clamp(if lanes == 13 { 0.3 } else { 0.05 }, 1.),
        });
    }
    hits
}

// At 50 fps, a twenty-second core and two seconds of context on either
// side bound attention memory. Decode the assembled frames only once.
pub fn run(net: &mut Session, wav: &[f32], x: &[f32]) -> Result<Hits> {
    const CORE: usize = 1000;
    const MARGIN: usize = 100;
    let frames = (x.len() / 320).min(wav.len().div_ceil(441) / 2);
    let rms = (wav.iter().map(|&s| f64::from(s).powi(2)).sum::<f64>() / wav.len() as f64).sqrt();
    let gain = (10f64.powf(-0.9) / (rms + 1e-9)) as f32;
    ensure!(rms.is_finite() && gain.is_finite(), "invalid drum gain");
    let mut router = 0.;
    let mut data: [Vec<f32>; 5] = std::array::from_fn(|_| Vec::new());
    for start in (0..frames).step_by(CORE) {
        crate::audio_progress::report(90 + start * 9 / frames, 100)?;
        let end = (start + CORE).min(frames);
        let a = start.saturating_sub(MARGIN);
        let b = (end + MARGIN).min(frames);
        let input = |s: &[f32], hop: usize| {
            let values: Vec<_> = s[a * hop..if b == frames { s.len() } else { b * hop }]
                .iter()
                .map(|x| x * gain)
                .collect();
            Tensor::from_array(([1, values.len()], values))
        };
        let out = net.run(ort::inputs![
            input(wav, 882)?,
            input(x, 320)?,
            Tensor::from_array((Vec::<i64>::new(), vec![((b - a) * 2) as i64]))?
        ])?;
        router += values(&out, "router", &[])?[0] * (end - start) as f32;
        for (buf, name) in data
            .iter_mut()
            .zip(["kit", "kit_vel", "drum", "vel", "timpani"])
        {
            let lanes = if name == "timpani" { 13 } else { 61 };
            let v = values(&out, name, &[1, b - a, lanes])?;
            buf.extend_from_slice(&v[(start - a) * lanes..(end - a) * lanes]);
        }
    }
    let [kit, kit_vel, drum, vel, timpani] = data;
    Ok(if router < 0.5 * frames as f32 {
        Hits {
            drums: peaks(&kit, &kit_vel, 61, 27),
            timpani: vec![],
        }
    } else {
        Hits {
            drums: peaks(&drum, &vel, 61, 27),
            timpani: peaks(&timpani, &timpani, 13, 41),
        }
    })
}

#[cfg(test)]
#[path = "../../tests/dettato/drums.rs"]
mod tests;
