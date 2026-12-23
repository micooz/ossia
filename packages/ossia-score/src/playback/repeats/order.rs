use crate::{index::Syntax, Mode, ScoreIndex, TokenKind};
use ossia_types::PlaybackRepeatPass;
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Visit {
    pub bar: usize,
    pub passes: Vec<PlaybackRepeatPass>,
}

/// Compare the MIDI bar count with the printed or performed sequence.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum MidiOrder {
    Folded,
    Unfolded,
}

pub(super) fn parse(
    index: &ScoreIndex,
    count: usize,
    midi_order: MidiOrder,
    onsets: Option<&HashMap<usize, usize>>,
) -> Option<Vec<Visit>> {
    if !index.source().contains("\\repeat") {
        return None;
    }
    let syntax = Syntax::new(index.source());
    if syntax.malformed {
        return None;
    }
    let mut result = None;
    let voices = index
        .voices
        .iter()
        .flat_map(|voice| voice.music_spans())
        .map(|span| {
            let from = syntax
                .tokens
                .partition_point(|t| t.byte_start < span.byte_start);
            let to = syntax
                .tokens
                .partition_point(|t| t.byte_start < span.byte_end);
            (from, to, false)
        });
    // A score can repeat a sequence of named music expressions directly in
    // the staff. Only accept references verified by the engraved voice order.
    let scores = syntax.tokens.iter().enumerate().filter_map(|(i, token)| {
        if token.command() != Some("score") || index.rendered_measure_sequence().is_empty() {
            return None;
        }
        let (from, to) = syntax.expression(i + 1, syntax.tokens.len())?;
        Some((from, to, true))
    });
    for (from, to, named) in voices.chain(scores) {
        if !syntax.tokens[from..to]
            .iter()
            .any(|t| t.command() == Some("repeat"))
        {
            continue;
        }
        let mut parser = Parser {
            syntax: &syntax,
            named: named.then_some(index),
            // Folded MIDI does not bound the output size. Reject excessive
            // nested expansion before allocating a performance timeline.
            count: if midi_order == MidiOrder::Folded {
                count.saturating_mul(64).min(65_536)
            } else {
                count
            },
            onsets,
            printed: 0,
            sections: None,
        };
        if named
            && !syntax.tokens[from..to].iter().any(|token| {
                token
                    .command()
                    .is_some_and(|name| index.voice(name).is_some())
            })
        {
            continue;
        }
        let bars = parser.sequence(from, to, 0)?;
        let expected = if midi_order == MidiOrder::Folded {
            parser.printed
        } else {
            bars.len()
        };
        if expected != count
            || parser.printed >= bars.len()
            || result.as_ref().is_some_and(|other| other != &bars)
        {
            return None;
        }
        result = Some(bars);
    }
    result
}

/// Parse a standalone volta using the same pass and ending rules as measured playback.
pub(super) fn sections(
    syntax: &Syntax,
    at: usize,
) -> Option<(Vec<std::ops::Range<usize>>, Vec<Visit>)> {
    let mut parser = Parser {
        syntax,
        named: None,
        onsets: None,
        count: 65_536,
        printed: 0,
        sections: Some(Vec::new()),
    };
    let mut order = Vec::new();
    parser.repeat(at, syntax.tokens.len(), 0, &mut order)?;
    Some((parser.sections?, order))
}

struct Parser<'a> {
    syntax: &'a Syntax,
    named: Option<&'a ScoreIndex>,
    onsets: Option<&'a HashMap<usize, usize>>,
    count: usize,
    printed: usize,
    sections: Option<Vec<std::ops::Range<usize>>>,
}

