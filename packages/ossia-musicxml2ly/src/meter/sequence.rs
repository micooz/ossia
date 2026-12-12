//! Partition meter ratios into groups for display and beat validation.
//! When several groupings fit, use the first conventional one.

use crate::defaults::{FloatType, UnsignedIntegerType};
use crate::error::{Error, Result};

const MAX_DENOMINATOR: UnsignedIntegerType = 128;

/// How close two quarter lengths must be to count as the same boundary.
const OFFSET_TOLERANCE: FloatType = 1e-9;

/// A written span of a bar, optionally divided into smaller spans.
#[derive(Clone, Debug, PartialEq)]
pub struct MeterTerminal {
    numerator: UnsignedIntegerType,
    denominator: UnsignedIntegerType,
    /// What this span is itself divided into, if anything. A terminal with
    /// parts is music21's `MeterSequence`; one without is a leaf.
    parts: Vec<MeterTerminal>,
    /// Whether this was written with its numerators summed over one
    /// denominator, `3+2/8`, rather than part by part, `3/8+2/8`: music21's
    /// `summedNumerator`.
    summed_numerator: bool,
}

impl MeterTerminal {
    /// A span of `numerator/denominator`, undivided. A
    /// numerator of nought is a span of no length, which is what music21's
    /// `MeterTerminal()` given nothing is.
    fn new(numerator: UnsignedIntegerType, denominator: UnsignedIntegerType) -> Result<Self> {
        if denominator == 0 {
            return Err(Error::Meter(
                "a meter terminal denominator must be non-zero".to_string(),
            ));
        }
        Ok(Self {
            numerator,
            denominator,
            parts: Vec::new(),
            summed_numerator: false,
        })
    }

    /// Keep the parsed groups in display order, including a single whole bar.
    /// Only the enclosing ratio uses their least common denominator.
    pub(super) fn from_ratios(
        ratios: &[(UnsignedIntegerType, UnsignedIntegerType)],
        summed_numerator: bool,
    ) -> Result<Self> {
        let too_large = || Error::Meter("mixed meter ratio is too large".into());
        let mut denominator: UnsignedIntegerType = 1;
        let mut parts = Vec::with_capacity(ratios.len());
        for &(n, d) in ratios {
            parts.push(Self::new(n, d)?);
            denominator = (denominator / num::integer::gcd(denominator, d))
                .checked_mul(d)
                .ok_or_else(too_large)?;
        }
        let mut numerator: UnsignedIntegerType = 0;
        for &(n, d) in ratios {
            let scaled = n.checked_mul(denominator / d).ok_or_else(too_large)?;
            numerator = numerator.checked_add(scaled).ok_or_else(too_large)?;
        }
        Ok(Self {
            numerator,
            denominator,
            parts,
            summed_numerator,
        })
    }

    pub(super) fn summed_numerator(&self) -> bool {
        self.summed_numerator
    }

    pub(super) fn quarter_length(&self) -> FloatType {
        FloatType::from(self.numerator) * (4.0 / FloatType::from(self.denominator))
    }

    pub(super) fn parts(&self) -> &[Self] {
        &self.parts
    }

    fn with_parts(&self, parts: Vec<Self>) -> Result<Self> {
        let total: FloatType = parts.iter().map(Self::quarter_length).sum();
        if (total - self.quarter_length()).abs() > OFFSET_TOLERANCE {
            let ratios = parts
                .iter()
                .map(|part| format!("'{}/{}'", part.numerator, part.denominator))
                .collect::<Vec<_>>();
            return Err(Error::Meter(format!(
                "Cannot set partition by [{}]",
                ratios.join(", ")
            )));
        }
        Ok(Self {
            numerator: self.numerator,
            denominator: self.denominator,
            summed_numerator: self.summed_numerator,
            parts,
        })
    }

    /// Select the first conventional grouping of the requested size.
    /// Compound and asymmetric groups precede equal divisions.
    pub(super) fn partitioned_by_count(&self, count: UnsignedIntegerType) -> Result<Self> {
        let n = self.numerator;
        let d = self.denominator;
        let equal = |units, denominator| {
            self.with_parts(vec![Self::new(units, denominator)?; count as usize])
        };
        match (n, count) {
            (_, 1) => return equal(n, d),
            (_, k) if n > 3 && n.is_multiple_of(3) && k == n / 3 => return equal(3, d),
            (5, 2) => return self.partitioned_by_list(&[2, 3]),
            (7, 3) => return self.partitioned_by_list(&[2, 2, 3]),
            (10, 4) => return self.partitioned_by_list(&[2, 2, 3, 3]),
            (1, 2) if d <= MAX_DENOMINATOR / 2 => return equal(1, d * 2),
            (_, k) if n > 1 && k == n && d <= MAX_DENOMINATOR => return equal(1, d),
            _ => {}
        }

        // Try successively longer note values before dividing the numerator.
        // Keep the total-length check for odd denominators.
        let (mut units, mut denominator) = (n, d);
        while units > count && units.is_multiple_of(2) && denominator >= 2 {
            units /= 2;
            denominator /= 2;
            if units == count && count > 1 {
                return equal(1, denominator);
            }
        }
        if count > 1 && count.is_power_of_two() && n > count && n.is_multiple_of(count) {
            return equal(n / count, d);
        }
        Err(Error::Meter(format!(
            "Cannot set partition by {count} ({n}/{d})"
        )))
    }

    /// Explicit beam and beat groups use the written denominator.
    pub(super) fn partitioned_by_list(&self, numerators: &[UnsignedIntegerType]) -> Result<Self> {
        if numerators.iter().sum::<UnsignedIntegerType>() != self.numerator {
            return Err(Error::Meter(format!(
                "Cannot set partition by {numerators:?} ({}/{})",
                self.numerator, self.denominator
            )));
        }
        let parts = numerators
            .iter()
            .map(|&n| Self::new(n, self.denominator))
            .collect::<Result<_>>()?;
        self.with_parts(parts)
    }

    /// Each group in a quarter-note beam is split in two or into its
    /// written number of quarters for the three-quarter group in 5/4.
    pub(super) fn subdivide_quarter_beams(&mut self) -> Result<()> {
        for part in &mut self.parts {
            *part = part.partitioned_by_count(part.numerator.max(2))?;
        }
        Ok(())
    }

    pub(super) fn subdivided_partitions_equal(&self) -> Result<Self> {
        let mut out = self.clone();
        for part in &mut out.parts {
            let count = match part.numerator {
                1 | 2 | 4 | 8 | 16 | 32 | 64 => 2,
                6 | 9 | 12 | 15 | 18 | 21 | 24 | 27 => part.numerator / 3,
                other => other,
            };
            *part = part.partitioned_by_count(count)?;
        }
        Ok(out)
    }

    pub(super) fn partition_display(&self) -> String {
        self.parts
            .iter()
            .map(|part| format!("{}/{}", part.numerator, part.denominator))
            .collect::<Vec<_>>()
            .join("+")
    }
}
