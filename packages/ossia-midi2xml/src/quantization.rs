//! Mapping performance-time notes onto a detected notation grid.

mod drums;
pub use drums::quantize_drums;
mod legato;
mod local;
mod playback;
pub use playback::InferredPlayback;
mod triplets;
mod voices;

use ossia_types::AppError;

const SIXTEENTH: u64 = 120;

/// Monotonically increasing audio and score positions at detected pulses.
#[derive(Debug, Clone)]
pub struct NotationGrid {
    seconds: Vec<f64>,
    quarters: Vec<f64>,
}

impl NotationGrid {
    /// Tempo changes implied by consecutive grid positions, at 480 ticks per quarter.
    pub fn tempos(&self) -> Vec<(u64, f64)> {
        let mut result: Vec<(u64, f64)> = Vec::new();
        for index in 0..self.seconds.len() - 1 {
            let tick = (self.quarters[index].max(0.0) * 480.0).round() as u64;
            let bpm = 60.0 * (self.quarters[index + 1] - self.quarters[index])
                / (self.seconds[index + 1] - self.seconds[index]);
            if let Some(last) = result.last_mut().filter(|last| last.0 == tick) {
                last.1 = bpm;
            } else if result
                .last()
                .is_none_or(|last| (last.1 - bpm).abs() > 0.0001)
            {
                result.push((tick, bpm));
            }
        }
        if result[0].0 != 0 {
            result.insert(0, (0, result[0].1));
        }
        result
    }
    /// Create a grid from matching times in seconds and quarter-note positions.
    pub fn new(seconds: Vec<f64>, quarters: Vec<f64>) -> Result<Self, AppError> {
        if seconds.len() < 2
            || seconds.len() != quarters.len()
            || seconds
                .iter()
                .chain(&quarters)
                .any(|value| !value.is_finite())
            || seconds.windows(2).any(|pair| pair[0] >= pair[1])
            || quarters.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err(AppError::invalid(
                "notation grid must have increasing finite positions",
            ));
        }
        Ok(Self { seconds, quarters })
    }

    /// Map a performance time to a score position, extrapolating at the ends.
    pub fn position(&self, seconds: f64) -> Result<f64, AppError> {
        if !seconds.is_finite() {
            return Err(AppError::invalid("performance time must be finite"));
        }
        let right = self.seconds.partition_point(|value| *value < seconds);
        let left = right.saturating_sub(1).min(self.seconds.len() - 2);
        Ok(self.quarters[left]
            + (seconds - self.seconds[left]) * (self.quarters[left + 1] - self.quarters[left])
                / (self.seconds[left + 1] - self.seconds[left]))
    }

    /// Shift score position zero to the supplied performance time without changing tempo.
    pub fn anchored_at(&self, seconds: f64) -> Result<Self, AppError> {
        if seconds < 0.0 {
            return Err(AppError::invalid("score start time must be non-negative"));
        }
        let offset = self.position(seconds)?;
        Self::new(
            self.seconds.clone(),
            self.quarters.iter().map(|q| q - offset).collect(),
        )
    }
}

/// One note with performance time in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PerformanceNote {
    pub pitch: u8,
    pub velocity: u8,
    pub start_seconds: f64,
    pub end_seconds: f64,
}

/// One quantized note, expressed in ticks at 480 ticks per quarter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuantizedNote {
    /// Inferred piano staff (zero-based), overridden by an explicit hand track.
    pub piano_staff: Option<u8>,
    /// A detached attack, rendered once on the chord.
    pub staccato: bool,
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub end_tick: u64,
}

impl QuantizedNote {
    /// Resolve a piano staff, using middle C for notes without an inferred assignment.
    pub fn staff_index(&self) -> u8 {
        self.piano_staff.unwrap_or(u8::from(self.pitch < 60))
    }
}

/// Quantized notes and the number of attacks affected by grid collisions or clamping.
#[derive(Debug)]
pub struct QuantizedNotes {
    pub notes: Vec<QuantizedNote>,
    pub collisions: usize,
    pub clamped_onsets: usize,
    /// Same-pitch notes shortened by a later attack.
    pub truncated: usize,
}

