//! Carry recognised key, time and clef state between measures.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::Reading;
use anyhow::{bail, Result};

/// Active notation settings at the start of a measure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeasureState {
    pub key: i32,
    pub time: String,
    pub clef: String,
}

impl Default for MeasureState {
    fn default() -> Self {
        Self {
            key: 0,
            time: "4/4".into(),
            clef: "G2".into(),
        }
    }
}

impl MeasureState {
    /// Update fields that the measure model recognized, preserving unknown fields.
    pub fn advance(&mut self, reading: Option<&Reading>) -> Result<()> {
        let Some(reading) = reading else {
            return Ok(());
        };
        let Some(key) = reading.heads.get("key") else {
            return Ok(());
        };
        let mut next = self.clone();
        if !key.value.is_null() {
            let Some(value) = key.value.as_i64().filter(|v| (-7..=7).contains(v)) else {
                bail!("invalid Copisteria key signature");
            };
            next.key = value as i32;
        }
        for (name, output) in [("time", &mut next.time), ("clef", &mut next.clef)] {
            let Some(head) = reading.heads.get(name) else {
                bail!("missing Copisteria measure {name}");
            };
            if !head.value.is_null() {
                *output = head
                    .value
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("invalid Copisteria measure {name}"))?
                    .to_owned();
            }
        }
        *self = next;
        Ok(())
    }
}
