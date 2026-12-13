//! Trace rhythmically connected lines across the default piano staff split.

use super::{NotationGrid, PerformanceNote, QuantizedNote, SIXTEENTH};
use ossia_types::AppError;
use std::collections::VecDeque;

// Bound the history to a half note with room for tempo drift.
const QUARTER_LIMIT: f64 = 600.0;
const MAX_GAP: f64 = 2.0 * QUARTER_LIMIT;

struct Attack {
    index: usize,
    pitch: u8,
    tick: f64,
    release: f64,
}

pub(super) struct Paths {
    pub(super) staves: Vec<u8>,
    interleaved: Vec<[usize; 3]>,
}

impl Paths {
    // A separate part can insert attacks into a regular line. Only trim
    // overlaps within that line, preserving detached notes and real rests.
    pub(super) fn shorten(&self, notes: &mut [QuantizedNote]) -> usize {
        let mut changed = 0;
        for &[a, b, c] in &self.interleaved {
            let [first, second, third] = [a, b, c].map(|i| notes[i]);
            let step = second.start_tick.saturating_sub(first.start_tick);
            if !matches!(step, SIXTEENTH | 240 | 480)
                || third.start_tick.saturating_sub(second.start_tick) != step
                || first.staff_index() != second.staff_index()
                || second.staff_index() != third.staff_index()
                || [first, second].iter().any(|n| {
                    n.staccato
                        || !(step..=step + (step / 2).min(SIXTEENTH))
                            .contains(&(n.end_tick - n.start_tick))
                })
            {
                continue;
            }
            for (index, end) in [(a, second.start_tick), (b, third.start_tick)] {
                if notes[index].end_tick > end {
                    notes[index].end_tick = end;
                    changed += 1;
                }
            }
        }
        changed
    }
}

pub(super) fn assign(
    grid: &NotationGrid,
    notes: &[PerformanceNote],
    hand_staff: Option<u8>,
) -> Result<Paths, AppError> {
    if hand_staff.is_some_and(|staff| staff > 1) {
        return Err(AppError::invalid("invalid piano hand staff"));
    }
    let mut staves: Vec<_> = notes
        .iter()
        .map(|n| hand_staff.unwrap_or(u8::from(n.pitch < 60)))
        .collect();
    let mut interleaved = Vec::new();
    let mut events = Vec::with_capacity(notes.len());
    for (index, n) in notes.iter().enumerate() {
        events.push(Attack {
            index,
            pitch: n.pitch,
            tick: grid.position(n.start_seconds)? * 480.0,
            release: grid.position(n.end_seconds)? * 480.0,
        });
    }
    events.sort_by(|a, b| a.tick.total_cmp(&b.tick));

    let (mut links, side) = connect(&events);
    // Preserve the unbroken pitch paths for a second pass across changes
    // of articulation. Explicit hand channels keep their assignment.
    let phrases = hand_staff.is_none().then(|| links.clone());
    // Mutual matches form disjoint paths. Break at rests, held keys and
    // changes of subdivision. A placed endpoint belongs to only one path.
    let mut path = Vec::new();
    let mut skipped = Vec::new();
    for start in &events {
        if links[start.index].is_none() {
            continue;
        }
        path.clear();
        skipped.clear();
        path.push(start);
        let mut a = start;
        let mut interval: Option<f64> = None;
        while let Some(link) = links[a.index] {
            let b = link.next;
            let gap = b.tick - a.tick;
            let gate = a.release - a.tick;
            if !(30.0..=MAX_GAP).contains(&gap) || gate < gap / 3.0 || gate > 1.75 * gap {
                break;
            }
            // Across more than a beat, require a sounding line. A short
            // gate followed by silence cannot anchor a distant attack.
            if gap > QUARTER_LIMIT && !(0.75..=1.25).contains(&(gate / gap)) {
                break;
            }
            if interval.is_some_and(|prev| gap.max(prev) > gap.min(prev) * 4.0 / 3.0)
                && !continues_phrase(&path, b, &links)
            {
                // Its outgoing spacing and key length belong to the new
                // subdivision. Leave that onset available as a new head.
                if path.len() > 3 {
                    path.pop();
                    skipped.pop();
                }
                break;
            }
            interval = Some(gap);
            links[a.index] = None;
            skipped.push(link.skipped);
            path.push(b);
            a = b;
        }
        for (trio, gaps) in path.windows(3).zip(skipped.windows(2)) {
            if gaps.iter().any(Option::is_some) {
                interleaved.push([trio[0].index, trio[1].index, trio[2].index]);
            }
        }
        if hand_staff.is_none() && path.len() >= 3 && place(&path, &side, &skipped, &mut staves) {
            links[path.last().unwrap().index] = None;
        }
    }
    if let Some(phrases) = phrases {
        place_phrases(&events, &phrases, &side, &mut staves);
    }
    Ok(Paths {
        staves,
        interleaved,
    })
}