/// Infer written melody durations across short articulation gaps.
///
/// Leaves overlapping neighborhoods untouched and returns the number of inferred ends.
pub fn simplify_melody_gaps(notes: &mut [QuantizedNote]) -> usize {
    notes.sort_by_key(|note| note.start_tick);
    let mut inferred = 0;
    let mut previous_end = 0;
    for index in 0..notes.len().saturating_sub(1) {
        if index > 0 {
            previous_end = previous_end.max(notes[index - 1].end_tick);
        }
        if previous_end > notes[index].start_tick
            || notes[index].end_tick > notes[index + 1].start_tick
            || (index + 2 < notes.len() && notes[index + 1].end_tick > notes[index + 2].start_tick)
        {
            continue;
        }
        let next = notes[index + 1].start_tick;
        let note = &mut notes[index];
        let gap = next - note.end_tick;
        let duration = note.end_tick - note.start_tick;
        if gap > 0 && gap <= 240 && duration >= gap {
            note.end_tick = next;
            inferred += 1;
        }
    }
    inferred
}

#[derive(Clone, Copy)]
struct DryPress {
    quantized: u64,
    physical: f64,
}

impl DryPress {
    fn short_sixteenth(self) -> bool {
        self.quantized == SIXTEENTH && self.physical <= (SIXTEENTH / 2) as f64
    }
}

// A named hand stays on one staff even when it crosses middle C.
fn simplify_piano_runs(
    notes: &mut [QuantizedNote],
    single_hand: bool,
    presses: &[Option<DryPress>],
) -> usize {
    let mut staves = [Vec::new(), Vec::new()];
    for (index, note) in notes.iter().enumerate() {
        staves[if single_hand {
            0
        } else {
            usize::from(note.staff_index())
        }]
        .push(index);
    }
    for staff in &mut staves {
        staff.sort_unstable_by_key(|&i| (notes[i].start_tick, notes[i].pitch));
    }
    let mut inferred = 0;
    for (staff, other) in [(&staves[0], &staves[1]), (&staves[1], &staves[0])] {
        let attacks: Vec<_> = staff
            .chunk_by(|&a, &b| notes[a].start_tick == notes[b].start_tick)
            .collect();
        let mut previous_end = 0;
        for (i, window) in attacks.windows(3).enumerate() {
            let (first, second, third) = (window[0], window[1], window[2]);
            if i > 0 {
                for &index in attacks[i - 1] {
                    previous_end = previous_end.max(notes[index].end_tick);
                }
            }
            let [a, b, c] = [first, second, third].map(|attack| notes[attack[0]]);
            let step = b.start_tick - a.start_tick;
            // Require two equal binary subdivisions before considering release changes.
            if !matches!(step, SIXTEENTH | 240 | 480)
                || !a.start_tick.is_multiple_of(step)
                || c.start_tick - b.start_tick != step
            {
                continue;
            }
            if previous_end > a.start_tick || !parallel_attacks(notes, [first, second, third]) {
                inferred += legato::shorten(notes, &attacks[i..], step, previous_end);
                continue;
            }
            if attacks
                .get(i + 3)
                .is_some_and(|next| notes[next[0]].start_tick < b.end_tick)
            {
                continue;
            }
            // A line crossing middle C can look like two runs with gaps.
            // Preserve both handoffs if the other staff fills the gaps and
            // has no simultaneous attack at the middle of this run.
            let other_attacks_at = |tick| {
                other
                    .binary_search_by_key(&tick, |&j| notes[j].start_tick)
                    .is_ok()
            };
            if a.end_tick == a.start_tick + step / 2
                && b.end_tick == b.start_tick + step / 2
                && other_attacks_at(a.end_tick)
                && other_attacks_at(b.end_tick)
                && !other_attacks_at(b.start_tick)
            {
                continue;
            }
            let limit = (step / 2).min(SIXTEENTH);
            if a.end_tick.abs_diff(b.start_tick) > limit
                || b.end_tick.abs_diff(c.start_tick) > limit
            {
                continue;
            }
            let detached = !presses.is_empty()
                && a.pitch.abs_diff(b.pitch) <= 2
                && [first, second]
                    .iter()
                    .all(|attack| detached_foreground(notes, presses, attack, other, step));
            for (attack, end) in [(first, b.start_tick), (second, c.start_tick)] {
                for &index in attack {
                    let note = &mut notes[index];
                    // On finer grids, preserve a short release unless a
                    // staccato mark accounts for the gap in playback.
                    note.staccato |= detached;
                    if (detached || note.end_tick - note.start_tick >= SIXTEENTH)
                        && note.end_tick != end
                    {
                        note.end_tick = end;
                        inferred += 1;
                    }
                }
            }
        }
        if !presses.is_empty() {
            inferred += preserve_short_releases(notes, &attacks, presses);
        }
    }
    inferred
}

