use super::matching::{Attack, HeadIndex};
use crate::{index::Syntax, ScoreIndex, Token, TokenKind};
use ossia_types::{NoteExpression, PlaybackNoteGroup, SampleInstrument};
use std::collections::{BTreeMap, BTreeSet};

// Keep unbounded text indications local to one short phrase. Native
// hairpins take their endpoints and duration directly from the performer.
const TEXT_QUARTERS: u64 = 4;

#[derive(Default, Clone, Copy)]
struct Marks {
    text: i16,
    hairpin: i16,
    dynamic: bool,
    slur: Option<bool>,
    detached: bool,
}

fn term(word: &Token) -> i16 {
    match word
        .raw
        .trim_matches('"')
        .trim()
        .trim_end_matches('.')
        .to_ascii_lowercase()
        .as_str()
    {
        "cresc" | "crescendo" => 1,
        "dim" | "diminuendo" | "decresc" | "decrescendo" => -1,
        _ => 0,
    }
}

fn suffix(tokens: &[Token]) -> Marks {
    let mut marks = Marks::default();
    let mut skip = 0;
    for (i, token) in tokens.iter().enumerate() {
        if i < skip {
            continue;
        }
        let raw = token.raw.trim_start_matches('-');
        match raw {
            r"\markup" => {
                // Only consume a single literal word, optionally styled and
                // grouped. Further suffixes may include an actual hairpin.
                let mut pos = i + 1;
                let mut braces = 0;
                while let Some(t) = tokens.get(pos) {
                    match t.raw.as_str() {
                        "{" => braces += 1,
                        r"\italic" => (),
                        _ => break,
                    }
                    pos += 1;
                }
                let Some(word) = tokens.get(pos) else {
                    break;
                };
                skip = pos + 1 + braces;
                if !tokens
                    .get(pos + 1..skip)
                    .is_some_and(|tail| tail.iter().all(|t| t.raw == "}"))
                {
                    break;
                }
                marks.text = term(word);
            }
            r"\<" | r"\cresc" => marks.hairpin = 1,
            r"\>" | r"\dim" | r"\decresc" => marks.hairpin = -1,
            "(" => marks.slur = Some(true),
            ")" => marks.slur = Some(false),
            "." | "!" | r"\staccato" | r"\staccatissimo" | r"\portato" => marks.detached = true,
            _ if raw == r"\!"
                || raw
                    .strip_prefix('\\')
                    .is_some_and(crate::pitch::dynamic_command) =>
            {
                marks.dynamic = true
            }
            _ if token.kind == TokenKind::String
                && i > 0
                && matches!(tokens[i - 1].raw.as_str(), "_" | "^" | "-") =>
            {
                marks.text = term(token)
            }
            _ if matches!(
                token.kind,
                TokenKind::Fing
                    | TokenKind::Beam
                    | TokenKind::Tie
                    | TokenKind::Artic
                    | TokenKind::Num
                    | TokenKind::Star
                    | TokenKind::Slash
            ) || raw == r"\noBeam" =>
            {
                continue
            }
            _ => break,
        }
    }
    marks
}

struct Event {
    attacks: Vec<usize>,
    marks: Marks,
    tick: u64,
}

impl Event {
    fn velocity(&self, notes: &[Attack]) -> Option<i16> {
        let value = notes[self.attacks[0]].0.velocity?;
        self.attacks
            .iter()
            .all(|&i| notes[i].0.velocity == Some(value))
            .then_some(i16::from(value) - if self.marks.detached { 4 } else { 0 })
    }
}

