use super::events::{ticks, Duration, Event, Fraction, Meter, Repeat, Tick};
use super::notes::{Beam, Note, Voice};
use super::{invalid_events, unsupported, Result};
use crate::Check;
use std::collections::{btree_map::Entry, BTreeMap, BTreeSet};
use std::ops::Bound::Excluded;

const MAX_MEASURES: usize = 100_000;

#[derive(Default)]
pub(super) struct Barline {
    pub repeat: Option<u32>,
    pub ending: Option<Vec<u32>>,
}

pub(super) struct Measure {
    pub from: Tick,
    pub to: Tick,
    pub number: usize,
    pub fragment: usize,
    pub implicit: bool,
    pub left: Barline,
    pub right: Barline,
}

pub(super) fn measure_grid(
    events: &[Event],
    end: Tick,
    scale: i64,
    source: &str,
    check: &Check<'_>,
    meters: &mut BTreeMap<Tick, super::events::TimeSignature>,
) -> Result<Vec<Measure>> {
    let mut changes = BTreeMap::new();

    for event in events.iter().filter(|event| event.kind == "grid") {
        let (position, length, signature) = match event.fields()? {
            Meter::Simple(p, l, beats, unit) => (p, l, vec![(vec![beats], unit)]),
            Meter::Compound(p, l, signature) => (p, l, signature),
        };
        let position = ticks(position, scale)?;
        let length = ticks(length, scale)?;
        if length <= 0
            || signature.is_empty()
            || signature
                .iter()
                .any(|(beats, unit)| beats.is_empty() || beats.contains(&0) || *unit == 0)
        {
            return Err(event.fail(source, "an invalid meter"));
        }
        // A signature takes effect at the event, even though LilyPond's
        // measurePosition can point back to a different bar origin.
        if meters.last_key_value().map(|(_, value)| value) != Some(&signature) {
            meters.insert(event.time, signature);
        }
        changes.insert(event.time, (position, length));
    }

    let mut result = Vec::new();
    let mut from = 0;
    let mut number = usize::from(changes.get(&0).is_none_or(|&(pos, _)| pos >= 0));
    while from < end {
        if result.len() % 1024 == 0 {
            check()?;
        }
        if result.len() >= MAX_MEASURES {
            return Err(unsupported(source, &[], "more than 100,000 measures"));
        }
        let (&observed, &(position, length)) = changes
            .range(..=from)
            .next_back()
            .ok_or_else(|| unsupported(source, &[], "a score without a stable measure grid"))?;
        // LilyPond normalizes an overfull position on its next timestep
        // after a shorter meter. Keep the elapsed music in the preceding bar.
        let offset = if observed == from { position } else { 0 };
        let span = if offset < 0 {
            offset.checked_neg().ok_or_else(invalid_events)?
        } else {
            length - offset % length
        };
        let mut nominal_end = from.checked_add(span).ok_or_else(invalid_events)?;
        let mut implicit = offset != 0;
        // A position reset (e.g. a partial bar) changes the next boundary.
        // Never move already written notes or backdate the new signature.
        for (&at, &(pos, len)) in changes.range((from + 1)..) {
            if at >= nominal_end || at >= end {
                break;
            }
            if pos <= 0 || pos >= len {
                nominal_end = at;
                implicit = true;
                break;
            }
            implicit = at - from != pos;
            nominal_end = at.checked_add(len - pos).ok_or_else(invalid_events)?;
        }
        let to = nominal_end.min(end);
        result.push(Measure {
            from,
            to,
            number,
            fragment: 0,
            implicit: implicit || to < nominal_end,
            left: Barline::default(),
            right: Barline::default(),
        });
        from = to;
        number += 1;
    }
    Ok(result)
}

