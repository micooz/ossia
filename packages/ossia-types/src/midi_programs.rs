use std::collections::BTreeMap;

/// Program changes in track order, with a channel index for shared controllers.
#[derive(Default)]
pub struct MidiPrograms {
    local: BTreeMap<(usize, u8, u64, usize), u8>,
    shared: BTreeMap<(u8, u64, usize), u8>,
}

impl MidiPrograms {
    /// Insert in file order. Only the last change per track and tick is
    /// visible to other tracks, which have no ordering within that tick.
    pub fn insert(&mut self, track: usize, channel: u8, tick: u64, order: usize, program: u8) {
        self.local.insert((track, channel, tick, order), program);
        self.shared.insert((channel, tick, track), program);
    }

    /// Prefer the latest local change preceding the attack. A later change
    /// on this track must not leak back through the channel index.
    pub fn for_note(&self, track: usize, channel: u8, tick: u64, order: usize) -> Option<u8> {
        self.local
            .range((track, channel, 0, 0)..=(track, channel, tick, order))
            .next_back()
            .map(|(_, &program)| program)
            .or_else(|| self.for_channel(channel, tick, Some(track)))
    }

    /// Resolve a shared program only when tracks agree at the latest tick.
    pub fn for_channel(&self, channel: u8, tick: u64, exclude: Option<usize>) -> Option<u8> {
        let mut changes = self
            .shared
            .range((channel, 0, 0)..=(channel, tick, usize::MAX))
            .rev()
            .filter(|&(&(_, _, track), _)| Some(track) != exclude);
        let (&(_, latest, _), &program) = changes.next()?;
        changes
            .take_while(|&(&(_, time, _), _)| time == latest)
            .all(|(_, &other)| other == program)
            .then_some(program)
    }
}