// A text direction supplies no MIDI automation. Only shape an otherwise
// steady phrase. Stop at the next written mark and preserve local accents.
fn shape_text(events: &[Event], notes: &mut [Attack], ppqn: u64) -> Option<()> {
    let first = &events[0];
    let direction = first.marks.text;
    let start = first.velocity(notes)?;
    let mut target = (start + direction * 12).clamp(1, 127);
    let mut end = first.tick + TEXT_QUARTERS * ppqn;
    let mut count = 1;
    for event in &events[1..] {
        if event.tick > end {
            break;
        }
        let value = event.velocity(notes)?;
        if event.marks.dynamic || event.marks.text != 0 || event.marks.hairpin != 0 {
            if event.marks.dynamic && (value - start) * direction > 0 {
                target = value;
            }
            end = event.tick;
            break;
        }
        if value != start {
            return None;
        }
        count += 1;
    }
    for event in &events[1..count] {
        let progress = (event.tick - first.tick) as f64 / (end - first.tick) as f64;
        let delta = (f64::from(target - start) * progress).round() as i16;
        for &i in &event.attacks {
            let v = &mut notes[i].0.velocity;
            *v = Some((i16::from((*v)?) + delta).clamp(1, 127) as u8);
        }
    }
    Some(())
}

fn perform(events: &[Event], notes: &mut [Attack], ppqn: u64) {
    let mut slurred = false;
    let mut hairpin = 0;
    let mut text_ramp = 0;
    let mut text_end = 0;
    for (i, pair) in events.windows(2).enumerate() {
        let (event, next) = (&pair[0], &pair[1]);
        let marks = event.marks;
        slurred = marks.slur.unwrap_or(slurred);
        if marks.dynamic || marks.hairpin != 0 {
            hairpin = marks.hairpin;
            text_ramp = 0;
        }
        if marks.text != 0 && hairpin == 0 {
            text_ramp = if shape_text(&events[i..], notes, ppqn).is_some() {
                marks.text
            } else {
                0
            };
            text_end = event.tick + TEXT_QUARTERS * ppqn;
        }
        let ramp = if next.tick <= text_end && text_ramp != 0 {
            text_ramp
        } else {
            hairpin
        };
        let from = event.velocity(notes);
        let to = next.velocity(notes);
        for &a in &event.attacks {
            let note = &notes[a].0;
            if note.instrument.legato_seconds() == 0.
                || marks.detached
                || note.duration_seconds < 0.09
            {
                continue;
            }
            let following = &notes[next.attacks[0]].0;
            if (note.start_seconds + note.duration_seconds - following.start_seconds).abs()
                > super::ONSET_EPSILON_SECONDS
            {
                continue;
            }
            let legato = slurred
                && event.attacks.len() == 1
                && next.attacks.len() == 1
                && note.pitch != following.pitch
                && !next.marks.detached;
            // LilyPond has already placed the attacks on the hairpin. Join
            // their levels without applying the velocity change a second time.
            let end_gain = match (from, to) {
                (Some(v), Some(w)) if v > 0 && (w - v) * ramp > 0 && !next.marks.detached => {
                    (f64::from(w) / f64::from(v)).sqrt().clamp(0.65, 1.45)
                }
                _ => 1.,
            };
            if legato || end_gain != 1. {
                notes[a].0.expression = Some(NoteExpression { legato, end_gain });
            }
        }
    }
}

