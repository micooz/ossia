//! Match staff rows across systems and identify multi-staff parts.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::{BoxStaff, BoxSystem, Reading, Symbol};
use anyhow::{bail, Result};
use std::collections::{BTreeMap, HashSet};

/// Part membership by staff position in the largest system.
#[derive(Debug, PartialEq, Eq)]
pub struct PartPlan {
    pub staves: Vec<usize>,
}

/// Part definitions and template-position-to-staff mappings for each system.
pub struct PartLayout {
    pub plans: Vec<PartPlan>,
    pub placements: Vec<BTreeMap<usize, usize>>,
}

fn brace_pairs(system: &BoxSystem, staves: &[BoxStaff], braces: &[&Symbol]) -> HashSet<usize> {
    let mut pairs = HashSet::new();
    for brace in braces {
        let covered: Vec<_> = system
            .staves
            .iter()
            .enumerate()
            .filter_map(|(p, &k)| {
                let staff = &staves[k];
                let middle = (staff.top + staff.bottom) / 2.0;
                (brace.bounds[1] - staff.spacing <= middle
                    && middle <= brace.bounds[3] + staff.spacing)
                    .then_some(p)
            })
            .collect();
        if covered.len() == 2 && covered[1] == covered[0] + 1 {
            pairs.insert(covered[0]);
        }
    }
    pairs
}

/// Identify parts and map each system's staff rows to the template positions.
pub fn plan_parts(
    symbols: &[Symbol],
    staves: &[BoxStaff],
    systems: &[BoxSystem],
    readings: &BTreeMap<usize, Reading>,
) -> Result<PartLayout> {
    if systems.is_empty() {
        return Ok(PartLayout {
            plans: Vec::new(),
            placements: Vec::new(),
        });
    }
    if systems
        .iter()
        .any(|s| s.staves.is_empty() || s.staves.iter().any(|i| *i >= staves.len()))
    {
        bail!("invalid Copisteria system staves");
    }
    let max_staves = systems.iter().map(|s| s.staves.len()).max().unwrap();
    let template = systems
        .iter()
        .find(|s| s.staves.len() == max_staves)
        .unwrap();
    let count = template.staves.len();
    let braces: Vec<_> = symbols
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            readings
                .get(&i)
                .filter(|r| {
                    r.real >= 0.5
                        && r.heads
                            .get("cls")
                            .is_some_and(|h| h.value == "grpSym_brace")
                })
                .map(|_| s)
        })
        .collect();
    let mut taken = vec![false; count];
    let mut plans = Vec::new();
    for brace in &braces {
        let pairs = brace_pairs(template, staves, &[*brace]);
        if let Some(p) = pairs.into_iter().next() {
            if !taken[p] && !taken[p + 1] {
                taken[p] = true;
                taken[p + 1] = true;
                plans.push(PartPlan {
                    staves: vec![p, p + 1],
                });
            }
        }
    }
    for (p, used) in taken.iter().enumerate() {
        if !used {
            plans.push(PartPlan { staves: vec![p] });
        }
    }
    plans.sort_by_key(|p| p.staves[0]);
    let paired: HashSet<_> = plans
        .iter()
        .filter(|p| p.staves.len() == 2)
        .map(|p| p.staves[0])
        .collect();
    let clef = |k: usize| -> Option<&str> {
        let bar = *staves[k].bars.first()?;
        readings.get(&bar)?.heads.get("clef")?.value.as_str()
    };
    let template_clefs: Vec<_> = template.staves.iter().map(|&k| clef(k)).collect();
    let mut placements = Vec::new();
    for system in systems {
        let n = system.staves.len();
        let identity = || {
            system
                .staves
                .iter()
                .enumerate()
                .map(|(p, &k)| (p, k))
                .collect()
        };
        if n == count {
            placements.push(identity());
            continue;
        }
        let own = brace_pairs(system, staves, &braces);
        if !own.is_empty() && paired.is_empty() {
            placements.push(identity());
            continue;
        }
        let clefs: Vec<_> = system.staves.iter().map(|&k| clef(k)).collect();
        let unary = |i: usize, p: usize| {
            let score = -0.01 * (p as f64 - i as f64).abs();
            score
                + match (clefs[i], template_clefs[p]) {
                    (Some(a), Some(b)) if a == b => 1.0,
                    (Some(_), Some(_)) => -1.0,
                    _ => 0.0,
                }
        };
        let mut best = vec![vec![f64::NEG_INFINITY; count]; n];
        let mut back = vec![vec![0; count]; n];
        for (p, value) in best[0].iter_mut().enumerate().take(count - n + 1) {
            *value = unary(0, p)
                - if p > 0 && paired.contains(&(p - 1)) {
                    2.0
                } else {
                    0.0
                };
        }
        for i in 1..n {
            for p in i..=count - n + i {
                for q in i - 1..p {
                    let mut link = 0.0;
                    if own.contains(&(i - 1)) && p != q + 1 {
                        link -= 2.0;
                    } else if own.contains(&(i - 1)) && paired.contains(&q) {
                        link += 2.0;
                    }
                    if paired.contains(&q) && p != q + 1 {
                        link -= 2.0;
                    }
                    if p > 0 && paired.contains(&(p - 1)) && q != p - 1 {
                        link -= 2.0;
                    }
                    let value = best[i - 1][q] + link;
                    if value > best[i][p] {
                        best[i][p] = value;
                        back[i][p] = q;
                    }
                }
                best[i][p] += unary(i, p);
            }
        }
        let score = |p: usize| best[n - 1][p] - if paired.contains(&p) { 2.0 } else { 0.0 };
        let mut p = n - 1;
        for candidate in n..count {
            if score(candidate) > score(p) {
                p = candidate;
            }
        }
        let mut positions = vec![p];
        for i in (1..n).rev() {
            p = back[i][p];
            positions.push(p);
        }
        positions.reverse();
        if positions.len() != n {
            bail!("invalid Copisteria staff alignment");
        }
        placements.push(
            positions
                .into_iter()
                .zip(system.staves.iter().copied())
                .collect(),
        );
    }
    Ok(PartLayout { plans, placements })
}
