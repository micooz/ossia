use crate::audio::fft_inplace;
use std::f64::consts::{PI, TAU};
/// Blackman-windowed sinc for sample rate conversion and retuning.
pub fn resample(x: &[f32], ratio: f64) -> Vec<f32> {
    if ratio == 1. {
        return x.to_vec();
    }
    let cutoff = 0.96 / ratio.max(1.);
    (0..(x.len() as f64 / ratio).round() as usize)
        .map(|i| {
            let at = i as f64 * ratio;
            let k = at as isize;
            let (mut a, mut b) = (0., 0.);
            for j in k - 47..=k + 48 {
                let u = at - j as f64;
                let z = PI * u * cutoff;
                let w = (if z.abs() < 1e-10 { 1. } else { z.sin() / z })
                    * (0.42 + 0.5 * (PI * u / 48.).cos() + 0.08 * (TAU * u / 48.).cos());
                b += w;
                if let Some(s) = x.get(j as usize) {
                    a += w * (*s as f64)
                }
            }
            (a / b) as f32
        })
        .collect()
}
pub fn tune(x: &[f32]) -> (f64, f64) {
    const N: usize = 8192;
    let (si, co): (Vec<_>, Vec<_>) = (0..N / 2)
        .map(|i| (-TAU * i as f64 / N as f64).sin_cos())
        .unzip();
    let w: Vec<_> = (0..N)
        .map(|i| 0.5 - 0.5 * (TAU * i as f64 / (N - 1) as f64).cos())
        .collect();
    let c0 = 1200. * (65f64 / 440.).log2();
    let grid: Vec<_> = (0..)
        .map(|i| c0 + i as f64 * 5.)
        .take_while(|c| *c < 1200. * (1000f64 / 440.).log2())
        .map(|c| {
            let f = 440. * (c / 1200.).exp2() * N as f64 / 16000.;
            std::array::from_fn::<_, 6, _>(|h| {
                let v = f * (h + 1) as f64;
                (v as usize, v.fract(), 0.85f64.powi(h as i32))
            })
        })
        .collect();
    let (mut a, mut b, mut sum) = (0., 0., 0.);
    for win in x.windows(N).step_by(1024) {
        let mut re: Vec<_> = win.iter().zip(&w).map(|(s, h)| *s as f64 * h).collect();
        let mut im = vec![0.; N];
        fft_inplace(&mut re, &mut im, &co, &si);
        for i in 0..=N / 2 {
            re[i] = (re[i] * re[i] + im[i] * im[i]).sqrt().sqrt()
        }
        let sal: Vec<f64> = grid
            .iter()
            .map(|v| {
                v.iter()
                    .map(|&(k, u, z)| z * ((1. - u) * re[k] + u * re[k + 1]))
                    .sum()
            })
            .collect();
        let th = sal.iter().copied().fold(0., f64::max) * 0.5;
        for (i, g) in sal.windows(3).enumerate() {
            let (l, m, r) = (g[0], g[1], g[2]);
            if m > l && m >= r && m > th {
                let d = 0.5 * (l - r) / (l - 2. * m + r - 1e-12);
                let (s, c) = ((c0 + 5. * (i as f64 + 1. + d)) * TAU / 100.).sin_cos();
                a += c * m;
                b += s * m;
                sum += m;
            }
        }
    }
    let cents = b.atan2(a) * 100. / TAU;
    (
        cents,
        if cents.abs() >= 10. && a.hypot(b) >= 0.12 * sum {
            (-cents / 1200.).exp2()
        } else {
            1.
        },
    )
}

#[cfg(test)]
#[path = "../../tests/dettato/tuning.rs"]
mod tests;
