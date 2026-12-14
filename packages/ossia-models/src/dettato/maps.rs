// Adapted from Dettato © 2026 KobiMusic (Apache-2.0). See LICENSE.upstream and NOTICE.
//! The two overlapping eight-second windows finish one four-second hop.
//! Keep the six low-dimensional maps, but retire the 368-channel tensors
//! once repair and grouping have gathered their features.
use super::*;
use half::{f16, slice::HalfFloatSliceExt};
use std::collections::VecDeque;

const HOP: usize = 200;
const SAMPLES: usize = 64000;
const CHANNELS: usize = 368;
const KEYS: usize = 88;

struct Taps {
    start: usize,
    hidden: Vec<f16>,
    stem: Vec<f16>,
}
impl Taps {
    fn new(start: usize) -> Self {
        Self {
            start,
            hidden: vec![f16::ZERO; CHANNELS * HOP * KEYS],
            stem: vec![f16::ZERO; CHANNELS * HOP * KEYS],
        }
    }
    // Round the first window before merging the second, as in FP16 feature storage.
    fn mix(
        &mut self,
        out: &ort::session::SessionOutputs<'_>,
        first: bool,
        weights: &[f32],
    ) -> Result<()> {
        let mut temp = vec![0.; HOP * KEYS];
        for (key, lanes, buf) in [
            ("hidden", 88, &mut self.hidden),
            ("stem", 96, &mut self.stem),
        ] {
            let src = values(out, key, &[1, CHANNELS, 2 * HOP, lanes])?;
            for (c, dst) in buf
                .as_chunks_mut::<{ HOP * KEYS }>()
                .0
                .iter_mut()
                .enumerate()
            {
                if !first {
                    dst.convert_to_f32_slice(&mut temp);
                }
                for (i, row) in temp.as_chunks_mut::<KEYS>().0.iter_mut().enumerate() {
                    let k = (c * 2 * HOP + usize::from(first) * HOP + i) * lanes;
                    if first {
                        row.copy_from_slice(&src[k..k + KEYS]);
                    } else {
                        for (z, v) in row.iter_mut().zip(&src[k..k + KEYS]) {
                            *z += weights[i] * (*v - *z)
                        }
                    }
                }
                dst.convert_from_f32_slice(&temp);
            }
        }
        Ok(())
    }
}
pub struct Maps<'a> {
    pub n: usize,
    p: Vec<[f32; 6 * KEYS]>,
    x: &'a [f32],
    net: &'a mut Session,
    taps: VecDeque<Taps>,
    weights: Vec<f32>,
}
fn window<'a>(
    x: &[f32],
    net: &'a mut Session,
    index: usize,
) -> Result<ort::session::SessionOutputs<'a>> {
    let mut audio = vec![0.; 2 * SAMPLES];
    let start = index.saturating_sub(1) * SAMPLES;
    let pad = if index == 0 { SAMPLES } else { 0 };
    let end = x.len().min(start + 2 * SAMPLES - pad);
    audio[pad..pad + end - start].copy_from_slice(&x[start..end]);
    Ok(net.run(ort::inputs![Tensor::from_array((
        [1usize, 2 * SAMPLES],
        audio
    ))?])?)
}
impl Maps<'_> {
    pub fn get(&self, head: usize, t: i32, l: i32) -> f32 {
        if !(0..88).contains(&l) {
            return 0.;
        }
        self.p[t.clamp(0, self.n as i32 - 1) as usize][head * KEYS + l as usize]
    }
    fn cache(&mut self, taps: Taps) {
        if self.taps.len() >= 8 {
            self.taps.pop_front();
        }
        self.taps.push_back(taps)
    }
    pub fn mean(&mut self, stem: bool, l: i32, a: i32, b: i32) -> Result<Vec<f32>> {
        ensure!(
            a >= 0 && a < b && b as usize <= self.n && (0..KEYS as i32).contains(&l),
            "invalid feature range"
        );
        let (a, b) = (a as usize, b as usize);
        let mut v = vec![0.; CHANNELS];
        for block in a / HOP..=(b - 1) / HOP {
            let start = block * HOP;
            // An unusually long sustained note can delay repair beyond the ring.
            // Recompute only the two contributing windows for an expired hop.
            if !self.taps.iter().any(|t| t.start == start) {
                let mut taps = Taps::new(start);
                for i in [block, block + 1] {
                    let out = window(self.x, self.net, i)?;
                    taps.mix(&out, i == block, &self.weights)?;
                }
                self.cache(taps);
            }
            let taps = self
                .taps
                .iter()
                .find(|t| t.start == start)
                .context("missing feature hop")?;
            let buf = if stem { &taps.stem } else { &taps.hidden };
            for (c, z) in v.iter_mut().enumerate() {
                for t in a.max(start)..b.min(start + HOP) {
                    *z += buf[(c * HOP + t - start) * KEYS + l as usize].to_f32()
                }
            }
        }
        for z in &mut v {
            *z /= (b - a) as f32;
        }
        Ok(v)
    }
}
fn overlap_weights() -> Vec<f32> {
    let hann =
        |i: usize| (0.5 - 0.5 * (std::f64::consts::TAU * (i + 1) as f64 / 401.).cos()) as f32;
    (0..HOP)
        .map(|i| hann(i) / (hann(i) + hann(i + HOP)))
        .collect()
}
pub fn run(
    x: &[f32],
    net: &mut Session,
    repairer: &mut Session,
) -> Result<(Vec<Note>, groups::Inputs)> {
    let n = x.len().div_ceil(320);
    let hops = n.div_ceil(HOP);
    let weights = overlap_weights();
    let mut m = Maps {
        n: 0,
        p: vec![[0.; 6 * KEYS]; n],
        x,
        net,
        taps: VecDeque::new(),
        weights,
    };
    let mut pending = Taps::new(0);
    let mut start = 0;
    let mut notes = vec![];
    let mut features = groups::Inputs::default();
    for i in 0..=hops {
        crate::audio_progress::report(i * 80 / (hops + 1), 100)?;
        let out = window(x, m.net, i)?;
        let p = values(&out, "maps", &[1, 6, 400, 88])?;
        for (t, row) in
            m.p.iter_mut()
                .enumerate()
                .take((i + 1) * HOP)
                .skip(i.saturating_sub(1) * HOP)
        {
            let j = t + HOP - i * HOP;
            for (h, dst) in row.as_chunks_mut::<KEYS>().0.iter_mut().enumerate() {
                let k = (h * 2 * HOP + j) * KEYS;
                let src = &p[k..k + KEYS];
                if j >= HOP {
                    dst.copy_from_slice(src)
                } else {
                    for (z, v) in dst.iter_mut().zip(src) {
                        *z += m.weights[j] * (*v - *z)
                    }
                }
            }
        }
        if i == 0 {
            pending.mix(&out, true, &m.weights)?;
            continue;
        }
        pending.mix(&out, false, &m.weights)?;
        let mut next = Taps::new(i * HOP);
        if i < hops {
            next.mix(&out, true, &m.weights)?;
        }
        drop(out);
        m.cache(pending);
        pending = next;
        m.n = (i * HOP).min(n);
        // Repair is defined on eight-second onset buckets. Wait for complete
        // offsets and a lookahead for the repairer's post-offset evidence.
        while start < m.n && (i == hops || start + 3 * HOP <= m.n) {
            let end = start + 2 * HOP;
            let all = decode(&m, start.saturating_sub(HOP));
            let raw: Vec<_> = all
                .iter()
                .copied()
                .filter(|q| {
                    let on = round4(q.on);
                    on >= start as f32 / 50. && on < end as f32 / 50.
                })
                .collect();
            if i < hops && raw.iter().any(|q| q.off * 50. + 16. >= m.n as f32) {
                break;
            }
            let mut repaired = repair::run(&mut m, &raw, repairer)?;
            features.gather(&mut m, &all, &mut repaired)?;
            notes.extend(repaired);
            start = end;
        }
    }
    Ok((notes, features))
}
fn peak(m: &Maps, h: usize, t: i32, l: i32, th: f32) -> bool {
    let v = m.get(h, t, l);
    v >= th && (t == 0 || v > m.get(h, t - 1, l)) && v >= m.get(h, t + 1, l)
}
fn refine(m: &Maps, h: usize, t: i32, l: i32) -> f32 {
    let a = m.get(h, t - 1, l);
    let b = m.get(h, t, l);
    let c = m.get(h, t + 1, l);
    let d = 2. * (b - a.min(c));
    t as f32
        + if d > 1e-6 {
            ((c - a) / d).clamp(-0.5, 0.5)
        } else {
            0.
        }
}
fn decode(m: &Maps, first: usize) -> Vec<Note> {
    let mut res = vec![];
    let n = m.n as i32;
    for h in [0, 3] {
        for l in 0..88 {
            let mut cand: Vec<_> = (first as i32..n)
                .filter(|&t| peak(m, h, t, l, if h == 0 { 0.25 } else { 0.3 }))
                .collect();
            cand.sort_by(|&i, &j| m.get(h, j, l).total_cmp(&m.get(h, i, l)));
            let mut on = vec![];
            for t in cand {
                if on.iter().all(|&u: &i32| (u - t).abs() > 3) {
                    on.push(t)
                }
            }
            on.sort_unstable();
            for (i, &t) in on.iter().enumerate() {
                let next = on.get(i + 1).copied().unwrap_or(n);
                let u = refine(m, h, t, l) * 0.02;
                let mut v = next as f32;
                for k in t + 1..=next {
                    if k < n && k >= t + 2 && peak(m, h + 2, k, l, 0.3) {
                        v = refine(m, h + 2, k, l);
                        break;
                    }
                    if k == n || m.get(h + 1, k, l) < 0.4 && m.get(h + 1, k + 1, l) < 0.4 {
                        v = k as f32 - 0.5;
                        break;
                    }
                    if k == next {
                        v = refine(m, h, k, l)
                    }
                }
                res.push(Note {
                    on: u,
                    off: (v * 0.02).max(u + 0.02),
                    key: l + 21,
                    slot: h / 3,
                    conf: m.get(h, t, l),
                });
            }
        }
    }
    res.sort_by(|a, b| a.on.total_cmp(&b.on).then(a.key.cmp(&b.key)));
    res
}

#[cfg(test)]
#[path = "../../tests/dettato/maps.rs"]
mod tests;
