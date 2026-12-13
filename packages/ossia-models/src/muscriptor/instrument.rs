use super::tokenizer::{self, Event};
use anyhow::{anyhow, Result};
use std::ffi::OsString;

pub(super) struct InstrumentCondition {
    pub groups: Vec<i64>,
    programs: Vec<i32>,
    drums: bool,
}

impl InstrumentCondition {
    /// Drum tokens are separate, so only melodic programs can label a pitch.
    pub fn single_program(&self) -> Option<i32> {
        match self.programs.as_slice() {
            [program] => Some(*program),
            _ => None,
        }
    }

    pub fn parse(value: Option<&OsString>) -> Result<Option<Self>> {
        let Some(value) = value else { return Ok(None) };
        let names: Vec<String> = serde_json::from_str(&value.to_string_lossy())?;
        if names.is_empty() {
            return Err(anyhow!("instrument list is empty"));
        }
        let mut groups = Vec::new();
        let mut programs = Vec::new();
        for name in &names {
            let (_, group) = tokenizer::GROUP_NAMES
                .iter()
                .find(|(valid, _)| *valid == name)
                .ok_or_else(|| anyhow!("unknown instrument category {name}"))?;
            groups.push(i64::from(*group));
            if name != "drums" {
                programs.push(
                    tokenizer::program_for_instrument(name)
                        .ok_or_else(|| anyhow!("unknown instrument program {name}"))?,
                );
            }
        }
        Ok(Some(Self {
            groups,
            programs,
            drums: names.iter().any(|n| n == "drums"),
        }))
    }

    pub fn allows(&self, id: usize) -> bool {
        match tokenizer::decode_token(id as u32) {
            Some(Event::Program(program)) => self.programs.contains(&program),
            Some(Event::Drum(_)) => self.drums,
            Some(Event::Pitch(_)) => !self.programs.is_empty(),
            _ => true,
        }
    }
}

pub(super) fn select_token(logits: &[f32], condition: Option<&InstrumentCondition>) -> i64 {
    logits[..tokenizer::VOCAB_SIZE]
        .iter()
        .enumerate()
        .filter(|(id, _)| condition.is_none_or(|c| c.allows(*id)))
        .max_by(|a, b| a.1.total_cmp(b.1))
        .unwrap()
        .0 as i64
}

#[cfg(test)]
#[path = "../../tests/muscriptor/instrument.rs"]
mod tests;
