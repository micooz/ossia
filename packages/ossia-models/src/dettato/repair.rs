// Adapted from Dettato © 2026 KobiMusic (Apache-2.0). See LICENSE.upstream and NOTICE.
use super::*;
use maps::Maps;
fn evidence(m: &mut Maps, n: Note) -> Result<Vec<f32>> {
    let h = n.slot * 3;
    let o = 3 - h;
    let l = n.key - 21;
    let a = (n.on * 50.).round_ties_even().clamp(0., m.n as f32 - 1.) as i32;
    let b = ((n.off * 50.).round_ties_even() as i32).clamp(a + 1, m.n as i32);
    let span = b - a;
    let mut v = Vec::with_capacity(769);
    let near = |j, k| (a - 1..=a + 1).map(|t| m.get(j, t, k)).fold(0., f32::max);
    for t in a - 2..=a + 2 {
        v.push(m.get(h, t, l))
    }
    for j in 0..8 {
        v.push(m.get(h + 1, a + j * span / 8, l))
    }
    for k in [1, 3, 6, 12] {
        v.push(m.get(h + 1, b - 1 + k, l))
    }
    v.push(
        ((a - 5).max(0)..a)
            .map(|t| m.get(h + 1, t, l))
            .fold(0., f32::max),
    );
    let (mut max, mut pos) = (0., 0.);
    for t in a + 1..(b + 12).min(m.n as i32) {
        let val = m.get(h + 2, t, l);
        if val > max {
            max = val;
            pos = ((t - a) as f32 / span as f32).min(2.)
        }
    }
    v.extend([
        max,
        pos,
        m.get(h + 2, b - 1, l),
        near(o, l),
        m.get(o + 1, a, l),
        (0..4)
            .map(|j| m.get(o + 1, a + j * span / 4, l))
            .sum::<f32>()
            / 4.,
        n.slot as f32,
    ]);
    for d in [-1, 1, -12, 12, 19, 24] {
        v.push(near(0, l + d))
    }
    let mut hidden = vec![];
    for end in [a + 1, b] {
        let z = m.mean(false, l, a, end)?;
        let mu = z.iter().sum::<f32>() / 368.;
        let sd = (z.iter().map(|x| (x - mu).powi(2)).sum::<f32>() / 368.).sqrt() + 1e-6;
        v.push(sd.ln());
        hidden.extend(
            z.iter()
                .map(|x| (((x - mu) / sd).clamp(-3.96, 3.96) * 32.).round_ties_even() / 32.),
        );
    }
    for z in &mut v {
        *z = fp(*z)
    }
    v.extend(hidden);
    Ok(v)
}
fn context(ns: &[Note]) -> Vec<f32> {
    let mut v = vec![];
    for (i, n) in ns.iter().enumerate() {
        let (mut prev, mut gap, mut next, mut overlap) = (10., 10., 10., -10.);
        let (mut ch, mut dn, mut same) = (0f32, 0f32, 0f32);
        for (j, y) in ns.iter().enumerate() {
            let dt = y.on - n.on;
            if dt.abs() < 0.035 {
                ch += 1.
            }
            if dt.abs() < 0.5 {
                dn += 1.
            }
            if n.key != y.key || j == i {
                continue;
            }
            if dt.abs() < 0.25 {
                same += 1.
            }
            if dt <= 0. && -dt < prev {
                prev = -dt;
                gap = n.on - y.off
            }
            if dt > 0. && dt < next {
                next = dt;
                overlap = n.off - y.on
            }
        }
        v.extend([prev, gap, next, overlap].map(|x| x.signum() * (x.abs() * 20.).ln_1p()));
        v.extend([ch, dn, dn, same].map(f32::ln_1p))
    }
    v
}
fn grid(on: &[f32]) -> Vec<f32> {
    use std::f32::consts::TAU;
    let mut g = vec![0.; on.len() * 28];
    let mut peaks: Vec<_> = (0..72)
        .map(|k| {
            let p = (0.18f32.ln() + (1.5f32.ln() - 0.18f32.ln()) * (k as f32 / 71.)).exp();
            let (mut a, mut b) = (0f32, 0f32);
            for &t in on {
                let (s, c) = (TAU * t / p).sin_cos();
                a += c;
                b += s
            }
            (a.hypot(b) / on.len() as f32, b.atan2(a), p)
        })
        .collect();
    for q in 0..2 {
        let k = (0..72)
            .max_by(|&i, &j| peaks[i].0.total_cmp(&peaks[j].0))
            .unwrap();
        let (r, ph, p) = peaks[k];
        for (i, t) in on.iter().enumerate() {
            let z = TAU * t / p - ph;
            let j = i * 28 + q * 14;
            for (h, m) in [1., 2., 3., 4., 6., 8.].iter().enumerate() {
                let (s, c) = (m * z).sin_cos();
                g[j + 2 * h] = s;
                g[j + 2 * h + 1] = c
            }
            g[j + 12] = r;
            g[j + 13] = p.ln();
        }
        for x in &mut peaks[k.saturating_sub(3)..=(k + 3).min(71)] {
            x.0 = -1.
        }
    }
    g
}
fn arg(x: &[f32]) -> usize {
    (0..x.len()).fold(0, |a, i| if x[i] > x[a] { i } else { a })
}
fn exp(x: &[f32]) -> Vec<f32> {
    let m = x[arg(x)];
    x.iter().map(|v| (v - m).exp()).collect()
}
fn boxed(x: &[f32], r: usize) -> f32 {
    let p = exp(x);
    let v: Vec<f32> = (0..x.len())
        .map(|i| {
            p[i.saturating_sub(r)..(i + r + 1).min(p.len())]
                .iter()
                .sum()
        })
        .collect();
    arg(&v) as f32
}
fn inserted_dur(x: &[f32]) -> f32 {
    let c: Vec<_> = (0..128)
        .map(|i| 0.01 * 1600f32.powf((i as f32 + 0.5) / 128.))
        .collect();
    let p = exp(x);
    let v: Vec<f32> = c
        .iter()
        .map(|d| {
            c.iter()
                .zip(&p)
                .filter(|(a, _)| (**a - d).abs() <= (0.2f32 * **a).max(0.05))
                .map(|(_, p)| p)
                .sum()
        })
        .collect();
    c[arg(&v)]
}
fn sigmoid(x: f32) -> f32 {
    1. / (1. + (-x).exp())
}
pub fn run(m: &mut Maps, raw: &[Note], net: &mut Session) -> Result<Vec<Note>> {
    let mut ns = raw.to_vec();
    let mut kept = vec![];
    let mut ins = vec![];
    for n in &mut ns {
        n.on = round4(n.on);
        n.off = round4(n.off)
    }
    let mut start = 0;
    while start < ns.len() {
        if ns[start].on < 0. {
            kept.push(ns[start]);
            start += 1;
            continue;
        }
        let t0 = (ns[start].on / 8.).floor() * 8.;
        let n = ns[start..].partition_point(|n| n.on < t0 + 8.);
        ensure!(n <= 4096, "too many notes in one repair window");
        let sub = &ns[start..start + n];
        start += n;
        let on: Vec<_> = sub.iter().map(|x| x.on - t0).collect();
        let dur: Vec<_> = sub.iter().map(|x| x.off - x.on).collect();
        let vel: Vec<_> = sub
            .iter()
            .map(|x| {
                (1. + 168. * (x.conf - 0.25))
                    .round_ties_even()
                    .clamp(1., 127.) as i64
            })
            .collect();
        let pitch: Vec<_> = sub.iter().map(|x| x.key as i64).collect();
        let mut ev = Vec::with_capacity(n * 769);
        for &note in sub {
            ev.extend(evidence(m, note)?);
        }
        let o = net.run(ort::inputs![
            Tensor::from_array(([1, n], vec![0i64; n]))?,
            Tensor::from_array(([1, n], pitch))?,
            Tensor::from_array(([1, n], vel))?,
            Tensor::from_array(([1, n], on.clone()))?,
            Tensor::from_array(([1, n], dur.clone()))?,
            Tensor::from_array(([1, n, 769], ev))?,
            Tensor::from_array(([1, n, 8], context(sub)))?,
            Tensor::from_array(([1, n, 28], grid(&on)))?
        ])?;
        let k = values(&o, "keep", &[1, n])?;
        let d = values(&o, "don", &[1, n, 201])?;
        let r = values(&o, "dur_ratio", &[1, n, 161])?;
        let u = values(&o, "ins", &[1, n, 2, 579])?;
        for i in 0..n {
            let score = sigmoid(k[i]);
            let a = on[i] + (boxed(&d[i * 201..(i + 1) * 201], 10) * 0.005 - 0.5);
            if score >= 0.4 && (0.0..8.).contains(&a) {
                let len = dur[i] * (boxed(&r[i * 161..(i + 1) * 161], 3) * 0.05 - 4.).exp();
                kept.push(Note {
                    on: a + t0,
                    off: (a + len) + t0,
                    conf: score,
                    ..sub[i]
                });
            }
            for j in [2 * i, 2 * i + 1] {
                let s = &u[j * 579..(j + 1) * 579];
                let score = sigmoid(s[0]);
                if score < 0.6 {
                    continue;
                }
                let a = on[i] + (boxed(&s[50..451], 5) * 0.01 - 1.);
                if (0.0..8.).contains(&a) {
                    ins.push(Note {
                        key: (sub[i].key + arg(&s[1..50]) as i32 - 24).clamp(0, 127),
                        on: a + t0,
                        off: a + inserted_dur(&s[451..]) + t0,
                        slot: 0,
                        conf: score,
                    });
                }
            }
        }
    }
    ins.retain(|x| {
        !kept
            .iter()
            .any(|n| x.key == n.key && (x.on - n.on).abs() < 0.03)
    });
    ins.sort_by(|a, b| a.key.cmp(&b.key).then(a.on.total_cmp(&b.on)));
    let mut skip = vec![false; ins.len()];
    for i in 1..ins.len() {
        let (a, b) = (ins[i - 1], ins[i]);
        if !skip[i - 1] && a.key == b.key && b.on - a.on < 0.03 {
            skip[if a.conf >= b.conf { i } else { i - 1 }] = true
        }
    }
    kept.extend(
        ins.into_iter()
            .zip(skip)
            .filter_map(|(n, skip)| (!skip).then_some(n)),
    );
    for n in &mut kept {
        n.on = round4(n.on);
        n.off = round4(n.off).max(n.on + 0.03)
    }
    kept.sort_by(|a, b| a.on.total_cmp(&b.on).then(a.key.cmp(&b.key)));
    Ok(kept)
}

#[cfg(test)]
#[path = "../../tests/dettato/repair.rs"]
mod tests;
