use super::matching::{Attack, HeadIndex};
use crate::{index::Syntax, ScoreIndex, StaffVoices, Token, TokenKind};
use ossia_types::SampleInstrument;
use std::collections::BTreeMap;

// LilyPond's Note_performer uses this velocity in a voice with no dynamics.
// Only consult it after resolving an unmarked voice in a two-staff piano.
const DEFAULT: u8 = 90;

// Verify the default absolute-volume-alist in the locked LilyPond midi-init.ly.
// A local accent or a custom performer may have changed the attack. Never
// spread its velocity to a whole phrase.
fn steady_velocity(command: &str) -> Option<u8> {
    Some(match command {
        "ppppp" => 31,
        "pppp" => 43,
        "ppp" => 53,
        "pp" => 62,
        "p" => 69,
        "mp" => 77,
        "mf" => 86,
        "f" => 95,
        "ff" => 101,
        "fff" => 107,
        "ffff" => 116,
        "fffff" => 120,
        _ => return None,
    })
}

#[derive(Default)]
struct Hand {
    by_source: BTreeMap<usize, Vec<usize>>,
    marks: BTreeMap<u64, (u8, bool)>,
    unmarked_branches: Vec<std::ops::Range<usize>>,
}

fn mark(token: &Token) -> Option<&str> {
    let name = token.raw.trim_start_matches('-').strip_prefix('\\')?;
    (crate::pitch::dynamic_command(name)
        || matches!(name, "<" | ">" | "!" | "cresc" | "dim" | "decresc"))
    .then_some(name)
}

impl Hand {
    fn read(
        &mut self,
        index: &ScoreIndex,
        staff: &StaffVoices,
        syntax: &Syntax,
        notes: &[Attack],
    ) -> Option<()> {
        // Require a single resolved expression per staff. MusicXML can already
        // emit separate dynamic marks (including hidden ones) for each voice.
        let [voice] = staff.voices.as_slice() else {
            return None;
        };
        let [span] = index.voice(voice)?.music_spans() else {
            return None;
        };
        let tokens = &syntax.tokens;
        let start = tokens.partition_point(|t| t.byte_start < span.byte_start);
        let end = tokens.partition_point(|t| t.byte_start < span.byte_end);
        for i in start..end {
            let token = &tokens[i];
            // An anonymous simultaneous branch has its own Dynamic_performer.
            // Never replace an independently marked branch.
            if token.raw == "<<" {
                let mut marked = false;
                for (from, to) in syntax.branches(i)? {
                    if tokens[from..to].iter().any(|t| mark(t).is_some()) {
                        if marked {
                            return None;
                        }
                        marked = true;
                    } else {
                        self.unmarked_branches
                            .push(tokens[from].byte_start..tokens[to - 1].byte_end);
                    }
                }
            }
            let Some(command) = mark(token) else { continue };
            // Read the rendered velocity of the marked note/chord itself.
            // A rest, spacer or an ambiguous head cannot anchor an envelope.
            let owner = tokens[start..i].iter().rev().find(|t| {
                !(matches!(
                    t.kind,
                    TokenKind::Beam
                        | TokenKind::Tie
                        | TokenKind::ChordC
                        | TokenKind::Fing
                        | TokenKind::Artic
                ) || matches!(t.raw.as_str(), "(" | ")")
                    || mark(t).is_some())
            })?;

            let attacks = self.by_source.get(&owner.byte_start)?;
            for &attack in attacks {
                let (note, tick, ..) = &notes[attack];
                let velocity = note.velocity?;
                let ramp = matches!(command, "<" | ">");
                if !ramp && command != "!" && steady_velocity(command) != Some(velocity) {
                    return None;
                }
                if let Some((previous, _)) = self.marks.insert(*tick, (velocity, ramp)) {
                    if previous != velocity {
                        return None;
                    }
                }
            }
        }
        Some(())
    }

    fn velocity(&self, tick: u64) -> Option<u8> {
        let (&start, &(value, ramp)) = self.marks.range(..=tick).next_back()?;
        if !ramp {
            return Some(value);
        }
        let (&end, &(target, _)) = self
            .marks
            .range((std::ops::Bound::Excluded(tick), std::ops::Bound::Unbounded))
            .next()?;
        let progress = (tick - start) as f64 / (end - start) as f64;
        Some((f64::from(value) + (f64::from(target) - f64::from(value)) * progress).round() as u8)
    }
}

