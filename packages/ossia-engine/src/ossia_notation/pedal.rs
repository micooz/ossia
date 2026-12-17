use super::PEDAL_TICKS_PER_QUARTER;
use crate::AppError;
use ossia_midi2xml::{NotationGrid, PerformancePedal};

#[derive(Default)]
pub(super) struct PedalLosses {
    partial: bool,
    clamped: bool,
    rounded: bool,
    collapsed: bool,
}

impl PedalLosses {
    pub(super) fn quantize(
        &mut self,
        grid: &NotationGrid,
        channel_pedal: &[PerformancePedal],
    ) -> Result<Vec<(u64, bool)>, AppError> {
        let mut pedal = Vec::new();
        let mut down = false;
        for event in channel_pedal {
            self.partial |= event.value != 0 && event.value != 127;
            let next = event.value >= 64;
            if next == down {
                continue;
            }
            let position = grid.position(event.seconds)? * PEDAL_TICKS_PER_QUARTER as f64;
            if !position.is_finite() || position > u64::MAX as f64 {
                return Err(AppError::invalid("pedal time is too large"));
            }
            self.clamped |= position < 0.0;
            self.rounded |= (position - position.round_ties_even()).abs() > 1e-3;
            pedal.push((position.max(0.0).round_ties_even() as u64, next));
            down = next;
        }
        self.collapsed |= coalesce_pedal(&mut pedal);
        Ok(pedal)
    }

    pub(super) fn report(self, unmapped: bool, losses: &mut Vec<String>) {
        if self.partial {
            losses.push(
                "MIDI sustain pedal values were reduced to on/off; half-pedal detail is lost"
                    .into(),
            );
        }
        if unmapped {
            losses.push("MIDI sustain pedal events on channels without notes could not be assigned to a score part".into());
        }
        if self.clamped {
            losses.push(
                "MIDI sustain pedal events before the notation grid were moved to its start".into(),
            );
        }
        if self.rounded {
            losses.push(
                "MIDI sustain pedal positions were rounded to 1/480000 of a quarter note".into(),
            );
        }
        if self.collapsed {
            losses.push("Multiple MIDI sustain changes mapped to the same score position; intermediate changes were omitted".into());
        }
    }
}

fn coalesce_pedal(events: &mut Vec<(u64, bool)>) -> bool {
    let mut grouped: Vec<(u64, bool)> = Vec::with_capacity(events.len());
    let mut collapsed = false;
    for &(tick, next) in events.iter() {
        if let Some(last) = grouped.last_mut().filter(|last| last.0 == tick) {
            last.1 = next;
            collapsed = true;
        } else {
            grouped.push((tick, next));
        }
    }
    let mut down = false;
    grouped.retain(|(_, next)| {
        let changed = *next != down;
        down = *next;
        changed
    });
    *events = grouped;
    collapsed
}

#[cfg(test)]
#[path = "../../tests/ossia_notation/pedal.rs"]
mod tests;
