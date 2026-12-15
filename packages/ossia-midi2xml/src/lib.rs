//! Algorithms for interpreting performance MIDI as written notation.

mod meter;
mod midi;
mod musicxml;
mod quantization;

pub use meter::beat_decode::{decode_pulses, PulseCandidates, PulseTrack};
pub use meter::{infer_meter_grid, MeterGrid};
pub use midi::{
    midi_key_signatures, midi_named_piano_hands, read_performance_midi,
    read_selected_performance_midi, MidiKeySignatures, Performance, PerformancePedal,
    PerformanceSource,
};
pub use midi::{midi_notation_grid, midi_notation_grid_with_meter, quantized_midi_grid};
pub use musicxml::{
    write_musicxml_parts, write_musicxml_parts_with_keys, write_musicxml_with_metadata,
    write_musicxml_with_pickup, KeySignature, NotationPart, TimeSignature,
};
pub use ossia_types::NotationInstrument;
pub use quantization::{
    quantize_drums, quantize_notes, quantize_piano_performance, simplify_melody_gaps,
    InferredPlayback, NotationGrid, PerformanceNote, QuantizedNote, QuantizedNotes,
};

#[cfg(test)]
pub(crate) use musicxml::write_musicxml;
