// Adapted from Dettato © 2026 KobiMusic (Apache-2.0). See LICENSE.upstream and NOTICE.
use super::*;

pub struct Win {
    pub start: usize,
    pub t: f32,
    pub prob: Vec<f32>,
    pub emb: Vec<f32>,
    pub h: Vec<f32>,
}
#[derive(Default)]
pub struct Inputs {
    meta: Vec<f32>,
    feat: Vec<f32>,
}
const MAX_NOTES: usize = 768;

// Advance by time for normal passages. In a dense burst, cap the hop at
// the first uncovered note. Also advance the index if onsets are identical.
fn windows(notes: &[Note]) -> impl Iterator<Item = (f32, usize, usize)> + '_ {
    let mut time = 0.;
    let mut start = 0;
    std::iter::from_fn(move || {
        while start < notes.len() {
            let stop = notes.partition_point(|n| n.on < time + 24.);
            let len = (stop - start).min(MAX_NOTES);
            let window = (time, start, len);
            if start + len == notes.len() {
                start = notes.len();
            } else if stop - start > MAX_NOTES {
                let next = (time + 3.).max(notes[start + MAX_NOTES / 2].on);
                time = next.min(notes[start + MAX_NOTES].on);
                start = notes.partition_point(|x| x.on < time).max(start + 1);
                if notes[start].on == time && notes[start - 1].on == time {
                    start = (window.1 + MAX_NOTES / 2).max(start);
                }
            } else {
                time += 12.;
                start = notes.partition_point(|x| x.on < time);
            }
            if len > 0 {
                return Some(window);
            }
        }
        None
    })
}

impl Inputs {
    pub fn gather(&mut self, m: &mut maps::Maps, raw: &[Note], ns: &mut [Note]) -> Result<()> {
        let Self { meta, feat } = self;
        for n in ns.iter_mut() {
            let l = (n.key - 21).clamp(0, 87);
            let a = ((n.on * 50.).round_ties_even() as i32).clamp(0, m.n as i32 - 1);
            let b = ((n.off * 50.).ceil() as i32).clamp(a + 1, m.n as i32);
            n.slot = raw
                .iter()
                .filter(|q| q.key == n.key && (q.on - n.on).abs() <= 0.1)
                .min_by(|q, r| (q.on - n.on).abs().total_cmp(&(r.on - n.on).abs()))
                .map_or(0, |x| x.slot);
            let mx = |j, t| (t - 1..=t + 1).map(|i| m.get(j, i, l)).fold(0., f32::max);
            let avg = |j| (a..b).map(|i| m.get(j, i, l)).sum::<f32>() / (b - a) as f32;
            n.conf = mx(n.slot * 3, a);
            meta.extend([
                n.on,
                n.off,
                n.key as f32,
                n.slot as f32,
                mx(0, a),
                mx(3, a),
                m.get(1, a, l),
                m.get(4, a, l),
                avg(1),
                avg(4),
                mx(2, b - 1),
                mx(5, b - 1),
            ]);
            for (stem, end) in [
                (false, a + 1),
                (false, b.min(a + 50)),
                (true, b.min(a + 10)),
            ] {
                let f = m.mean(stem, l, a, end)?;
                let scale = f.iter().map(|v| v.abs()).fold(1e-6, f32::max) / 127.;
                feat.extend(
                    f.iter()
                        .map(|v| fp((v / scale).round_ties_even().clamp(-127., 127.) * fp(scale))),
                );
            }
        }
        Ok(())
    }
    pub fn run(self, x: &[f32], ns: &[Note], net: &mut Session) -> Result<Vec<Win>> {
        let Self { meta, feat } = self;
        let mut wins = vec![];
        for (t, start, len) in windows(ns) {
            crate::audio_progress::report(80 + start * 10 / ns.len(), 100)?;
            let mut audio = vec![0f32; 408000];
            let offset = (t * 16000.).round() as i32 - 8000;
            for (i, z) in audio.iter_mut().enumerate() {
                if let Some(&y) = x.get((i as i32 + offset) as usize) {
                    *z = (y * 32768.).round_ties_even().clamp(-32768., 32767.) / 32768.
                }
            }
            let mut notes = vec![0f32; 768 * 12];
            let mut mask = vec![0f32; 768];
            let mut f = vec![0f32; 768 * 1104];
            for j in 0..768 {
                if j >= len.max(4) {
                    notes[j * 12 + 2] = 60.;
                    continue;
                }
                let k = start + j % len;
                notes[j * 12..(j + 1) * 12].copy_from_slice(&meta[k * 12..(k + 1) * 12]);
                notes[j * 12] -= t;
                notes[j * 12 + 1] = (notes[j * 12 + 1] - t).min(25.);
                mask[j] = 1.;
                f[j * 1104..(j + 1) * 1104].copy_from_slice(&feat[k * 1104..(k + 1) * 1104]);
            }
            let out = net.run(ort::inputs![
                Tensor::from_array(([1usize, 408000], audio))?,
                Tensor::from_array(([1usize, 768, 12], notes))?,
                Tensor::from_array(([1usize, 768], mask))?,
                Tensor::from_array(([1usize, 768, 3, 368], f))?
            ])?;
            let mut prob = values(&out, "inst", &[1, 768, 73])?[..len * 73].to_vec();
            for p in prob.chunks_mut(73) {
                let z = p.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                for x in &mut *p {
                    *x = (*x - z).exp()
                }
                let sum = p.iter().sum::<f32>();
                for x in p {
                    *x /= sum
                }
            }
            wins.push(Win {
                start,
                t,
                prob,
                emb: values(&out, "emb", &[1, 768, 32])?[..len * 32].to_vec(),
                h: values(&out, "h", &[1, 768, 176])?[..len * 176].to_vec(),
            });
        }
        Ok(wins)
    }
}

#[cfg(test)]
#[path = "../../tests/dettato/groups.rs"]
mod tests;
