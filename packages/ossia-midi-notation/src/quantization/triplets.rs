//! Resolve complete 3:2 groups from the original performance clock.

mod rhythm;

use super::{NotationGrid, PerformanceNote, QuantizedNote, SIXTEENTH};
use crate::TimeSignature;
use ossia_types::AppError;

pub(super) fn infer(
    grid: &NotationGrid,
    input: &[PerformanceNote],
    notes: &mut [QuantizedNote],
    signatures: &[TimeSignature],
    pickup: u64,
) -> Result<usize, AppError> {
    let mut staves = [Vec::new(), Vec::new()];
    for (index, note) in input.iter().enumerate() {
        let staff = usize::from(notes[index].staff_index());
        staves[staff].push(Key {
            index,
            quantized: notes[index].start_tick,
            end: notes[index].end_tick,
            pitch: note.pitch,
            onset: grid.position(note.start_seconds)? * 480.0,
            release: grid.position(note.end_seconds)? * 480.0,
        });
    }
    for staff in &mut staves {
        staff.sort_by(|a, b| a.onset.total_cmp(&b.onset));
    }
    // Decide both hands before changing either. Moving just one hand can
    // turn a simultaneous chord into an unintended arpeggio.
    let groups = [0, 1].map(|i| find_groups(&staves[i], &staves[1 - i], notes, signatures, pickup));
    let mut changed = 0;
    for (staff, other) in [(0, 1), (1, 0)] {
        for group in &groups[staff] {
            let paired = groups[other]
                .binary_search_by_key(&group.start, |g| g.start)
                .is_ok_and(|i| groups[other][i].step == group.step);
            if !paired && group.needs_partner {
                continue;
            }
            for key in group.moving() {
                let note = &mut notes[key.index];
                note.start_tick = group.tick(key);
                let end = note.start_tick + group.step;
                changed += usize::from(note.end_tick != end);
                note.end_tick = end;
            }
        }
    }
    Ok(changed)
}

struct Group<'a> {
    keys: &'a [Key],
    start: u64,
    step: u64,
    needs_partner: bool,
}

impl Group<'_> {
    fn moving(&self) -> impl Iterator<Item = &Key> {
        self.keys
            .iter()
            .filter(|k| !k.sustains(self.start, self.step))
    }

    fn tick(&self, key: &Key) -> u64 {
        let slot = ((key.onset - self.start as f64) / self.step as f64).round() as u64;
        self.start + slot * self.step
    }

    fn splits_chord(&self, other: &[Key]) -> bool {
        let tolerance = self.step as f64 / 8.0;
        self.moving().any(|key| {
            let first = other.partition_point(|k| k.onset < key.onset - tolerance);
            other[first..]
                .iter()
                .take_while(|k| k.onset <= key.onset + tolerance)
                .any(|k| k.quantized != self.tick(key))
        })
    }
}

fn find_groups<'a>(
    mut keys: &'a [Key],
    other: &[Key],
    notes: &[QuantizedNote],
    signatures: &[TimeSignature],
    pickup: u64,
) -> Vec<Group<'a>> {
    let all = keys;
    let mut groups = Vec::new();
    // A long pedal tone must not mask a shorter overlap on another key.
    let mut releases = [0; 128];
    let mut previous_start = None;
    let mut previous_group: Option<(u64, u64, rhythm::Candidate)> = None;
    while let Some(first) = keys.first() {
        let mut consumed = 1;
        let mut accepted = None;
        let mut fixed_end = None;
        let start = (first.onset / SIXTEENTH as f64).round().max(0.0) as u64;
        let Some(start) = start.checked_mul(SIXTEENTH) else {
            break;
        };
        // Never peel a triplet out of a partly consumed attack. Only
        // an earlier voice can sustain across the whole figure.
        if previous_start.is_none_or(|tick| tick < start) {
            for step in [160, 80, 40] {
                let Some(end) = start.checked_add(3 * step) else {
                    continue;
                };
                if !fits_bar(start, end, signatures, pickup) {
                    continue;
                }
                let Some(current) = rhythm::candidate(keys, start, step) else {
                    continue;
                };
                let count = current.count;
                if count == 3 && rhythm::free_alternation(all, all.len() - keys.len(), step) {
                    continue;
                }
                let supported = previous_group.as_ref().is_some_and(|(tick, unit, prev)| {
                    *tick == start && *unit == step && prev.supports(&current)
                }) || end.checked_add(3 * step).is_some_and(|next| {
                    fits_bar(end, next, signatures, pickup)
                        && rhythm::candidate(&keys[count..], end, step)
                            .is_some_and(|following| current.supports(&following))
                });
                if !current.clear && !supported {
                    continue;
                }
                let (members, rest) = keys.split_at(count);
                if releases.iter().any(|&tick| start < tick && tick < end)
                    || rest.first().is_some_and(|key| key.quantized < end)
                    || members.iter().any(|key| notes[key.index].staccato)
                {
                    continue;
                }
                let mut group = Group {
                    keys: members,
                    start,
                    step,
                    needs_partner: false,
                };
                group.needs_partner = group.splits_chord(other);
                // When another staff could veto the group, keep the
                // original release guard. Otherwise a legato overlap
                // already removed here cannot block the next group.
                if !group.needs_partner {
                    fixed_end = Some((end, step));
                }
                groups.push(group);
                consumed = count;
                accepted = Some((end, step, current));
                break;
            }
        }
        previous_group = accepted;
        for key in &keys[..consumed] {
            previous_start = Some(key.quantized);
            releases[usize::from(key.pitch)] = match fixed_end {
                Some((end, step)) if !key.sustains(start, step) => end,
                _ => key.end,
            };
        }
        keys = &keys[consumed..];
    }
    groups
}

struct Key {
    index: usize,
    quantized: u64,
    end: u64,
    pitch: u8,
    onset: f64,
    release: f64,
}

impl Key {
    // Keep a simultaneous long note in its own voice. Both clocks must
    // place the release beyond the moving figure.
    fn sustains(&self, start: u64, step: u64) -> bool {
        self.quantized == start
            && self.end - start >= 3 * step
            && self.release - self.onset >= (3 * step) as f64
    }
}

fn fits_bar(start: u64, end: u64, signatures: &[TimeSignature], pickup: u64) -> bool {
    let index = signatures.partition_point(|s| s.tick <= start);
    if index == 0 || signatures.get(index).is_some_and(|s| s.tick < end) {
        return false;
    }
    let meter = signatures[index - 1];
    if meter.denominator == 0 || meter.numerator == 0 {
        return false;
    }
    let bar = 1920 * u64::from(meter.numerator) / u64::from(meter.denominator);
    let span = end - start;
    if start < pickup {
        return end <= pickup && (pickup - start).is_multiple_of(span);
    }
    let phase = (start - meter.tick.max(pickup)) % bar;
    phase.is_multiple_of(span) && phase + span <= bar
}
