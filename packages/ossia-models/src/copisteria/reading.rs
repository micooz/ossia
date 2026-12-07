//! Context windows for Copisteria's evidence model.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::{Evidence, EvidenceInput, TokenBatch};
use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;

fn window(source: &EvidenceInput, selected: &[usize], first_system: i16) -> Result<EvidenceInput> {
    let n = source.family.len();
    if selected.is_empty() || selected.iter().any(|i| *i >= n) {
        bail!("invalid Copisteria evidence window");
    }
    macro_rules! take {
        ($field:ident,$width:expr) => {{
            if source.$field.len() != n * $width {
                bail!("invalid Copisteria token array {}", stringify!($field));
            }
            selected
                .iter()
                .flat_map(|i| source.$field[i * $width..(i + 1) * $width].iter().copied())
                .collect()
        }};
    }
    let mut result = EvidenceInput {
        family: take!(family, 1),
        class_ids: take!(class_ids, 3),
        class_probabilities: take!(class_probabilities, 3),
        probability: take!(probability, 1),
        geometry: take!(geometry, 13),
        staff_position: take!(staff_position, 1),
        staff_count: take!(staff_count, 1),
        system: take!(system, 1),
        column: take!(column, 1),
        position_value: take!(position_value, 1),
        position_probability: take!(position_probability, 1),
        dots: take!(dots, 4),
        voice: take!(voice, 4),
        grace: take!(grace, 3),
        stem: take!(stem, 3),
        class_mask: vec![0; selected.len()],
        attribute_mask: vec![0; selected.len()],
        padding: vec![false; selected.len()],
    };
    for value in &mut result.system {
        *value = value
            .checked_sub(first_system)
            .context("invalid system index")?;
    }
    let min = *result.column.iter().min().unwrap();
    for value in &mut result.column {
        *value = value.checked_sub(min).context("invalid measure column")?;
    }
    Ok(result)
}

/// Run one neighbouring-system window per system; results are keyed by symbol index.
pub fn read_context(
    evidence: &mut Evidence,
    batch: &TokenBatch,
    system_count: usize,
) -> Result<BTreeMap<usize, BTreeMap<String, Vec<f32>>>> {
    if batch.symbols.len() != batch.input.family.len()
        || batch.input.system.len() != batch.symbols.len()
        || system_count > i16::MAX as usize
        || batch
            .input
            .system
            .iter()
            .any(|s| *s < 0 || *s as usize >= system_count)
    {
        bail!("invalid Copisteria page token systems");
    }
    let mut result = BTreeMap::new();
    for system in 0..system_count {
        let mut lo = system.saturating_sub(1);
        let hi = (system + 1).min(system_count - 1);
        let mut selected: Vec<usize> = batch
            .input
            .system
            .iter()
            .enumerate()
            .filter_map(|(i, s)| ((*s as usize) >= lo && (*s as usize) <= hi).then_some(i))
            .collect();
        if selected.len() > 1024 {
            lo = system;
            selected.retain(|i| batch.input.system[*i] as usize == system);
        }
        for chunk in selected.chunks(1024) {
            let outputs = evidence.infer(window(&batch.input, chunk, lo as i16)?)?;
            for (row, &token) in chunk.iter().enumerate() {
                if batch.input.system[token] as usize != system {
                    continue;
                }
                let mut values = BTreeMap::new();
                for (name, array) in &outputs {
                    if array.shape.len() != 3
                        || array.shape[0] != 1
                        || array.shape[1] != chunk.len()
                        || array.shape[2] == 0
                        || array.values.len() != chunk.len() * array.shape[2]
                    {
                        bail!("invalid Copisteria evidence head {name}");
                    }
                    let width = array.shape[2];
                    values.insert(
                        name.clone(),
                        array.values[row * width..(row + 1) * width].to_vec(),
                    );
                }
                result.insert(batch.symbols[token], values);
            }
        }
    }
    Ok(result)
}
