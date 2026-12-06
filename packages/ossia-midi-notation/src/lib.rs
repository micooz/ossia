//! Algorithms for interpreting performance MIDI as written notation.

mod quantization;
pub use quantization::{
    quantize_notes, NotationGrid, PerformanceNote, QuantizedNote, QuantizedNotes,
};

mod musicxml;
#[cfg(test)]
pub(crate) use musicxml::write_musicxml;
pub use musicxml::{write_musicxml_with_pickup, TimeSignature};

mod subdivision;
pub(crate) use subdivision::*;
mod meter;
pub(crate) use meter::*;
mod midi;
pub use midi::{read_piano_midi, PerformancePedal, PianoPerformance};
mod beat_decode;
pub use beat_decode::{decode_pulses, PulseCandidates, PulseTrack};
mod meter_path;
pub(crate) use meter_path::*;
mod meter_grid;
pub(crate) use meter_grid::build_meter_grid;
pub use meter_grid::MeterGrid;
mod meter_features;
pub(crate) use meter_features::*;
mod cadence;
pub(crate) use cadence::*;
mod model_grid;
pub use model_grid::infer_meter_grid;
