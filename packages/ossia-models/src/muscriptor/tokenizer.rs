//! MT3-style MIDI token vocabulary and the streaming token → note-event decoder.
//!
//! The vocabulary layout is fixed: `PAD`, `EOS`, `UNK`, then `shift`
//! (`max_shift_steps` values), `pitch` (128), `velocity` (2), `tie`,
//! `program` (130) and `drum` (128) ranges.

use std::collections::HashMap;

pub const MAX_SHIFT_STEPS: u32 = 1001;
/// 3 special tokens + 1001 shift + 128 pitch + 2 velocity + 1 tie + 130
/// program + 128 drum.
pub const VOCAB_SIZE: usize = 1393;
pub const EOS_ID: u32 = 1;
pub const DRUM_PROGRAM: i32 = 128;
pub const MINIMUM_NOTE_DURATION_SEC: f64 = 0.01;
const UNKNOWN_PROGRAM: i32 = -1;
const UNKNOWN_INSTRUMENT: &str = "__unknown_muscriptor_program";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Pad,
    Eos,
    Unk,
    Shift(u32),
    Pitch(u8),
    Velocity(u8),
    Tie,
    Program(i32),
    Drum(u8),
}

pub fn decode_token(token: u32) -> Option<Event> {
    let mut t = token;
    match t {
        0 => return Some(Event::Pad),
        1 => return Some(Event::Eos),
        2 => return Some(Event::Unk),
        _ => t -= 3,
    }
    if t < MAX_SHIFT_STEPS {
        return Some(Event::Shift(t));
    }
    t -= MAX_SHIFT_STEPS;
    if t < 128 {
        return Some(Event::Pitch(t as u8));
    }
    t -= 128;
    if t < 2 {
        return Some(Event::Velocity(t as u8));
    }
    t -= 2;
    if t < 1 {
        return Some(Event::Tie);
    }
    t -= 1;
    if t < 130 {
        return Some(Event::Program(t as i32));
    }
    t -= 130;
    if t < 128 {
        return Some(Event::Drum(t as u8));
    }
    None
}

/// The `MT3_FULL_PLUS` grouping of General MIDI programs, as `(group_id,
/// programs)` pairs, followed by singleton groups for every unassigned
/// program in `0..128` (matching the reference tokenizer's
/// `misc_programs="SINGLETON_GROUPS"`, `is_mt3=True` construction).
pub fn group_program_map() -> Vec<Vec<i32>> {
    let mut groups: Vec<Vec<i32>> = vec![
        vec![0, 1, 3, 6, 7],
        vec![2, 4, 5],
        (8..16).collect(),
        (16..24).collect(),
        vec![24, 25],
        vec![26, 27, 28],
        vec![29, 30, 31],
        vec![32, 35],
        vec![33, 34, 36, 37, 38, 39],
        vec![40],
        vec![41],
        vec![42],
        vec![43],
        vec![46],
        vec![47],
        vec![48, 49, 44, 45],
        vec![50, 51],
        vec![52, 53, 54],
        vec![55],
        vec![56, 59],
        vec![57],
        vec![58],
        vec![60],
        vec![61, 62, 63],
        vec![64, 65],
        vec![66],
        vec![67],
        vec![68],
        vec![69],
        vec![70],
        vec![71],
        (72..80).collect(),
        (80..88).collect(),
        (88..96).collect(),
        vec![100],
        vec![101],
    ];
    let assigned: std::collections::HashSet<i32> = groups.iter().flatten().copied().collect();
    for p in 0..128 {
        if !assigned.contains(&p) {
            groups.push(vec![p]);
        }
    }
    groups
}

/// Human-readable names of the `MT3_FULL_PLUS` instrument groups, in group-id
/// order. `("drums", 36)` names the first misc singleton group; the group ids
/// index the model's learned conditioning classes and must not change.
pub use ossia_types::MUSCRIPTOR_INSTRUMENT_GROUPS as GROUP_NAMES;

/// Map a decoded program number to a readable instrument name. The decoded
/// program is always the first program of its group; unassigned programs
/// surface as `program_<n>`.
pub fn instrument_for_program(program: i32) -> String {
    if program == DRUM_PROGRAM {
        return "drums".to_string();
    }
    let groups = group_program_map();
    for (name, gid) in GROUP_NAMES.iter() {
        if let Some(programs) = groups.get(*gid as usize) {
            // The drums conditioning ID overlaps a melodic singleton group.
            if *name != "drums" && programs.first() == Some(&program) {
                return name.to_string();
            }
        }
    }
    format!("program_{program}")
}