pub(super) fn apply(
    index: &ScoreIndex,
    heads: &HeadIndex<'_>,
    groups: &[PlaybackNoteGroup],
    notes: &mut [Attack],
    ppqn: u64,
    solo_piano: bool,
) {
    let syntax = Syntax::new(index.source());
    let tokens = &syntax.tokens;
    if syntax.malformed
        || tokens.iter().any(|t| {
            matches!(
                t.raw.as_str(),
                "midiMinimumVolume"
                    | "midiMaximumVolume"
                    | "dynamicAbsoluteVolumeFunction"
                    | "Dynamics"
                    | r"\articulate"
            )
        })
    {
        return;
    }

    // Group anonymous parallel branches by position as well as the named
    // voice. A chord's suffix belongs to every one of its printed heads.
    let mut branches = vec![Vec::new(); tokens.len()];
    let mut suffixes: Vec<_> = (1..=tokens.len()).collect();
    let mut chord = None;
    for (i, t) in tokens.iter().enumerate() {
        match t.kind {
            TokenKind::Seq if t.raw == "<<" => {
                let Some(parts) = syntax.branches(i) else {
                    return;
                };
                for (number, (start, end)) in parts.into_iter().enumerate() {
                    for branch in &mut branches[start..end] {
                        branch.push(number);
                    }
                }
            }
            TokenKind::ChordO => chord = Some(i),
            TokenKind::ChordC => {
                if let Some(start) = chord.take() {
                    suffixes[start..=i].fill(i + 1);
                }
            }
            _ => (),
        }
    }
    let mut voices = BTreeMap::new();
    for visits in heads.values() {
        for (&offset, head) in visits {
            let (note, tick, track, channel) = &notes[head.attack];
            if note.instrument != SampleInstrument::Piano && note.instrument.legato_seconds() == 0.
            {
                continue;
            }
            let (Some(span), Some(staff)) = (head.head.span, head.head.staff_index) else {
                continue;
            };
            if head
                .head
                .note
                .as_ref()
                .is_none_or(|n| n.grace_numerator != 0)
            {
                continue;
            }
            let pos = tokens.partition_point(|t| t.byte_start < span.byte_start);
            if pos == tokens.len() || tokens[pos].byte_start != span.byte_start {
                continue;
            }
            let key = (
                *track,
                *channel,
                note.instrument.catalog_key(),
                staff,
                groups[head.group].voice.as_deref(),
                &branches[pos],
                offset,
            );
            let voice = voices.entry(key).or_insert_with(BTreeMap::new);
            let event = voice.entry(*tick).or_insert_with(|| Event {
                tick: *tick,
                marks: suffix(&tokens[suffixes[pos]..]),
                attacks: vec![],
            });
            event.attacks.push(head.attack);
        }
    }
    let mut endings = BTreeSet::new();
    let mut printed = vec![false; notes.len()];
    for voice in voices.into_values() {
        let events = voice.into_values().collect::<Vec<_>>();
        perform(&events, notes, ppqn);
        if !solo_piano {
            continue;
        }
        let mut decrescendo = false;
        for (i, event) in events.iter().enumerate() {
            let marks = event.marks;
            if !marks.detached {
                for &a in &event.attacks {
                    printed[a] = true;
                }
            }
            if i >= 2 && (marks.slur == Some(false) || decrescendo && marks.dynamic) {
                endings.insert(event.tick);
            }
            if marks.dynamic || marks.hairpin != 0 {
                decrescendo = marks.hairpin < 0;
            }
        }
    }
    if solo_piano && (!endings.is_empty() || notes.iter().any(|n| n.0.piano_balance_gain.is_some()))
    {
        piano_timing(notes, &printed, endings, ppqn);
    }
}

// Rubato borrows a little of the closing note's key-down time. The next
// phrase, barlines and damper releases stay on their original clock.
fn piano_timing(notes: &mut [Attack], printed: &[bool], mut endings: BTreeSet<u64>, ppqn: u64) {
    let Some(last) = notes.last() else { return };
    endings.insert(last.1);
    let mut start = 0;
    while start < notes.len() {
        let tick = notes[start].1;
        let end = start + notes[start..].partition_point(|n| n.1 == tick);
        let chord = &mut notes[start..end];
        if printed[start..end].iter().all(|p| *p)
            && chord.iter().all(|(n, ..)| {
                n.instrument == SampleInstrument::Piano && n.duration_seconds >= 0.16
            })
        {
            let target = *endings.range(tick..).next().unwrap();
            let progress = (1. - (target - tick) as f64 / (2. * ppqn as f64)).max(0.);
            let shortest = chord
                .iter()
                .map(|n| n.0.duration_seconds)
                .fold(f64::INFINITY, f64::min);
            let breath = (shortest * 0.055).min(0.028) * progress.powi(2);
            let top = chord.iter().map(|n| n.0.pitch).max().unwrap();
            let bottom = chord.iter().map(|n| n.0.pitch).min().unwrap();
            // Keep the melodic attack clear. A broad chord's inner voices
            // settle just after its outer pitches without becoming a roll.
            for (n, ..) in chord {
                let spread = if end - start >= 3 && top - bottom >= 12 {
                    if n.piano_balance_gain.is_some() {
                        0.009
                    } else if n.pitch == top {
                        0.
                    } else if n.pitch == bottom {
                        0.004
                    } else {
                        0.007
                    }
                } else {
                    0.
                };
                let delay = breath + spread;
                if delay > 0. {
                    n.piano_delay_seconds = Some(delay);
                }
            }
        }
        start = end;
    }
}
