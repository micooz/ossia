//! Printed metronome marks, playback tempos and beat-unit equations.

use crate::{defaults::FloatType, display::Drawn, duration::Duration, notation::Placement};

/// Only a printed count can generate a LilyPond tempo command.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MetronomeMark {
    number: Option<FloatType>,
    referent: Duration,
    number_sounding: Option<FloatType>,
    parentheses: Drawn<bool>,
    placement: Drawn<Option<Placement>>,
}

impl MetronomeMark {
    pub fn number(&self) -> Option<FloatType> {
        self.number
    }

    pub fn referent(&self) -> &Duration {
        &self.referent
    }

    /// Suppress rounding noise while retaining genuinely fractional counts.
    pub fn set_number(&mut self, number: FloatType) {
        let rounded = number.round_ties_even();
        self.number = Some(if (rounded - number).abs() < 1e-6 {
            rounded
        } else {
            number
        });
    }

    pub fn set_referent(&mut self, referent: Duration) {
        self.referent = referent;
    }

    pub fn set_parentheses(&mut self, parentheses: bool) {
        self.parentheses.0 = parentheses;
    }

    pub fn set_placement(&mut self, placement: Option<Placement>) {
        self.placement.0 = placement;
    }

    pub fn with_number_sounding(mut self, number: FloatType) -> Self {
        self.number_sounding = Some(number);
        self
    }
}

/// MusicXML supplies two written beat units without a tempo count.
#[derive(Clone, Debug, PartialEq)]
pub struct MetricModulation {
    old: Duration,
    next: Duration,
    parentheses: bool,
    placement: Drawn<Option<Placement>>,
}

impl MetricModulation {
    pub fn new(
        old: Duration,
        next: Duration,
        parentheses: bool,
        placement: Option<Placement>,
    ) -> Self {
        Self {
            old,
            next,
            parentheses,
            placement: Drawn(placement),
        }
    }
}

#[cfg(test)]
#[path = "../tests/tempo.rs"]
mod tests;