pub(super) fn split_notes(
    scale: Tick,
    measures: &[Measure],
    voice: &mut Voice,
    source: &str,
    events: &[&Event],
) -> Result<()> {
    let score_end = measures.last().ok_or_else(invalid_events)?.to;
    let mut notes = BTreeMap::new();
    let mut shortened_beams = false;
    for (from, note) in std::mem::take(&mut voice.notes) {
        let fail = |feature| {
            events
                .iter()
                .find(|event| {
                    event.time == from
                        && matches!(event.kind.as_str(), "note" | "rest" | "measure-rest")
                })
                .map_or_else(
                    || unsupported(source, &[], feature),
                    |event| event.fail(source, feature),
                )
        };
        let end = from.checked_add(note.duration).ok_or_else(invalid_events)?;
        let measure_start = measures.partition_point(|m| m.to <= from);
        if from < 0 || end > score_end || measure_start == measures.len() {
            return Err(fail("a note outside the measure grid"));
        }
        let mut at = from;
        let mut remaining = note;
        for (index, bar) in measures.iter().enumerate().skip(measure_start) {
            let until = end.min(bar.to);
            if until < end && !remaining.heads.is_empty() {
                let next = &measures[index + 1];
                if bar.right.repeat.is_some()
                    || bar.right.ending.is_some()
                    || next.left.repeat.is_some()
                    || next.left.ending.is_some()
                {
                    return Err(fail(
                        "a note crossing a repeat boundary or alternative ending",
                    ));
                }
            }
            if remaining.measure_rest && at == bar.from && until == bar.to {
                let mut rest = Note::measure_rest(until - at);
                rest.articulations = std::mem::take(&mut remaining.articulations);
                notes.insert(at, rest);
            } else {
                let next = if until < end {
                    Some(continuation(&mut remaining, end - until))
                } else {
                    None
                };
                remaining.duration = until - at;
                remaining.measure_rest = false;
                let original_log = remaining.written.1;
                spell_duration(&mut remaining, scale).ok_or_else(|| {
                    fail(if remaining.tuplet.is_some() {
                        "a scaled duration inside a tuplet"
                    } else {
                        "an unrepresentable scaled duration"
                    })
                })?;
                if let Some(lines) = &mut remaining.tremolo {
                    // A flag replaces one tremolo stroke when the base value shortens.
                    let subdivision = *lines + original_log.max(2) as u32;
                    *lines = subdivision
                        .checked_sub(remaining.written.1.max(2) as u32)
                        .filter(|v| (1..=8).contains(v))
                        .ok_or_else(|| fail("an unrepresentable tremolo subdivision"))?;
                }
                let flags = remaining.written.1.saturating_sub(2).max(0) as usize;
                if remaining.beams.len() > flags {
                    shortened_beams = true;
                    remaining.beams.truncate(flags);
                }
                notes.insert(at, remaining);
                let Some(next) = next else {
                    break;
                };
                remaining = next;
            }
            if until == end {
                break;
            }
            at = until;
        }
    }
    if shortened_beams {
        reconnect_beams(&mut notes);
    }
    complete_tuplet_stops(&mut notes, measures, scale);
    wrap_implicit_scaled_groups(&mut notes, measures, scale);
    voice.notes = notes;
    Ok(())
}

pub(super) fn is_dyadic(numerator: i64, denominator: i64) -> bool {
    if denominator <= 0 {
        return false;
    }
    let mut a = numerator.unsigned_abs();
    let mut b = denominator as u64;
    while b != 0 {
        (a, b) = (b, a % b);
    }
    ((denominator as u64) / a).is_power_of_two()
}