/// Inverse of [`instrument_for_program`] for MIDI assembly.
pub fn program_for_instrument(instrument: &str) -> Option<i32> {
    if instrument == "drums" {
        return Some(DRUM_PROGRAM);
    }
    if let Some(n) = instrument.strip_prefix("program_") {
        return n.parse().ok();
    }
    let groups = group_program_map();
    GROUP_NAMES
        .iter()
        .find(|(name, _)| *name == instrument)
        .and_then(|(_, gid)| groups.get(*gid as usize))
        .and_then(|programs| programs.first().copied())
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteStart {
    pub pitch: u8,
    pub start_time: f64,
    pub index: usize,
    pub instrument: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum NoteEvent {
    Start(NoteStart),
    End { end_time: f64, start_index: usize },
}

/// Streaming decoder from model tokens to [`NoteEvent`]s.
///
/// Feed each segment with [`TokenDecoder::start_chunk`] followed by its tokens
/// (EOS already stripped) through [`TokenDecoder::push`], then call
/// [`TokenDecoder::finish`] once at the end of the stream. Every emitted
/// `Start` is matched by exactly one later `End` with the same index.
///
/// Each chunk begins with a *tie prologue* — `(program, pitch)` pairs for
/// notes sustained from the previous chunk, terminated by a `tie` token —
/// after which open notes not in the tie set are closed at the boundary.
/// A prologue note not already open begins at the chunk boundary.
#[derive(Debug, Clone, Default)]
pub struct TokenDecoder {
    open_notes: HashMap<(i32, u8), NoteStart>,
    next_index: usize,
    seek_time: f64,
    next_seek_time: Option<f64>,
    start_tick: i64,
    tick_state: i64,
    program_state: Option<i32>,
    default_program: Option<i32>,
    observed_programs: std::collections::HashSet<i32>,
    has_unknown_notes: bool,
    velocity_state: Option<u8>,
    in_prologue: bool,
    skip_rest: bool,
    tie_set: std::collections::HashSet<(i32, u8)>,
    chunk_started: bool,
    frame_rate: f64,
}

impl TokenDecoder {
    /// Recover unlabelled notes from a unique melodic program, or count omissions.
    pub fn resolve_instruments(&self, events: &mut Vec<NoteEvent>) -> anyhow::Result<usize> {
        if !self.has_unknown_notes {
            return Ok(0);
        }
        if self.observed_programs.len() == 1 {
            let instrument = instrument_for_program(*self.observed_programs.iter().next().unwrap());
            for event in events {
                if let NoteEvent::Start(note) = event {
                    if note.instrument == UNKNOWN_INSTRUMENT {
                        note.instrument.clone_from(&instrument);
                    }
                }
            }
            return Ok(0);
        }

        // Drop both events for each unassignable note, counting it only once.
        let mut unknown = std::collections::HashSet::new();
        events.retain(|event| match event {
            NoteEvent::Start(note) if note.instrument == UNKNOWN_INSTRUMENT => {
                unknown.insert(note.index);
                false
            }
            NoteEvent::End { start_index, .. } => !unknown.contains(start_index),
            _ => true,
        });
        if events.is_empty() {
            anyhow::bail!("MuScriptor omitted the instrument for some notes; select a single instrument and transcribe again");
        }
        Ok(unknown.len())
    }

    fn set_program(&mut self, program: i32) {
        if (0..DRUM_PROGRAM).contains(&program) {
            self.observed_programs.insert(program);
        }
        self.program_state = (0..=DRUM_PROGRAM).contains(&program).then_some(program);
    }

    /// Use the selected instrument until the model emits a program token.
    pub fn with_default_program(mut self, program: Option<i32>) -> Self {
        self.default_program = program;
        self
    }

    pub fn new(frame_rate: usize) -> Self {
        Self {
            frame_rate: frame_rate as f64,
            ..Default::default()
        }
    }

    fn mint(&mut self, pitch: u8, start_time: f64, instrument: String) -> NoteStart {
        let ev = NoteStart {
            pitch,
            start_time,
            index: self.next_index,
            instrument,
        };
        self.next_index += 1;
        ev
    }

    fn close_all_at_boundary(&mut self, out: &mut Vec<NoteEvent>) {
        let mut open: Vec<_> = self.open_notes.drain().map(|(_, v)| v).collect();
        open.sort_by_key(|ev| ev.index);
        for ev in open {
            out.push(NoteEvent::End {
                end_time: self.seek_time,
                start_index: ev.index,
            });
        }
    }

    /// Encode unfinished notes when their programs are known; otherwise let
    /// the model predict the tie prologue.
    pub fn tie_prelude(&self) -> Vec<i64> {
        let mut keys: Vec<_> = self.open_notes.keys().copied().collect();
        if keys.is_empty() || keys.iter().any(|(program, _)| *program == UNKNOWN_PROGRAM) {
            return Vec::new();
        }
        keys.sort_unstable();
        let mut tokens = Vec::with_capacity(keys.len() * 2 + 1);
        let mut last_program = None;
        for (program, pitch) in keys {
            if last_program != Some(program) {
                tokens.push(1135 + i64::from(program));
                last_program = Some(program);
            }
            tokens.push(1004 + i64::from(pitch));
        }
        tokens.push(1134);
        tokens
    }

    pub fn start_chunk(
        &mut self,
        seek_time: f64,
        next_seek_time: Option<f64>,
        out: &mut Vec<NoteEvent>,
    ) {
        // A previous chunk that never closed its tie prologue is malformed:
        // every still-open note ends at that chunk's boundary.
        if self.chunk_started && self.in_prologue {
            self.close_all_at_boundary(out);
        }
        self.seek_time = seek_time;
        self.next_seek_time = next_seek_time;
        self.start_tick = (seek_time * self.frame_rate).round_ties_even() as i64;
        self.tick_state = self.start_tick;
        self.program_state = self.default_program;
        self.velocity_state = None;
        self.in_prologue = true;
        self.skip_rest = false;
        self.tie_set.clear();
        self.chunk_started = true;
    }

    pub fn push(&mut self, token: u32, out: &mut Vec<NoteEvent>) {
        let event = match decode_token(token) {
            Some(event) => event,
            None => return,
        };

        if self.in_prologue {
            match event {
                Event::Tie => {
                    // End of the tie section: close prior notes not sustained here.
                    self.in_prologue = false;
                    self.velocity_state = None;
                    let mut to_close: Vec<_> = self
                        .open_notes
                        .iter()
                        .filter(|(key, _)| !self.tie_set.contains(key))
                        .map(|(key, ev)| (*key, ev.index))
                        .collect();
                    to_close.sort_by_key(|&(_, index)| index);
                    for (key, index) in to_close {
                        self.open_notes.remove(&key);
                        out.push(NoteEvent::End {
                            end_time: self.seek_time,
                            start_index: index,
                        });
                    }
                }
                Event::Shift(_) => {
                    // No tie token: the chunk is malformed. Close all open
                    // notes at the boundary and drop the rest of the chunk.
                    self.in_prologue = false;
                    self.skip_rest = true;
                    let seek_time = self.seek_time;
                    let mut open: Vec<_> = self.open_notes.drain().map(|(_, v)| v.index).collect();
                    open.sort_unstable();
                    for index in open {
                        out.push(NoteEvent::End {
                            end_time: seek_time,
                            start_index: index,
                        });
                    }
                }
                Event::Program(p) => self.set_program(p),
                Event::Pitch(pitch) => {
                    let program = self.program_state.unwrap_or(UNKNOWN_PROGRAM);
                    let key = (program, pitch);
                    if program != UNKNOWN_PROGRAM && !self.open_notes.contains_key(&key) {
                        if let Some(open) = self.open_notes.remove(&(UNKNOWN_PROGRAM, pitch)) {
                            self.open_notes.insert(key, open);
                        }
                    }
                    if self.tie_set.insert(key) && !self.open_notes.contains_key(&key) {
                        let instrument = if program == UNKNOWN_PROGRAM {
                            self.has_unknown_notes = true;
                            UNKNOWN_INSTRUMENT.to_owned()
                        } else {
                            instrument_for_program(program)
                        };
                        let start = self.mint(pitch, self.seek_time, instrument);
                        self.open_notes.insert(key, start.clone());
                        out.push(NoteEvent::Start(start));
                    }
                }
                _ => {}
            }
            return;
        }

        if self.skip_rest {
            return;
        }

        match event {
            Event::Shift(v) => {
                if v > 0 {
                    self.tick_state = self.start_tick + v as i64;
                }
            }
            Event::Program(p) => self.set_program(p),
            Event::Velocity(v) => self.velocity_state = Some(v),
            Event::Drum(pitch) => {
                let time = self.tick_state as f64 / self.frame_rate;
                if self.next_seek_time.is_none_or(|next| time < next) {
                    let start = self.mint(pitch, time, "drums".to_string());
                    let index = start.index;
                    out.push(NoteEvent::Start(start));
                    out.push(NoteEvent::End {
                        end_time: time + MINIMUM_NOTE_DURATION_SEC,
                        start_index: index,
                    });
                }
            }
            Event::Pitch(pitch) => {
                let Some(velocity) = self.velocity_state else {
                    return;
                };
                let program = self.program_state.unwrap_or(UNKNOWN_PROGRAM);
                let time = self.tick_state as f64 / self.frame_rate;
                if self.next_seek_time.is_some_and(|next| time >= next) {
                    return;
                }
                let key = (program, pitch);
                let open = self.open_notes.remove(&key).or_else(|| {
                    (program != UNKNOWN_PROGRAM)
                        .then(|| self.open_notes.remove(&(UNKNOWN_PROGRAM, pitch)))
                        .flatten()
                });
                if let Some(open) = open {
                    out.push(NoteEvent::End {
                        end_time: time,
                        start_index: open.index,
                    });
                }
                if velocity > 0 {
                    let instrument = if program == UNKNOWN_PROGRAM {
                        self.has_unknown_notes = true;
                        UNKNOWN_INSTRUMENT.to_owned()
                    } else {
                        instrument_for_program(program)
                    };
                    let start = self.mint(pitch, time, instrument);
                    self.open_notes.insert(key, start.clone());
                    out.push(NoteEvent::Start(start));
                }
            }
            _ => {}
        }
    }

    /// End of stream: close anything still open. A well-formed final chunk
    /// uses the minimum-duration fallback; a chunk that ended mid-prologue
    /// closes at its boundary.
    pub fn finish(&mut self, out: &mut Vec<NoteEvent>) {
        if self.chunk_started && self.in_prologue {
            self.close_all_at_boundary(out);
        } else {
            let mut open: Vec<_> = self.open_notes.drain().map(|(_, v)| v).collect();
            open.sort_by_key(|ev| ev.index);
            for ev in open {
                out.push(NoteEvent::End {
                    end_time: ev.start_time + MINIMUM_NOTE_DURATION_SEC,
                    start_index: ev.index,
                });
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub is_drum: bool,
    /// MIDI program number (0-127); 128 for drums.
    pub program: i32,
    pub onset: f64,
    pub offset: f64,
    pub pitch: u8,
}

fn sort_notes(notes: &mut [Note]) {
    notes.sort_by(|a, b| {
        a.onset
            .total_cmp(&b.onset)
            .then(a.is_drum.cmp(&b.is_drum))
            .then(a.program.cmp(&b.program))
            .then(a.pitch.cmp(&b.pitch))
            .then(a.offset.total_cmp(&b.offset))
    });
}

/// Reassemble [`Note`]s from a `NoteEvent` stream and apply the reference
/// note-cleanup pass (minimum durations, per-channel overlap trimming, final
/// sort).
pub fn events_to_notes(events: &[NoteEvent]) -> Vec<Note> {
    let mut notes = Vec::new();
    let mut open: HashMap<usize, Note> = HashMap::new();
    for ev in events {
        match ev {
            NoteEvent::Start(start) => {
                let is_drum = start.instrument == "drums";
                let program = if is_drum {
                    DRUM_PROGRAM
                } else {
                    program_for_instrument(&start.instrument).unwrap_or(0)
                };
                open.insert(
                    start.index,
                    Note {
                        is_drum,
                        program,
                        onset: start.start_time,
                        offset: start.start_time, // patched by the matching End
                        pitch: start.pitch,
                    },
                );
            }
            NoteEvent::End {
                end_time,
                start_index,
            } => {
                if let Some(mut note) = open.remove(start_index) {
                    note.offset = *end_time;
                    notes.push(note);
                }
            }
        }
    }
    validate_notes(&mut notes);
    trim_overlapping_notes(notes)
}

/// Enforce a minimum note duration (`validate_notes(fix=True)`).
fn validate_notes(notes: &mut [Note]) {
    for note in notes.iter_mut() {
        if note.onset > note.offset {
            note.offset = note.offset.max(note.onset + MINIMUM_NOTE_DURATION_SEC);
        } else if !note.is_drum && note.offset - note.onset < MINIMUM_NOTE_DURATION_SEC {
            note.offset = note.onset + MINIMUM_NOTE_DURATION_SEC;
        }
    }
}

/// Truncate overlapping same-(program, pitch, drum) notes at the next onset
/// and drop the ones that end up empty; sorts the result.
fn trim_overlapping_notes(notes: Vec<Note>) -> Vec<Note> {
    if notes.len() <= 1 {
        return notes;
    }
    let mut channels: HashMap<(i32, u8, bool), Vec<Note>> = HashMap::new();
    for note in notes {
        channels
            .entry((note.program, note.pitch, note.is_drum))
            .or_default()
            .push(note);
    }
    let mut trimmed = Vec::new();
    for (_, mut channel_notes) in channels {
        channel_notes.sort_by(|a, b| a.onset.total_cmp(&b.onset));
        for i in 1..channel_notes.len() {
            if channel_notes[i - 1].offset > channel_notes[i].onset {
                channel_notes[i - 1].offset = channel_notes[i].onset;
            }
        }
        trimmed.extend(channel_notes.into_iter().filter(|n| n.onset < n.offset));
    }
    sort_notes(&mut trimmed);
    trimmed
}

#[cfg(test)]
#[path = "../../tests/muscriptor/tokenizer.rs"]
mod tests;