// Follow each disjoint pitch path once. Short releases alone do not
// imply a hand change when the same outer voice recurs on both sides
// of a detached passage. Do not change any of its note lengths here.
fn place_phrases(
    events: &[Attack],
    links: &[Option<Link<'_>>],
    side: &[Option<u8>],
    staves: &mut [u8],
) {
    let mut seen = vec![false; events.len()];
    let mut line = Vec::new();
    for first in events {
        if seen[first.index] {
            continue;
        }
        line.clear();
        let mut current = first;
        let mut anchor = None;
        let mut count = 0;
        loop {
            seen[current.index] = true;
            if let Some(staff) = side[current.index] {
                anchor = Some(staff);
                count += 1;
            }
            if anchor.is_some() {
                line.push(current);
            }
            let Some(link) = links[current.index] else {
                break;
            };
            let gap = link.next.tick - current.tick;
            if !(60.0..=QUARTER_LIMIT).contains(&gap)
                || current.pitch.abs_diff(link.next.pitch) > 4
                || current.release > current.tick + 1.75 * gap
                || anchor.is_some_and(|staff| {
                    [link.skipped, side[link.next.index]]
                        .into_iter()
                        .flatten()
                        .any(|s| s != staff)
                })
            {
                break;
            }
            current = link.next;
        }
        while line.last().is_some_and(|n| side[n.index].is_none()) {
            line.pop();
        }
        if count >= 3 && line.last().unwrap().tick - line[0].tick >= 960.0 {
            place(&line, side, &[], staves);
        }
    }
}

// A change in subdivision need not change hands. Look at two
// intervals on each side, requiring a continuous nearby line and a
// stable binary pulse on both sides of the change.
fn continues_phrase(path: &[&Attack], next: &Attack, links: &[Option<Link<'_>>]) -> bool {
    let [.., a, b, c] = path else {
        return false;
    };
    let Some(after) = links[next.index] else {
        return false;
    };
    let pulse = |x: &Attack, y: &Attack| {
        let gap = y.tick - x.tick;
        let gate = (x.release - x.tick) / gap;
        if !(0.67..=1.5).contains(&gate) || x.pitch.abs_diff(y.pitch) > 4 {
            return None;
        }
        [120, 240, 480, 960]
            .into_iter()
            .find(|&ticks| (gap / f64::from(ticks) - 1.0).abs() <= 0.125)
    };
    let Some(left) = pulse(a, b) else {
        return false;
    };
    let Some(right) = pulse(c, next) else {
        return false;
    };
    pulse(b, c) == Some(left)
        && pulse(next, after.next) == Some(right)
        && left.max(right) == left.min(right) * 2
}

#[derive(Clone, Copy)]
struct Link<'a> {
    next: &'a Attack,
    skipped: Option<u8>,
}

fn connect(events: &[Attack]) -> (Vec<Option<Link<'_>>>, Vec<Option<u8>>) {
    // A chord can straddle the split. Keep only unambiguous outer lines
    // separated from the rest of the attack by at least a fifth.
    let mut links = vec![None; events.len()];
    let mut side = vec![None; events.len()];
    let mut history: VecDeque<&[Attack]> = VecDeque::new();
    let mut remaining = events;
    while let Some(first) = remaining.first() {
        while history
            .front()
            .is_some_and(|cluster| first.tick - cluster.last().unwrap().tick > MAX_GAP)
        {
            history.pop_front();
        }
        let count = remaining.partition_point(|n| n.tick <= first.tick + 15.0);
        let (current, rest) = remaining.split_at(count);
        let low = current.iter().map(|n| n.pitch).min().unwrap();
        let high = current.iter().map(|n| n.pitch).max().unwrap();
        for n in current {
            if current.len() > 1 {
                if n.pitch == low
                    && current
                        .iter()
                        .all(|m| m.index == n.index || m.pitch.saturating_sub(n.pitch) >= 7)
                {
                    side[n.index] = Some(1);
                } else if n.pitch == high
                    && current
                        .iter()
                        .all(|m| m.index == n.index || n.pitch.saturating_sub(m.pitch) >= 7)
                {
                    side[n.index] = Some(0);
                } else {
                    continue;
                }
            }
            if let Some((prev, skipped)) = predecessor(n, current, &history, &side) {
                if links[prev.index].is_none() {
                    links[prev.index] = Some(Link { next: n, skipped });
                }
            }
        }
        history.push_back(current);
        remaining = rest;
    }
    (links, side)
}

// Search through attacks from another line only while the previous
// key still sounds over them. A nearby alternative blocks the search,
// even when it fails the mutual-neighbor test.
fn predecessor<'a>(
    note: &Attack,
    current: &[Attack],
    history: &VecDeque<&'a [Attack]>,
    side: &[Option<u8>],
) -> Option<(&'a Attack, Option<u8>)> {
    for (depth, &prior) in history.iter().rev().enumerate() {
        if let Some(prev) = nearest(note, prior) {
            if (prior.len() > 1 && side[prev.index].is_none())
                || nearest(prev, current)?.index != note.index
            {
                return None;
            }
            if depth == 0 {
                return Some((prev, None));
            }
            if prev.release <= history.back()?.last()?.tick {
                return None;
            }
            let mut position = None;
            for &cluster in history.iter().rev().take(depth) {
                let edge = outer_side(note, cluster)?;
                if outer_side(prev, cluster) != Some(edge)
                    || [position, side[prev.index], side[note.index]]
                        .into_iter()
                        .flatten()
                        .any(|s| s != edge)
                {
                    return None;
                }
                position = Some(edge);
            }
            return Some((prev, position));
        }
        outer_side(note, prior)?;
    }
    None
}