// When an explicit LilyPond tuplet ends early before a trailing scaled skip
// (e.g. `\tuplet 3/2 { f8 b8 } s8*2/3`), extend the non-nested <tuplet stop>
// across contiguous trailing hidden rests of the same ratio until the span
// completes a dyadic beat so MusicXML readers do not see an orphan tuplet.
fn complete_tuplet_stops(notes: &mut BTreeMap<Tick, Note>, measures: &[Measure], scale: Tick) {
    use crate::tuplets::Bracket;

    let mut moves = Vec::new();
    for bar in measures {
        let items: Vec<_> = notes
            .range(bar.from..bar.to)
            .map(|(&time, note)| {
                let starts_zero = note
                    .tuplet_start
                    .iter()
                    .any(|b| matches!(b, Bracket::Start { level: 0, .. }));
                let stops_zero = note
                    .tuplet_stop
                    .iter()
                    .any(|b| matches!(b, Bracket::Stop(0)));
                let any_bracket = !note.tuplet_start.is_empty() || !note.tuplet_stop.is_empty();
                (
                    time,
                    note.duration,
                    note.tuplet,
                    note.hidden_rest,
                    starts_zero,
                    stops_zero,
                    any_bracket,
                )
            })
            .collect();
        let mut open = None;
        for (i, &(time, dur, tuplet, _, starts_zero, stops_zero, _)) in items.iter().enumerate() {
            if starts_zero {
                open = tuplet.map(|ratio| (time, ratio));
            }
            if stops_zero {
                if let Some((start_time, ratio)) = open.take() {
                    let mut cursor = time + dur;
                    if !is_dyadic(cursor - start_time, scale) {
                        for &(next_time, next_dur, next_tuplet, hidden, _, _, any_bracket) in
                            &items[i + 1..]
                        {
                            if !hidden
                                || next_time != cursor
                                || next_tuplet != Some(ratio)
                                || any_bracket
                            {
                                break;
                            }
                            cursor = next_time + next_dur;
                            if is_dyadic(cursor - start_time, scale) {
                                moves.push((time, next_time));
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
    for (from, to) in moves {
        if let Some(note) = notes.get_mut(&from) {
            if let Some(pos) = note
                .tuplet_stop
                .iter()
                .position(|b| matches!(b, Bracket::Stop(0)))
            {
                let bracket = note.tuplet_stop.remove(pos);
                if let Some(target) = notes.get_mut(&to) {
                    target.tuplet_stop.push(bracket);
                }
            }
        }
    }
}

// Wrap contiguous runs of unbracketed scaled notes/rests (e.g. `e8*2/3 s8*2/3 a8*2/3`)
// that complete a dyadic span in an explicit hidden <tuplet bracket="no" show-number="none"/>
// so MusicXML readers such as MuseScore do not invent visible tuplet numerals or brackets.
fn wrap_implicit_scaled_groups(
    notes: &mut BTreeMap<Tick, Note>,
    measures: &[Measure],
    scale: Tick,
) {
    use crate::tuplets::Bracket;

    let mut groups = Vec::new();
    for bar in measures {
        let items: Vec<_> = notes
            .range(bar.from..bar.to)
            .map(|(&time, note)| {
                (
                    time,
                    note.duration,
                    note.tuplet,
                    note.tuplet_start.len(),
                    note.tuplet_stop.len(),
                )
            })
            .collect();
        let mut explicit_depth = 0usize;
        let mut i = 0;
        while i < items.len() {
            let (time, dur, tuplet, starts, stops) = items[i];
            explicit_depth += starts;
            if explicit_depth == 0 {
                if let Some((actual, normal)) = tuplet.filter(|(a, n)| a != n) {
                    let mut end = time + dur;
                    let mut j = i + 1;
                    while j < items.len() {
                        let (nt, nd, ntuplet, nstarts, nstops) = items[j];
                        if nt != end
                            || ntuplet != Some((actual, normal))
                            || nstarts > 0
                            || nstops > 0
                        {
                            break;
                        }
                        end = nt + nd;
                        if is_dyadic(end - time, scale) {
                            groups.push((time, nt, actual, normal));
                            i = j;
                            break;
                        }
                        j += 1;
                    }
                }
            }
            explicit_depth = explicit_depth.saturating_sub(stops);
            i += 1;
        }
    }
    for (start, stop, actual, normal) in groups {
        if let Some(note) = notes.get_mut(&start) {
            note.tuplet_start.push(Bracket::Start {
                level: 0,
                actual,
                normal,
                placement: 0,
                bracket: Some(false),
                show_number: false,
            });
        }
        if let Some(note) = notes.get_mut(&stop) {
            note.tuplet_stop.push(Bracket::Stop(0));
        }
    }
}

// A rewritten quarter or longer can break a beam group. Keep only edges
// that both adjacent stems still support, including secondary beam levels.
fn reconnect_beams(notes: &mut BTreeMap<Tick, Note>) {
    let mut stems = notes
        .values_mut()
        .filter(|n| !n.heads.is_empty())
        .peekable();
    let mut previous = 0;
    while let Some(note) = stems.next() {
        let mut outgoing = 0;
        let mut keep = note.beams.len();
        for (level, beam) in note.beams.iter_mut().enumerate() {
            if matches!(beam, Beam::ForwardHook | Beam::BackwardHook) {
                continue;
            }
            let left = level < previous && matches!(beam, Beam::Continue | Beam::End);
            let right = matches!(beam, Beam::Begin | Beam::Continue)
                && stems.peek().is_some_and(|n| {
                    matches!(n.beams.get(level), Some(Beam::Continue | Beam::End))
                });
            if right {
                outgoing = level + 1;
            }
            *beam = match (left, right) {
                (true, true) => Beam::Continue,
                (true, false) => Beam::End,
                (false, true) => Beam::Begin,
                (false, false) => {
                    keep = level;
                    break;
                }
            };
        }
        previous = outgoing;
        note.beams.truncate(keep);
    }
}

// The continuation carries the outgoing ties, but no new attack or lyrics.
fn continuation(note: &mut Note, duration: Tick) -> Note {
    let mut next = Note::new(duration, note.written, note.measure_rest);
    next.hidden_rest = note.hidden_rest;
    next.stem = note.stem;
    next.rest_position = note.rest_position;
    next.tremolo = note.tremolo;
    next.tuplet = note.tuplet;
    next.tuplet_stop = std::mem::take(&mut note.tuplet_stop);
    next.heads = note.heads.clone();
    for (head, tail) in note.heads.iter_mut().zip(&mut next.heads) {
        head.tie_start = true;
        tail.tie_stop = true;
        tail.articulations.clear();
        tail.force = false;
        tail.cautionary = false;
    }
    next
}

fn spell_duration(note: &mut Note, scale: Tick) -> Option<()> {
    if written_duration_matches(note, scale) {
        return Some(());
    }
    let written = note.written;
    for dots in 0..=3 {
        for log in -3..=10 {
            note.written = Duration(Fraction(note.duration, scale), log, dots);
            if written_duration_matches(note, scale) {
                return Some(());
            }
        }
    }
    // Keep the bracket ratio consistent across every member and fragment.
    if note.tuplet.is_some() {
        return None;
    }
    // Unbracketed multipliers (e.g. 8*2/3) still need an exact MusicXML
    // time-modification. Do not invent a tuplet bracket or round to ticks.
    note.written = written;
    let (actual, normal) = duration_ratio(note, scale)?;
    let (mut gcd, mut remainder) = (actual, normal);
    while remainder != 0 {
        (gcd, remainder) = (remainder, gcd % remainder);
    }
    note.tuplet = Some((
        (actual / gcd).try_into().ok()?,
        (normal / gcd).try_into().ok()?,
    ));
    Some(())
}

fn written_duration_matches(note: &Note, scale: i64) -> bool {
    let (actual, normal) = note.tuplet.unwrap_or((1, 1));
    duration_ratio(note, scale).is_some_and(|(written, sounding)| {
        sounding * i128::from(actual) == written * i128::from(normal)
    })
}

fn duration_ratio(note: &Note, scale: Tick) -> Option<(i128, i128)> {
    let Duration(_, log, dots) = note.written;
    if !(-3..=10).contains(&log) || dots > 8 {
        return None;
    }
    let dot_divisor = 1_i128 << dots;
    let beat_divisor = 1_i128 << log.max(0);
    let beat_multiplier = 1_i128 << (-log).max(0);
    Some((
        i128::from(scale) * beat_multiplier * (2 * dot_divisor - 1),
        i128::from(note.duration) * beat_divisor * dot_divisor,
    ))
}

// Close the preceding brackets and bars before opening new ones at the same tick.
#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum Boundary {
    EndingEnd,
    RepeatEnd,
    RepeatStart,
    EndingStart,
}

pub(super) fn apply_repeats(
    measures: &mut Vec<Measure>,
    events: &[Event],
    source: &str,
) -> Result<()> {
    // Parallel staves may spell the same inner repeat at different source
    // locations. Match the full set of origins at both ends of each span.
    let mut origins = BTreeMap::<(Tick, Boundary), BTreeSet<&[usize]>>::new();
    let mut boundaries = BTreeMap::<(Tick, Boundary), (Repeat, &Event)>::new();
    for event in events {
        let (kind, fields) = match event.kind.as_str() {
            "volta-repeat-start-event" | "nested-volta-start" => {
                (Boundary::RepeatStart, event.fields()?)
            }
            "volta-repeat-end-event" | "nested-volta-end" => (Boundary::RepeatEnd, event.fields()?),
            "volta-span-event" => {
                let fields: Repeat = event.fields()?;
                let kind = match fields.2 {
                    -1 => Boundary::EndingStart,
                    1 => Boundary::EndingEnd,
                    _ => return Err(invalid_events()),
                };
                (kind, fields)
            }
            _ => continue,
        };
        if event.kind.starts_with("nested-volta") {
            origins
                .entry((event.time, kind))
                .or_default()
                .insert(&event.position);
        }
        match boundaries.entry((event.time, kind)) {
            Entry::Vacant(entry) => {
                entry.insert((fields, event));
            }
            Entry::Occupied(entry)
                if entry.get().1.kind != event.kind
                    || (event.kind.starts_with("nested-volta") && entry.get().0 .2 != fields.2) =>
            {
                return Err(event.fail(source, "nested volta repeats sharing a barline"));
            }
            Entry::Occupied(entry) if entry.get().0 != fields => {
                return Err(event.fail(source, "conflicting repeats across voices"));
            }
            Entry::Occupied(_) => {}
        }
    }

    // MusicXML puts repeat and volta marks on barlines. Keep the metrical grid
    // and represent a repeat inside one bar as consecutive partial measures.
    let cuts = boundaries
        .keys()
        .map(|&(time, _)| time)
        .collect::<BTreeSet<_>>();
    if cuts.iter().any(|&time| {
        let index = measures.partition_point(|m| m.to <= time);
        measures.get(index).is_some_and(|m| m.from < time)
    }) {
        let mut fragments = Vec::new();
        for mut measure in std::mem::take(measures) {
            for &cut in cuts.range((Excluded(measure.from), Excluded(measure.to))) {
                fragments.push(Measure { to: cut, ..measure });
                measure = Measure {
                    from: cut,
                    to: measure.to,
                    number: measure.number,
                    fragment: measure.fragment + 1,
                    implicit: true,
                    left: Barline::default(),
                    right: Barline::default(),
                };
            }
            fragments.push(measure);
            if fragments.len() > MAX_MEASURES {
                return Err(unsupported(source, &[], "more than 100,000 measures"));
            }
        }
        *measures = fragments;
    }

    let mut nested: Vec<&Event> = Vec::new();
    let mut repeat = None;
    let mut ending = None;
    let mut boundaries = boundaries.into_iter().peekable();
    while let Some(((time, kind), ((count, passes, _), event))) = boundaries.next() {
        let index = measures.partition_point(|m| m.from < time);
        let fail = || event.fail(source, "nested, overlapping, or unaligned repeats");
        // A simple inner repeat must have a distinct barline at each
        // endpoint and close the very same source expression.
        match event.kind.as_str() {
            "nested-volta-start" if repeat.is_some() && ending.is_none() && count > 0 => {
                let bar = measures
                    .get_mut(index)
                    .filter(|m| m.from == time)
                    .ok_or_else(fail)?;
                bar.left.repeat = Some(count);
                nested.push(event);
                continue;
            }
            "nested-volta-end" => {
                let start = nested.pop().ok_or_else(fail)?;
                if origins.get(&(start.time, Boundary::RepeatStart))
                    != origins.get(&(time, Boundary::RepeatEnd))
                    || start.fields::<Repeat>()? != event.fields::<Repeat>()?
                {
                    return Err(fail());
                }
                let bar = index
                    .checked_sub(1)
                    .and_then(|idx| measures.get_mut(idx))
                    .filter(|m| m.to == time)
                    .ok_or_else(fail)?;
                bar.right.repeat = Some(count);
                continue;
            }
            "nested-volta-start" => {
                return Err(event.fail(source, "nested volta repeats without distinct boundaries"))
            }
            _ if !nested.is_empty() => return Err(fail()),
            _ => {}
        }
        let fail_ending = || {
            event.fail(
                source,
                "alternative endings that do not cover consecutive repeat passes",
            )
        };
        if matches!(kind, Boundary::RepeatStart | Boundary::EndingStart) {
            let measure = measures
                .get_mut(index)
                .filter(|m| m.from == time)
                .ok_or_else(fail)?;
            match kind {
                Boundary::RepeatStart if repeat.is_none() && count > 0 => {
                    repeat = Some((count, 1));
                    measure.left.repeat = Some(count);
                }
                Boundary::EndingStart if ending.is_none() => {
                    let (total, next_pass) = repeat.ok_or_else(fail)?;
                    if count != total
                        || passes.first() != Some(&next_pass)
                        || passes.last().is_some_and(|&pass| pass > total)
                        || passes
                            .windows(2)
                            .any(|pair| pair[0].checked_add(1) != Some(pair[1]))
                    {
                        return Err(fail_ending());
                    }
                    measure.left.ending = Some(passes.clone());
                    ending = Some(passes);
                }
                _ => return Err(fail()),
            }
        } else {
            let measure = index
                .checked_sub(1)
                .and_then(|i| measures.get_mut(i))
                .filter(|m| m.to == time)
                .ok_or_else(fail)?;
            match kind {
                Boundary::EndingEnd if ending.as_ref() == Some(&passes) => {
                    ending = None;
                    let (total, first) = repeat.ok_or_else(fail)?;
                    let last = *passes.last().ok_or_else(invalid_events)?;
                    let returns = passes.len() > 1 || last < total || total == 1;
                    let has_return = boundaries.peek().is_some_and(|((at, boundary), _)| {
                        *at == time && *boundary == Boundary::RepeatEnd
                    });
                    if count != total || returns != has_return {
                        return Err(fail_ending());
                    }
                    if returns {
                        boundaries.next();
                        // A backward bar's count is one plus its number of jumps.
                        measure.right.repeat = Some(last - first + 1 + u32::from(last < total));
                    }
                    let next = (last < total).then(|| last + 1);
                    repeat = match next {
                        Some(pass)
                            if boundaries.peek().is_some_and(|((at, boundary), _)| {
                                *at == time && *boundary == Boundary::EndingStart
                            }) =>
                        {
                            Some((total, pass))
                        }
                        // The final pass can skip all brackets and continue after the last one.
                        Some(pass) if pass != total => return Err(fail_ending()),
                        _ => None,
                    };
                    measure.right.ending = Some(passes);
                }
                Boundary::RepeatEnd if ending.is_none() && repeat == Some((count, 1)) => {
                    repeat = None;
                    measure.right.repeat = Some(count);
                }
                _ => return Err(fail()),
            }
        }
    }
    if repeat.is_some() || ending.is_some() {
        return Err(unsupported(
            source,
            &[],
            "an incomplete repeat or alternative ending",
        ));
    }
    Ok(())
}