// A sixteenth grid forces even a very short press to fill a sixteenth.
// Recover the half-length release only for consecutive dry attacks, after
// giving written staccato priority. Require agreement across the whole chord.
fn preserve_short_releases(
    notes: &mut [QuantizedNote],
    attacks: &[&[usize]],
    presses: &[Option<DryPress>],
) -> usize {
    let mut changed = 0;
    for pair in attacks.windows(2) {
        let start = notes[pair[0][0]].start_tick;
        if !start.is_multiple_of(SIXTEENTH)
            || notes[pair[1][0]].start_tick - start != SIXTEENTH
            || !pair
                .iter()
                .flat_map(|group| group.iter())
                .all(|&i| presses[i].is_some_and(DryPress::short_sixteenth))
        {
            continue;
        }
        for &i in pair.iter().flat_map(|group| group.iter()) {
            let note = &mut notes[i];
            if !note.staccato && note.end_tick - note.start_tick == SIXTEENTH {
                note.end_tick -= SIXTEENTH / 2;
                changed += 1;
            }
        }
    }
    changed
}

// Single notes can move freely. Chords must repeat or move by step as
// a unit, without independent releases or a change of voicing.
fn parallel_attacks(notes: &[QuantizedNote], attacks: [&[usize]; 3]) -> bool {
    if attacks.iter().all(|a| a.len() == 1) {
        return true;
    }
    for attack in attacks {
        if attack.len() != attacks[0].len()
            || attack
                .iter()
                .any(|&i| notes[i].end_tick != notes[attack[0]].end_tick)
        {
            return false;
        }
    }
    attacks.windows(2).all(|pair| {
        let (left, right) = (pair[0], pair[1]);
        let shift = |i: usize, j: usize| i16::from(notes[j].pitch) - i16::from(notes[i].pitch);
        let interval = shift(left[0], right[0]);
        interval.abs() <= 2
            && left
                .iter()
                .zip(right)
                .all(|(&i, &j)| shift(i, j) == interval)
    })
}

/// Quantize a piano channel on locally subdivided inferred beats and count adjusted releases.
/// An explicit hand uses staff 0 (upper) or 1 (lower) throughout.
/// Pedal events must be in time order and belong to this channel. The score's
/// bar-aligned time signatures and pickup constrain complete triplet groups.
pub fn quantize_piano_performance(
    grid: &NotationGrid,
    notes: &[PerformanceNote],
    pedal: &[crate::PerformancePedal],
    hand_staff: Option<u8>,
    signatures: &[crate::TimeSignature],
    pickup_ticks: u64,
) -> Result<(QuantizedNotes, usize), AppError> {
    let input = ordered_notes(notes)?;
    let single_hand = hand_staff.is_some();
    let paths = voices::assign(grid, &input, hand_staff)?;
    let steps = local::subdivisions(grid, &input, &paths.staves)?;
    let mut result = quantize_on_grid(grid, &input, Some(&paths.staves), |q| {
        steps.get(&(q as u64)).copied().unwrap_or(SIXTEENTH)
    })?;
    // A collision breaks the mapping to physical releases. Separate hand
    // channels lack simultaneous accompaniment for a velocity comparison.
    let mut presses = Vec::new();
    if !single_hand && result.collisions == 0 {
        for (raw, note) in input.iter().zip(&result.notes) {
            let length = note.end_tick - note.start_tick;
            let gate = grid.position(raw.end_seconds)? - grid.position(raw.start_seconds)?;
            let before = pedal.partition_point(|e| e.seconds <= raw.start_seconds);
            let sustained = (before > 0 && pedal[before - 1].value >= 64)
                || pedal[before..]
                    .iter()
                    .take_while(|e| e.seconds <= raw.end_seconds)
                    .any(|e| e.value >= 64);
            presses.push((!sustained).then_some(DryPress {
                quantized: length,
                physical: gate * 480.0,
            }));
        }
    }
    let mut changed = simplify_piano_runs(&mut result.notes, single_hand, &presses);
    if result.collisions == 0 {
        changed += paths.shorten(&mut result.notes);
        changed += triplets::infer(grid, &input, &mut result.notes, signatures, pickup_ticks)?;
    }
    Ok((result, changed))
}

