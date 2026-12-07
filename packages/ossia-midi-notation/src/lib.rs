//! Algorithms for interpreting performance MIDI as written notation.

mod beat_decode;
mod meter;
mod midi;
mod midi_grid;
mod musicxml;
mod quantization;

pub use beat_decode::{decode_pulses, PulseCandidates, PulseTrack};
pub use meter::{infer_meter_grid, MeterGrid};
pub use midi::{
    read_performance_midi, NotationInstrument, Performance, PerformancePedal, PerformanceSource,
};
pub use midi_grid::{midi_notation_grid, midi_notation_grid_with_meter};
pub use musicxml::{
    write_musicxml_parts, write_musicxml_with_metadata, write_musicxml_with_pickup, NotationPart,
    TimeSignature,
};
pub use quantization::{
    quantize_notes, simplify_melody_gaps, NotationGrid, PerformanceNote, QuantizedNote,
    QuantizedNotes,
};

#[cfg(test)]
pub(crate) use musicxml::write_musicxml;
