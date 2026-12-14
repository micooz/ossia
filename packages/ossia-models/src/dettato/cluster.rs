// Adapted from Dettato © 2026 KobiMusic (Apache-2.0). See LICENSE.upstream and NOTICE.
// Average linkage and maximum-overlap matching, following dettato/grouper/decode.py.
use super::*;
use groups::Win;
pub type V = Vec<f64>;
pub fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
fn unit(mut a: V) -> V {
    let n = dot(&a, &a).sqrt().max(1e-9);
    for v in &mut a {
        *v /= n
    }
    a
}
pub fn mean(v: &[V], ids: &[usize]) -> V {
    let mut a = vec![0.; v[0].len()];
    for &i in ids {
        for (z, t) in a.iter_mut().zip(&v[i]) {
            *z += t
        }
    }
    for z in &mut a {
        *z /= ids.len() as f64
    }
    a
}
fn sets(labels: &[usize]) -> Vec<Vec<usize>> {
    let mut groups = std::collections::BTreeMap::new();
    for (i, k) in labels.iter().enumerate() {
        groups.entry(k).or_insert_with(Vec::new).push(i)
    }
    groups.into_values().collect()
}
fn linkage(e: &[V], p: &[V], mut mass: Vec<usize>, tau: f64) -> Vec<usize> {
    let n = e.len();
    let mut dist = vec![f64::INFINITY; n * n];
    for i in 0..n {
        for j in i + 1..n {
            let d = (1. - dot(&e[i], &e[j]) + 0.5 * (1. - dot(&p[i], &p[j]))).max(0.);
            dist[i * n + j] = d;
            dist[j * n + i] = d;
        }
    }
    let mut labels: Vec<_> = (0..n).collect();
    loop {
        let (mut a, mut b, mut best) = (0, 0, f64::INFINITY);
        for i in 0..n {
            if mass[i] == 0 {
                continue;
            }
            for j in i + 1..n {
                let d = dist[i * n + j];
                if d < best {
                    a = i;
                    b = j;
                    best = d
                }
            }
        }
        if best > tau {
            break;
        }
        let w = mass[a] as f64 / (mass[a] + mass[b]) as f64;
        for i in 0..n {
            if labels[i] == b {
                labels[i] = a
            }
            if i != a && i != b && mass[i] > 0 {
                let v = dist[a * n + i] * w + dist[b * n + i] * (1. - w);
                dist[a * n + i] = v;
                dist[i * n + a] = v;
            }
            dist[b * n + i] = f64::INFINITY;
            dist[i * n + b] = f64::INFINITY;
        }
        mass[a] += mass[b];
        mass[b] = 0;
    }
    labels
}
// Hungarian assignment with zero-weight padding for unmatched clusters.
fn assign(cost: &[Vec<i32>]) -> Vec<usize> {
    let n = cost.len();
    let (mut u, mut v, mut p, mut way) = (
        vec![0; n + 1],
        vec![0; n + 1],
        vec![0; n + 1],
        vec![0; n + 1],
    );
    for i in 1..=n {
        p[0] = i;
        let mut j = 0;
        let mut used = vec![false; n + 1];
        let mut d = vec![i32::MAX; n + 1];
        loop {
            used[j] = true;
            let k = p[j];
            let (mut delta, mut next) = (i32::MAX, 0);
            for h in 1..=n {
                if !used[h] {
                    let x = cost[k - 1][h - 1] - u[k] - v[h];
                    if x < d[h] {
                        d[h] = x;
                        way[h] = j
                    }
                    if d[h] < delta {
                        delta = d[h];
                        next = h
                    }
                }
            }
            for h in 0..=n {
                if used[h] {
                    u[p[h]] += delta;
                    v[h] -= delta
                } else {
                    d[h] -= delta
                }
            }
            j = next;
            if p[j] == 0 {
                break;
            }
        }
        while j != 0 {
            p[j] = p[way[j]];
            j = way[j]
        }
    }
    let mut matches = vec![0; n];
    for j in 1..=n {
        matches[p[j] - 1] = j - 1
    }
    matches
}
pub struct Features {
    pub p: Vec<V>,
    pub h: Vec<V>,
    pub parts: Vec<Vec<usize>>,
}
pub fn decode(ns: &[Note], wins: &[Win]) -> Features {
    let n = ns.len();
    let (mut e, mut p, mut h) = (
        vec![vec![0.; 32]; n],
        vec![vec![0.; 73]; n],
        vec![vec![0.; 176]; n],
    );
    let mut best = vec![-1.; n];
    let mut total = vec![0.; n];
    let mut owner = vec![usize::MAX; n];
    let mut label = owner.clone();
    let mut count = 0;
    for w in wins {
        let m = w.prob.len() / 73;
        let half_rows = |v: &[f32], d| {
            v.chunks_exact(d)
                .map(|a| a.iter().map(|x| fp(*x) as f64).collect::<V>())
                .collect::<Vec<V>>()
        };
        let we = half_rows(&w.emb, 32);
        let wp: Vec<_> = half_rows(&w.prob, 73).into_iter().map(unit).collect();
        let groups = sets(&linkage(&we, &wp, vec![1; m], 0.1));
        let mut old: Vec<_> = owner[w.start..w.start + m]
            .iter()
            .copied()
            .filter(|&k| k != usize::MAX)
            .collect();
        old.sort_unstable();
        old.dedup();
        let k = groups.len().max(old.len());
        let mut cost = vec![vec![0i32; k]; k];
        for (i, ids) in groups.iter().enumerate() {
            for &j in ids {
                if let Ok(c) = old.binary_search(&owner[w.start + j]) {
                    cost[i][c] -= 1
                }
            }
        }
        let pick = assign(&cost);
        for (g, ids) in groups.iter().enumerate() {
            let id = if cost[g][pick[g]] < 0 {
                old[pick[g]]
            } else {
                count += 1;
                count - 1
            };
            for &j in ids {
                let i = w.start + j;
                owner[i] = id;
                let z = (1. - ((ns[i].on - w.t) / 12. - 1.).abs()).clamp(0.05, 1.) as f64;
                total[i] += z;
                for (a, value) in e[i].iter_mut().enumerate() {
                    *value += w.emb[32 * j + a] as f64 * z
                }
                for (a, value) in p[i].iter_mut().enumerate() {
                    *value += w.prob[73 * j + a] as f64 * z
                }
                if z > best[i] {
                    best[i] = z;
                    label[i] = id;
                    for (a, value) in h[i].iter_mut().enumerate() {
                        *value = fp(w.h[176 * j + a]) as f64
                    }
                }
            }
        }
    }
    // Only notes assigned to a window participate in track aggregation (decode.py).
    let idx: Vec<usize> = (0..n).filter(|&i| label[i] != usize::MAX).collect();
    if idx.is_empty() {
        return Features {
            p,
            h,
            parts: vec![],
        };
    }
    let n = idx.len();
    let mut label: Vec<_> = idx.iter().map(|&i| label[i]).collect();
    let e: Vec<_> = idx.iter().map(|&i| std::mem::take(&mut e[i])).collect();
    let total: Vec<_> = idx.iter().map(|&i| total[i]).collect();
    let mut full = p;
    let mut p: Vec<_> = idx.iter().map(|&i| std::mem::take(&mut full[i])).collect();
    let e: Vec<_> = e.into_iter().map(unit).collect();
    for (i, v) in p.iter_mut().enumerate() {
        for z in v {
            *z /= total[i]
        }
    }
    let pn: Vec<_> = p.iter().cloned().map(unit).collect();
    let chunks = sets(&label);
    let centers = |v: &[V], g: &[Vec<usize>]| g.iter().map(|ids| mean(v, ids)).collect::<Vec<_>>();
    // Match the reference cap on whole-song linkage. Small clusters still
    // participate in refinement, but cannot allocate a quadratic song matrix.
    let mut order: Vec<_> = (0..chunks.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(chunks[i].len()));
    order.truncate(600);
    let selected: Vec<_> = order.iter().map(|&i| chunks[i].clone()).collect();
    let merged = linkage(
        &centers(&e, &selected),
        &centers(&pn, &selected),
        selected.iter().map(Vec::len).collect(),
        0.4,
    );
    let mut remap: Vec<_> = (0..chunks.len()).collect();
    for (i, &k) in order.iter().enumerate() {
        remap[k] = order[merged[i]];
    }
    for (g, ids) in chunks.iter().enumerate() {
        for &i in ids {
            label[i] = remap[g]
        }
    }
    let max_by = |ids: &[usize], f: &dyn Fn(usize) -> f64| {
        ids.iter()
            .copied()
            .reduce(|a, b| if f(b) > f(a) { b } else { a })
            .unwrap()
    };
    for round in 0..=2 {
        let g = sets(&label);
        let mut big: Vec<_> = (0..g.len()).filter(|&k| g[k].len() >= 30).collect();
        if big.is_empty() {
            big.push(
                (0..g.len())
                    .reduce(|a, b| if g[b].len() > g[a].len() { b } else { a })
                    .unwrap(),
            )
        }
        let pc: Vec<_> = centers(&p, &g).into_iter().map(unit).collect();
        if round == 2 || big.len() < 2 {
            for (k, ids) in g.iter().enumerate() {
                let c = if big.contains(&k) {
                    k
                } else {
                    max_by(&big, &|j| dot(&pc[k], &pc[j]))
                };
                for &i in ids {
                    label[i] = c
                }
            }
            break;
        }
        let ec: Vec<_> = centers(&e, &g).into_iter().map(unit).collect();
        for i in 0..n {
            label[i] = max_by(&big, &|j| dot(&e[i], &ec[j]) + 0.5 * dot(&pn[i], &pc[j]))
        }
    }
    loop {
        let g = sets(&label);
        let mut order: Vec<_> = (0..g.len()).collect();
        order.sort_by_key(|&j| g[j].len());
        let c = centers(&e, &g);
        let cu: Vec<_> = c.iter().cloned().map(unit).collect();
        let mut changed = false;
        for k in order {
            let share = g[k].len() as f64 / n as f64;
            if share >= 0.25 {
                break;
            }
            let big: Vec<_> = (0..g.len()).filter(|&j| g[j].len() > g[k].len()).collect();
            if big
                .iter()
                .any(|&j| 1. - dot(&c[k], &c[j]) < 0.3 * (1. - share / 0.25))
            {
                for &i in &g[k] {
                    label[i] = label[g[max_by(&big, &|j| dot(&e[i], &cu[j]))][0]]
                }
                changed = true;
                break;
            }
        }
        if !changed {
            break;
        }
    }
    for (i, x) in p.into_iter().enumerate() {
        full[idx[i]] = x
    }
    Features {
        p: full,
        h,
        parts: sets(&label)
            .into_iter()
            .map(|g| g.iter().map(|&i| idx[i]).collect())
            .collect(),
    }
}

#[cfg(test)]
#[path = "../../tests/dettato/cluster.rs"]
mod tests;