fn outer_side(note: &Attack, cluster: &[Attack]) -> Option<u8> {
    if cluster
        .iter()
        .all(|m| note.pitch.saturating_sub(m.pitch) >= 7)
    {
        Some(0)
    } else if cluster
        .iter()
        .all(|m| m.pitch.saturating_sub(note.pitch) >= 7)
    {
        Some(1)
    } else {
        None
    }
}

fn nearest<'a>(note: &Attack, candidates: &'a [Attack]) -> Option<&'a Attack> {
    // Require a unique nearest pitch within a perfect fourth.
    let mut distance = 6;
    let mut best = None;
    for other in candidates {
        let gap = other.pitch.abs_diff(note.pitch);
        if gap < distance {
            best = Some(other);
            distance = gap;
        } else if gap == distance {
            best = None;
        }
    }
    best
}

fn place(path: &[&Attack], side: &[Option<u8>], skipped: &[Option<u8>], staves: &mut [u8]) -> bool {
    let below = path.iter().filter(|n| n.pitch < 60).count();
    if below == 0 || below == path.len() {
        return false;
    }
    let mut companion = None;
    for staff in path
        .iter()
        .map(|n| side[n.index])
        .chain(skipped.iter().copied())
        .flatten()
    {
        if companion.is_some_and(|s| s != staff) {
            return false;
        }
        companion = Some(staff);
    }
    // Prefer a consistent position relative to a second part. A solo
    // line stays in its prevailing register, breaking ties upward.
    let staff = companion.unwrap_or(u8::from(2 * below > path.len()));
    // Do not carry a long scale into the remote register of the other staff.
    if path.iter().any(|n| {
        if staff == 0 {
            n.pitch < 48
        } else {
            n.pitch > 71
        }
    }) {
        return false;
    }
    for n in path {
        staves[n.index] = staff;
    }
    true
}