fn share(
    index: &ScoreIndex,
    syntax: &Syntax,
    staves: [&StaffVoices; 2],
    hands: &mut [Hand],
    notes: &mut [Attack],
) -> Option<()> {
    let [a, b] = staves;
    let (before, after) = hands.split_at_mut(b.staff_index);
    let first = &mut before[a.staff_index];
    let second = &mut after[0];
    first.read(index, a, syntax, notes)?;
    second.read(index, b, syntax, notes)?;
    let (marked, plain) = match (first.marks.is_empty(), second.marks.is_empty()) {
        (true, false) => (second, first),
        (false, true) => (first, second),
        (true, true) if notes.iter().all(|n| n.0.velocity == Some(DEFAULT)) => (first, second),
        _ => return None,
    };
    let first_attack = marked.by_source.values().flatten().next()?;
    let part = &notes[*first_attack].0.part_id;
    for hand in [&marked, &plain] {
        let mut performer = None;
        for &i in hand.by_source.values().flatten() {
            let (note, _, track, channel) = &notes[i];
            if note.instrument != SampleInstrument::Piano
                || &note.part_id != part
                || performer
                    .replace((track, channel))
                    .is_some_and(|prev| prev != (track, channel))
            {
                return None;
            }
        }
        performer?;
    }
    if marked.marks.is_empty() {
        return Some(());
    }
    // Preserve performed MIDI. LilyPond adds four for staccato notes;
    // keep such articulation increments only when confirmed in the source.
    let mut updates = BTreeMap::new();
    for (&byte, attacks) in &plain.by_source {
        for &i in attacks {
            let offset = notes[i].0.velocity?.checked_sub(DEFAULT)?;
            if offset != 0 {
                let pos = syntax.tokens.partition_point(|t| t.byte_start <= byte);
                let tail = &syntax.tokens[pos..];
                let skip = tail
                    .iter()
                    .take_while(|token| {
                        token.kind == TokenKind::Beam
                            || matches!(token.raw.as_str(), r"\noBeam" | "(" | ")")
                    })
                    .count();

                if offset != 4 || crate::index::staccato_suffix(tail, skip).is_none() {
                    return None;
                }
            }
            if let Some(value) = marked.velocity(notes[i].1) {
                updates.insert(i, (value + offset).min(127));
            }
        }
    }
    for branch in &marked.unmarked_branches {
        for &i in marked.by_source.range(branch.clone()).flat_map(|(_, v)| v) {
            if notes[i].0.velocity == Some(DEFAULT) {
                if let Some(value) = marked.velocity(notes[i].1) {
                    updates.insert(i, value);
                }
            }
        }
    }
    for (i, value) in updates {
        notes[i].0.velocity = Some(value);
    }
    Some(())
}

pub(super) fn apply(
    index: &ScoreIndex,
    heads: &HeadIndex<'_>,
    notes: &mut [Attack],
    balance_times: &[super::MeasureTime],
) {
    let syntax = Syntax::new(index.source());
    if syntax.malformed
        || syntax.tokens.iter().any(|t| {
            matches!(
                t.raw.as_str(),
                "midiMinimumVolume"
                    | "midiMaximumVolume"
                    | "dynamicAbsoluteVolumeFunction"
                    | "Dynamics"
                    | r"\change"
            )
        })
    {
        return;
    }
    let mut hands: Vec<_> = index.staves.iter().map(|_| Hand::default()).collect();
    for head in heads.values().flat_map(|visits| visits.values()) {
        if let (Some(staff), Some(span)) = (head.head.staff_index, head.head.span.as_ref()) {
            if let Some(hand) = hands.get_mut(staff) {
                hand.by_source
                    .entry(span.byte_start)
                    .or_default()
                    .push(head.attack);
            }
        }
    }
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for staff in &index.staves {
        if let Some(group) = staff.piano_group {
            groups.entry(group).or_default().push(staff)
        }
    }
    for staves in groups.values() {
        if let &[a, b] = staves.as_slice() {
            if share(index, &syntax, [a, b], &mut hands, notes).is_some()
                && !balance_times.is_empty()
            {
                let parts = [a, b].map(|staff| {
                    hands[staff.staff_index]
                        .by_source
                        .values()
                        .flatten()
                        .copied()
                        .collect()
                });
                super::balance::apply(parts, balance_times, notes);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/playback/dynamics.rs"]
mod tests;
