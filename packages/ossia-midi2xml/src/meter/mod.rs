//! Infer notation grids and time signatures from pulse and note evidence.

mod accents;
pub(crate) mod beat_decode;
mod cadence;
mod continuity;
mod features;
mod grid;
mod inference;
mod joint;
mod path;
mod scale;
mod segments;
mod selection;
mod subdivision;

// Pulses per bar, numerator and denominator. Simple and compound meters
// each occupy three consecutive entries, ordered by pulse count.
const METERS: [(usize, u8, u8); 6] = [
    (2, 2, 4),
    (3, 3, 4),
    (4, 4, 4),
    (2, 6, 8),
    (3, 9, 8),
    (4, 12, 8),
];

use cadence::{boundary_strength, meter_weights, persistent_switches, section_weights};
use features::{
    beat_likelihood, local_intervals, meter_probabilities, opening_pulses, ternary_support,
};
use grid::build_meter_grid;
use path::{solve_meter_path, MeterEvidence};
use selection::{choose_pulses, corroborated_count_changes, stable_count_changes, PulseChoice};
use subdivision::subdivision_confidence;

pub use grid::MeterGrid;
pub use inference::infer_meter_grid;
