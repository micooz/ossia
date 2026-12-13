use super::{QuantizedNote, SIXTEENTH};

// Only a single key may be moving. Other keys in the attack must sustain
// through at least two intervals. A short release could be a written rest.
fn moving_key(notes: &[QuantizedNote], attack: &[usize], step: u64) -> Option<usize> {
    let mut moving = None;
    for &i in attack {
        let length = notes[i].end_tick - notes[i].start_tick;
        if length > step * 2 {
            continue;
        }
        if moving.is_some() || !(step..=step + (step / 2).min(SIXTEENTH)).contains(&length) {
            return None;
        }
        moving = Some(i);
    }
    moving
}

pub(super) fn shorten(
    notes: &mut [QuantizedNote],
    attacks: &[&[usize]],
    step: u64,
    previous_end: u64,
) -> usize {
    // The line can land on a held note. Its attack still ends the
    // previous step, but never shorten the resolving note itself.
    let last = if attacks[2].len() == 1 {
        Some(attacks[2][0])
    } else {
        moving_key(notes, attacks[2], step)
    };
    let (Some(a), Some(b), Some(c)) = (
        moving_key(notes, attacks[0], step),
        moving_key(notes, attacks[1], step),
        last,
    ) else {
        return 0;
    };
    if previous_end <= notes[a].start_tick && attacks[0].len() == 1 {
        return 0;
    }
    if attacks
        .get(3)
        .is_some_and(|next| notes[next[0]].start_tick < notes[b].end_tick)
    {
        return 0;
    }
    let mut changed = 0;
    for (i, j) in [(a, b), (b, c)] {
        if notes[i].end_tick > notes[j].start_tick {
            notes[i].end_tick = notes[j].start_tick;
            changed += 1;
        }
    }
    changed
}
