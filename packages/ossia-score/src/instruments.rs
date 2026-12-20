use crate::MidiFile;
pub use ossia_types::{
    sample_for_name as named_sample_instrument, sample_for_program as program_sample_instrument,
    SampleInstrument,
};

/// Select a sample bank from explicit metadata, defaulting to piano.
pub fn select_sample_instrument(name: Option<&str>, program: Option<u8>) -> SampleInstrument {
    let named = name.and_then(named_sample_instrument);
    let Some(program) = program else {
        return named.unwrap_or_default();
    };
    if let Some(instrument) = named {
        // Non-GM instruments (such as ukulele, erhu and guzheng) use a close GM
        // program in LilyPond MIDI output while keeping their explicit name.
        if instrument.midi_fallback_programs().contains(&program) {
            return instrument;
        }
    }
    program_sample_instrument(program).unwrap_or_default()
}

/// Indexed MIDI program changes shared by all notes in a playback build.
pub struct ProgramTimeline(ossia_types::MidiPrograms);

impl ProgramTimeline {
    /// Index track-local programs and changes from shared controller tracks.
    pub fn new(midi: &MidiFile) -> Self {
        let mut programs = ossia_types::MidiPrograms::default();
        for track in &midi.tracks {
            for change in &track.programs {
                programs.insert(
                    track.track,
                    change.channel,
                    change.time,
                    change.first_note,
                    change.program,
                );
            }
        }
        Self(programs)
    }

    /// Program at the first attack on this track and channel at the tick.
    pub fn for_track(&self, track: usize, channel: u8, tick: u64) -> Option<u8> {
        self.0.for_note(track, channel, tick, 0)
    }

    /// Resolve a specific attack using its original index in the track's notes.
    pub fn for_note(&self, track: usize, index: usize, note: &crate::MidiNote) -> Option<u8> {
        self.0.for_note(track, note.channel, note.time, index)
    }
}

/// Resolve a channel's program at a tick, rejecting conflicting simultaneous events.
pub fn midi_program_at(midi: &MidiFile, channel: u8, tick: u64) -> Option<u8> {
    let programs = ProgramTimeline::new(midi);
    programs.0.for_channel(channel, tick, None)
}
