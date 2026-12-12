use crate::defaults::{FloatType, IntegerType};
use ordered_float::OrderedFloat;
use std::fmt::{Display, Formatter};
use std::hash::{Hash, Hasher};

/// Residual pitch adjustment after spelling the written accidental.
#[derive(Clone, Debug)]
pub struct Microtone(FloatType);

impl Microtone {
    pub(crate) fn from_cents(cents: FloatType) -> Self {
        Self(cents)
    }
    pub fn alter(&self) -> FloatType {
        self.0 * 0.01
    }
    pub fn cents(&self) -> FloatType {
        self.0
    }
}

impl Display for Microtone {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let sign = if self.0 >= 0.0 { "+" } else { "-" };
        write!(f, "({sign}{}c)", self.0.round().abs() as IntegerType)
    }
}

impl PartialEq for Microtone {
    fn eq(&self, other: &Self) -> bool {
        self.cents() == other.cents()
    }
}

impl Eq for Microtone {}

/// Hashes what equality compares, the total shift in cents.
impl Hash for Microtone {
    fn hash<H: Hasher>(&self, state: &mut H) {
        OrderedFloat(self.cents()).hash(state);
    }
}

/// music21's `_convertCentsToAlterAndCents`: how much of a cent shift becomes
/// an accidental, in quarter-tone steps, and what is left as a microtone.
/// Ported as written, including the loop upstream runs for shifts below
/// -150 cents, which adds whole tones until the value passes +100 rather than
/// stopping at zero; nothing here relies on that range.
pub(super) fn cents_to_alter_and_cents(shift: FloatType) -> (FloatType, FloatType) {
    let mut value = shift;
    let mut alter_add = 0.0;
    if value > 150.0 {
        let increment = (value / 100.0).floor();
        value -= increment * 100.0;
        alter_add += increment;
    } else if value < -150.0 {
        while value < 100.0 {
            value += 100.0;
            alter_add -= 1.0;
        }
    }
    let (alter_shift, cents) = if value < -75.0 {
        (-1.0, value + 100.0)
    } else if value < -25.0 {
        (-0.5, value + 50.0)
    } else if value <= 25.0 {
        (0.0, value)
    } else if value <= 75.0 {
        (0.5, value - 50.0)
    } else {
        (1.0, value - 100.0)
    };
    (alter_shift + alter_add, cents)
}

#[cfg(test)]
#[path = "../../tests/pitch/microtone.rs"]
mod tests;