// Ordinary accompaniment can also have short gates. Look for an emphasized
// line over a simultaneous, quieter attack with no intervening subdivisions.
fn detached_foreground(
    notes: &[QuantizedNote],
    presses: &[Option<DryPress>],
    attack: &[usize],
    other: &[usize],
    step: u64,
) -> bool {
    const VELOCITY_MARGIN: u8 = 12;
    let start = notes[attack[0]].start_tick;
    let left = other.partition_point(|&i| notes[i].start_tick < start);
    let right = other.partition_point(|&i| notes[i].start_tick < start + step);
    let backing = &other[left..right];
    if backing.is_empty() || notes[backing[backing.len() - 1]].start_tick != start {
        return false;
    }
    let loudest = backing.iter().map(|&i| notes[i].velocity).max().unwrap();
    attack.iter().all(|&i| {
        presses[i].is_some_and(|press| {
            (press.quantized == step / 2 && press.physical <= (step / 2) as f64)
                || (step == SIXTEENTH && press.short_sixteenth())
        }) && notes[i].velocity.saturating_sub(loudest) >= VELOCITY_MARGIN
    })
}

/// Quantize notes, refining the grid when it preserves more equal-pitch attacks.
pub fn quantize_notes(
    grid: &NotationGrid,
    notes: &[PerformanceNote],
) -> Result<QuantizedNotes, AppError> {
    quantize_ordered(grid, &ordered_notes(notes)?)
}

fn ordered_notes(notes: &[PerformanceNote]) -> Result<Vec<PerformanceNote>, AppError> {
    let mut input = notes.to_vec();
    if input.iter().any(|note| {
        note.pitch > 127
            || note.velocity == 0
            || note.velocity > 127
            || !note.start_seconds.is_finite()
            || !note.end_seconds.is_finite()
            || note.start_seconds < 0.0
            || note.end_seconds <= note.start_seconds
    }) {
        return Err(AppError::invalid("invalid performance note"));
    }
    input.sort_by(|a, b| {
        a.pitch
            .cmp(&b.pitch)
            .then_with(|| a.start_seconds.total_cmp(&b.start_seconds))
    });
    Ok(input)
}

fn quantize_ordered(
    grid: &NotationGrid,
    notes: &[PerformanceNote],
) -> Result<QuantizedNotes, AppError> {
    let mut best = quantize_on_grid(grid, notes, None, |_| SIXTEENTH)?;
    for step in [60, 30, 15] {
        if best.collisions == 0 {
            break;
        }
        let finer = quantize_on_grid(grid, notes, None, |_| step)?;
        if finer.collisions < best.collisions {
            best = finer;
        }
    }
    Ok(best)
}

fn quantize_on_grid(
    grid: &NotationGrid,
    notes: &[PerformanceNote],
    staves: Option<&[u8]>,
    subdivision: impl Fn(f64) -> u64,
) -> Result<QuantizedNotes, AppError> {
    let mut mapped = Vec::with_capacity(notes.len());
    let mut clamped_onsets = 0;
    for note in notes {
        let start = grid.position(note.start_seconds)?;
        let step = subdivision(start);
        let units = 480.0 / step as f64;
        let position = (start * units).round_ties_even();
        let end = (grid.position(note.end_seconds)? * units).round_ties_even();
        if position > (u64::MAX / step) as f64 || end > (u64::MAX / step) as f64 {
            return Err(AppError::invalid("quantized note time is too large"));
        }
        clamped_onsets += usize::from(position < 0.0);
        let start_tick = (position.max(0.0) as u64)
            .checked_mul(step)
            .ok_or_else(|| AppError::invalid("quantized note time is too large"))?;
        let end_tick = (end.max(0.0) as u64)
            .checked_mul(step)
            .ok_or_else(|| AppError::invalid("quantized note time is too large"))?
            .max(
                start_tick
                    .checked_add(step)
                    .ok_or_else(|| AppError::invalid("quantized note time is too large"))?,
            );
        mapped.push(QuantizedNote {
            piano_staff: staves.map(|s| s[mapped.len()]),
            staccato: false,
            pitch: note.pitch,
            velocity: note.velocity,
            start_tick,
            end_tick,
        });
    }
    let mut result = Vec::with_capacity(notes.len());
    let mut collisions = 0;
    let mut truncated = 0;
    for (index, mut note) in mapped.iter().copied().enumerate() {
        if let Some(next) = mapped.get(index + 1).filter(|n| n.pitch == note.pitch) {
            truncated +=
                usize::from(note.end_tick > next.start_tick && note.start_tick < next.start_tick);
            note.end_tick = note.end_tick.min(next.start_tick);
        }
        if note.end_tick <= note.start_tick {
            collisions += 1;
        } else {
            result.push(note);
        }
    }
    Ok(QuantizedNotes {
        notes: result,
        collisions,
        clamped_onsets,
        truncated,
    })
}

#[cfg(test)]
#[path = "../tests/quantization.rs"]
mod tests;