impl Parser<'_> {
    fn bar(&mut self, bars: &mut Vec<Visit>) -> Option<()> {
        if self.printed >= self.count {
            return None;
        }
        bars.push(Visit {
            bar: self.printed,
            passes: Vec::new(),
        });
        self.printed += 1;
        Some(())
    }

    fn reference(&mut self, name: &str) -> Option<Vec<Visit>> {
        let index = self.named?;
        let count =
            usize::try_from(index.voice(name)?.indexed_measures().last()?.measure_end).ok()?;
        let sequence = index.rendered_measure_sequence();
        let mut bars = Vec::new();
        for local in 1..=count {
            let [m] = sequence.get(self.printed)?.measures.as_slice() else {
                return None;
            };
            if m.voice != name || m.measure as usize != local {
                return None;
            }
            self.bar(&mut bars)?;
        }
        Some(bars)
    }

    fn endings(
        &mut self,
        at: usize,
        end: usize,
        count: usize,
        depth: usize,
    ) -> Option<(usize, Vec<Vec<Visit>>)> {
        let t = &self.syntax.tokens;
        let mut endings = Vec::new();
        let mut j = at + 1;
        if t.get(j)?.raw != "{" {
            return None;
        }
        let limit = self.syntax.close[j].filter(|&c| c < end)?;
        j += 1;
        while j < limit {
            let mut rounds = Vec::new();
            if t[j].command() == Some("volta") {
                j += 1;
                while j < limit && t[j].raw != "{" {
                    if t[j].raw != "," {
                        rounds.push(t[j].raw.parse::<usize>().ok()?);
                    }
                    j += 1;
                }
                if rounds.is_empty() {
                    return None;
                }
            }
            if let Some(name) = t.get(j)?.command() {
                endings.push((rounds, self.reference(name)?));
                j += 1;
                continue;
            }
            if j >= limit || t[j].raw != "{" {
                return None;
            }
            let last = self.syntax.close[j]?;
            endings.push((rounds, self.sequence(j + 1, last, depth + 1)?));
            j = last + 1;
        }
        if endings.is_empty() || endings.len() > count {
            return None;
        }

        // With unnamed alternatives LilyPond uses the first ending for extra passes.
        let mut visits = vec![None; count];
        if endings.iter().all(|(passes, _)| passes.is_empty()) {
            for (i, visit) in visits.iter_mut().enumerate() {
                *visit = Some(i.saturating_sub(count - endings.len()));
            }
        } else {
            for (index, (rounds, bars)) in endings.iter().enumerate() {
                if rounds.is_empty() || bars.is_empty() {
                    return None;
                }
                for pass in rounds {
                    let slot = visits.get_mut(pass.checked_sub(1)?)?;
                    if slot.replace(index).is_some() {
                        return None;
                    }
                }
            }
        }
        let mut remaining = self.count;
        let visits = visits
            .into_iter()
            .map(|index| {
                let bars = &endings[index?].1;
                remaining = remaining.checked_sub(bars.len())?;
                Some(bars.clone())
            })
            .collect::<Option<Vec<_>>>()?;
        Some((limit + 1, visits))
    }

    fn repeat(
        &mut self,
        mut i: usize,
        end: usize,
        depth: usize,
        bars: &mut Vec<Visit>,
    ) -> Option<usize> {
        let t = &self.syntax.tokens;
        if t.get(i + 1)?.raw.trim_matches('"') != "volta" {
            return None;
        }
        let count = t.get(i + 2)?.raw.parse::<usize>().ok()?;
        let open = i + 3;
        if count < 2 || count > self.count || t.get(open)?.raw != "{" {
            return None;
        }
        let close = self.syntax.close[open].filter(|&c| c < end)?;
        // Let child repeats consume their own trailing alternatives before
        // interpreting an alternative inside this repeat as its ending.
        let (body, alt) = self.sequence_until_ending(open + 1, close, depth + 1)?;
        if body.is_empty() || body.len() > self.count.checked_sub(bars.len())? / count {
            return None;
        }
        i = close + 1;
        let alt = alt.or_else(|| (i < end && t[i].command() == Some("alternative")).then_some(i));

        let mut endings = if let Some(at) = alt {
            let (next, endings) = self.endings(at, end, count, depth)?;
            if at < close && next != close {
                return None;
            }
            i = i.max(next);
            endings.into_iter()
        } else {
            Vec::new().into_iter()
        };
        let start_measure = u32::try_from(body.first()?.bar + 1).ok()?;
        for pass in 1..=count {
            let start = bars.len();
            bars.extend_from_slice(&body);
            if let Some(ending) = endings.next() {
                bars.extend(ending);
            }
            if bars.len() > self.count {
                return None;
            }
            for visit in &mut bars[start..] {
                visit.passes.insert(
                    0,
                    PlaybackRepeatPass {
                        start_measure,
                        pass,
                        count,
                    },
                );
            }
        }
        Some(i)
    }

    // A bar check or the end of a section closes a measure. A count mismatch
    // rejects ambiguous input before it can change the playback timeline.
    fn sequence(&mut self, i: usize, end: usize, depth: usize) -> Option<Vec<Visit>> {
        let (bars, ending) = self.sequence_until_ending(i, end, depth)?;
        ending.is_none().then_some(bars)
    }

    fn sequence_until_ending(
        &mut self,
        mut i: usize,
        end: usize,
        depth: usize,
    ) -> Option<(Vec<Visit>, Option<usize>)> {
        if depth > 64 {
            return None;
        }
        let t = &self.syntax.tokens;
        let mut bars = Vec::new();
        if let Some(sections) = &mut self.sections {
            // Without bar timing each body or ending is one contiguous interval.
            let stop = (i..end)
                .find(|&j| t[j].command() == Some("alternative"))
                .unwrap_or(end);
            if i == stop
                || t[i..stop]
                    .iter()
                    .any(|token| token.command() == Some("repeat"))
            {
                return None;
            }
            sections.push(t[i].byte_start..t[stop].byte_start);
            self.bar(&mut bars)?;
            return Some((bars, (stop < end).then_some(stop)));
        }
        let mut pending = false;
        while i < end {
            let token = &t[i];
            if token.mode == Mode::Text {
                i += 1;
                continue;
            }
            // An explicit bar check may already have closed this measure.
            // Refuse jumps over unaccounted music or a mid-bar repeat boundary.
            if let Some(&bar) = self.onsets.and_then(|map| map.get(&token.byte_start)) {
                if pending && bar > self.printed {
                    self.bar(&mut bars)?;
                    pending = false;
                }
                if bar != self.printed {
                    return None;
                }
            }
            match token.command() {
                Some("repeat") => {
                    if pending {
                        self.bar(&mut bars)?;
                        pending = false;
                    }
                    i = self.repeat(i, end, depth, &mut bars)?;
                }
                Some("alternative") => break,
                Some(name) if self.named.is_some_and(|index| index.voice(name).is_some()) => {
                    if pending {
                        return None;
                    }
                    bars.extend(self.reference(name)?);
                    i += 1;
                }
                Some("relative" | "fixed" | "key" | "transposition") => i += 2,
                Some("transpose") => i += 3,
                Some("grace" | "acciaccatura" | "appoggiatura") if t.get(i + 1)?.raw == "{" => {
                    i = self.syntax.close[i + 1]? + 1;
                }
                _ => {
                    match token.kind {
                        _ if self.named.is_some() => {}
                        TokenKind::Bar if pending => {
                            self.bar(&mut bars)?;
                            pending = false;
                        }
                        TokenKind::Note | TokenKind::Drum | TokenKind::Rest | TokenKind::Skip => {
                            pending = true
                        }
                        _ => {}
                    }
                    i += 1;
                }
            }
            if bars.len() > self.count {
                return None;
            }
        }
        if pending {
            self.bar(&mut bars)?;
        }
        Some((bars, (i < end).then_some(i)))
    }
}

#[cfg(test)]
#[path = "../../../tests/playback/repeats/order.rs"]
mod tests;
