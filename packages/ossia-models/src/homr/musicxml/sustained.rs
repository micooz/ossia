//! Keep the moving line together when a sustained voice has been reused.
use super::{is_tuplet_symbol, Chord, Frac, Symbol, EMPTY, NONOTE};

/// The first attack has a bar-long note and a second, moving voice.
/// A later chord tone tagged with the sustained position would make
/// GroupClock wait until the next bar. Reassign it only when every attack
/// already has a matching note in the moving voice and they fill the bar.
pub(super) fn reunite_chords(groups: &mut [Chord], length: Frac) {
    let Some((first, rest)) = groups.split_first_mut() else {
        return;
    };
    let Some(held) = first
        .symbols
        .iter()
        .find(|s| s.duration().fraction == length)
    else {
        return;
    };
    let Some(moving) = first.symbols.iter().find(|s| s.position != held.position) else {
        return;
    };
    if !matches!(
        (held.position.as_str(), moving.position.as_str()),
        ("upper", "upper2") | ("upper2", "upper") | ("lower", "lower2") | ("lower2", "lower")
    ) {
        return;
    }
    let plain = |s: &Symbol| {
        s.rhythm.starts_with("note_")
            && s.pitch != EMPTY
            && s.pitch != NONOTE
            && !is_tuplet_symbol(s)
            && s.duration().fraction > Frac::ZERO
            && (s.position == held.position || s.position == moving.position)
    };
    let mut total = moving.duration().fraction;
    if total >= length
        || first.symbols.iter().any(|s| {
            let expected = if s.position == held.position {
                length
            } else {
                total
            };
            !plain(s) || s.duration().fraction != expected
        })
    {
        return;
    }
    let Some(end) = rest.iter().position(Chord::is_barline) else {
        return;
    };
    let rest = &mut rest[..end];
    for group in rest.iter() {
        let Some(anchor) = group.symbols.iter().find(|s| s.position == moving.position) else {
            return;
        };
        let duration = anchor.duration().fraction;
        // The same pitch in two positions can be an intentional unison.
        let mut pitches = std::collections::BTreeSet::new();
        if group
            .symbols
            .iter()
            .any(|s| !plain(s) || s.duration().fraction != duration || !pitches.insert(&s.pitch))
        {
            return;
        }
        total = total + duration;
    }
    if total == length {
        for group in rest {
            for tone in &mut group.symbols {
                tone.position.clone_from(&moving.position);
            }
        }
    }
}
