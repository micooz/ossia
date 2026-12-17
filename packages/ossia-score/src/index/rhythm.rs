use crate::{Mode, Token, TokenKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MeterFraction {
    numerator: u64,
    denominator: u64,
}

impl MeterFraction {
    fn new(numerator: u64, denominator: u64) -> Option<Self> {
        if denominator == 0 {
            return None;
        }
        let divisor = gcd(numerator, denominator);
        Some(Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        })
    }

    fn add(self, other: Self) -> Option<Self> {
        let numerator = u128::from(self.numerator) * u128::from(other.denominator)
            + u128::from(other.numerator) * u128::from(self.denominator);
        let denominator = u128::from(self.denominator) * u128::from(other.denominator);
        Self::new(numerator.try_into().ok()?, denominator.try_into().ok()?)
    }

    fn multiply(self, other: Self) -> Option<Self> {
        let numerator = u128::from(self.numerator) * u128::from(other.numerator);
        let denominator = u128::from(self.denominator) * u128::from(other.denominator);
        Self::new(numerator.try_into().ok()?, denominator.try_into().ok()?)
    }

    fn exceeds(self, other: Self) -> bool {
        u128::from(self.numerator) * u128::from(other.denominator)
            > u128::from(other.numerator) * u128::from(self.denominator)
    }
}

fn gcd(mut left: u64, mut right: u64) -> u64 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}

fn fraction(raw: &str) -> Option<MeterFraction> {
    let (numerator, denominator) = raw
        .split_once('/')
        .map_or((raw, "1"), |(numerator, denominator)| {
            (numerator.trim(), denominator.trim())
        });
    MeterFraction::new(numerator.parse().ok()?, denominator.parse().ok()?)
}

fn duration_number(raw: &str) -> Option<MeterFraction> {
    let (base, dots) = raw.split_once('.').map_or((raw, 0), |(base, dots)| {
        (base, dots.bytes().filter(|byte| *byte == b'.').count() + 1)
    });
    if dots == 0 {
        return MeterFraction::new(1, base.parse().ok()?);
    }
    let dots = u32::try_from(dots).ok()?;
    let denominator = u64::try_from(1u128.checked_shl(dots)?).ok()?;
    let numerator = u64::try_from((1u128.checked_shl(dots + 1)?) - 1).ok()?;
    let base = MeterFraction::new(1, base.parse().ok()?)?;
    base.multiply(MeterFraction::new(numerator, denominator)?)
}

fn note_duration(raw: &str) -> Option<MeterFraction> {
    let suffix_start = raw
        .rfind(|character: char| !character.is_ascii_digit() && character != '.')
        .map_or(0, |index| index + 1);
    duration_number(&raw[suffix_start..])
}

fn scaled_duration(
    events: &[Token],
    index: usize,
    mut duration: MeterFraction,
) -> Option<(MeterFraction, usize, usize)> {
    let mut last = index - 1;
    while let Some(star) = events[last + 1..]
        .iter()
        .position(|token| !token.trivia())
        .map(|offset| last + 1 + offset)
        .filter(|star| events[*star].kind == TokenKind::Star)
    {
        last = events[star + 1..]
            .iter()
            .position(|token| !token.trivia())?
            + star
            + 1;
        duration = duration.multiply(fraction(&events[last].raw)?)?;
    }
    Some((duration, events[last].byte_end, last))
}

#[derive(Clone, Copy)]
struct RhythmicAtom {
    byte_start: usize,
    byte_end: usize,
    duration: MeterFraction,
    compact: bool,
    explicit: bool,
}

struct RhythmScan {
    atoms: Vec<RhythmicAtom>,
    time_signatures: Vec<(usize, MeterFraction)>,
}

fn music_group_end(events: &[Token], open: usize) -> Option<usize> {
    if events.get(open)?.raw != "{" {
        return None;
    }
    let mut depth = 1usize;
    let mut index = open + 1;
    while depth > 0 {
        let next = events.get(index)?;
        if next.raw == "{" {
            depth += 1;
        }
        if next.raw == "}" {
            depth -= 1;
        }
        index += 1;
    }
    Some(index)
}

fn rhythmic_atoms(events: &[Token]) -> Option<RhythmScan> {
    scan_rhythm(events, Scan::MeasureBoundaries)
}

#[derive(PartialEq)]
enum Scan {
    MeasureBoundaries,
    EventDurations,
}

fn scan_rhythm(events: &[Token], scan: Scan) -> Option<RhythmScan> {
    let mut atoms = Vec::new();
    let mut time_signatures = Vec::new();
    let mut duration = MeterFraction::new(1, 4)?;
    let mut scale = MeterFraction::new(1, 1)?;
    let mut scales = Vec::new();
    let mut explicit_after_grace = false;
    let mut after_grace_opens = Vec::new();
    let mut index = 0;
    while index < events.len() {
        let token = &events[index];
        if token.trivia() || token.mode != Mode::Music {
            index += 1;
            continue;
        }
        if after_grace_opens.last() == Some(&index) {
            index = music_group_end(events, index)?;
            after_grace_opens.pop();
            explicit_after_grace = true;
            continue;
        }
        if token.command() == Some("afterGrace") {
            // Count the main expression and skip its following grace group.
            let next = |from: usize| {
                events
                    .iter()
                    .enumerate()
                    .skip(from)
                    .find(|(_, next)| !next.trivia())
                    .map(|(index, _)| index)
            };
            let mut main = next(index + 1)?;
            if events[main].kind == TokenKind::Num {
                fraction(&events[main].raw)?;
                main = next(main + 1)?;
            }
            let end = if events[main].raw == "{" {
                music_group_end(events, main)? - 1
            } else {
                match events[main].kind {
                    TokenKind::Note | TokenKind::Drum | TokenKind::Rest => main,
                    TokenKind::ChordO => {
                        events
                            .iter()
                            .enumerate()
                            .skip(main + 1)
                            .find(|(_, t)| t.kind == TokenKind::ChordC)?
                            .0
                    }
                    _ => return None,
                }
            };
            let (_, _, last) = scaled_duration(events, end + 1, MeterFraction::new(1, 1)?)?;
            if events[main].raw == "{" && last != end {
                return None;
            }
            let open = next(last + 1)?;
            if events[open].raw != "{" {
                return None;
            }
            after_grace_opens.push(open);
            index = main;
            continue;
        }
        if matches!(token.command(), Some("tuplet" | "times" | "scaleDurations")) {
            let (ratio_index, ratio_token) = events
                .iter()
                .enumerate()
                .skip(index + 1)
                .find(|(_, next)| !next.trivia())?;
            let ratio = fraction(&ratio_token.raw)?;
            if ratio.numerator == 0 {
                return None;
            }
            let open = events
                .iter()
                .enumerate()
                .skip(ratio_index + 1)
                .find(|(_, next)| !next.trivia())?
                .0;
            if events[open].raw != "{" {
                return None;
            }
            let factor = if token.command() == Some("tuplet") {
                MeterFraction::new(ratio.denominator, ratio.numerator)?
            } else {
                ratio
            };
            scales.push((scale, true));
            scale = scale.multiply(factor)?;
            index = open + 1;
            continue;
        }
        if matches!(
            token.command(),
            Some("grace" | "acciaccatura" | "appoggiatura" | "slashedGrace")
        ) {
            let open = events
                .iter()
                .enumerate()
                .skip(index + 1)
                .find(|(_, next)| !next.trivia())?
                .0;
            index = music_group_end(events, open)?;
            explicit_after_grace = true;
            continue;
        }
        if token.raw == "{" {
            scales.push((scale, false));
            index += 1;
            continue;
        }
        if token.raw == "}" {
            if let Some((previous, _)) = scales.pop() {
                scale = previous;
            }
            index += 1;
            continue;
        }
        // Written durations inherit in input order across parallel branches.
        // Their elapsed times overlap, so never sum them to infer a bar line.
        if scan == Scan::MeasureBoundaries && matches!(token.raw.as_str(), "<<" | ">>") {
            return None;
        }
        if token.command() == Some("time") {
            let signature = events[index + 1..]
                .iter()
                .find(|next| !next.trivia())
                .and_then(|signature| fraction(&signature.raw))?;
            time_signatures.push((token.byte_start, signature));
            index += 1;
            continue;
        }
        if scan == Scan::EventDurations && token.command() == Some("partial") {
            index += 1;
            continue;
        }
        if token.command().is_some_and(|command| {
            matches!(
                command,
                "partial"
                    | "cadenzaOn"
                    | "cadenzaOff"
                    | "breve"
                    | "longa"
                    | "maxima"
                    | "alternative"
            )
        }) {
            return None;
        }
        if token.command() == Some("skip") {
            let (number_index, number) = events
                .iter()
                .enumerate()
                .skip(index + 1)
                .find(|(_, next)| !next.trivia())
                .filter(|(_, next)| next.kind == TokenKind::Num)?;
            let (length, byte_end, last_index) =
                scaled_duration(events, number_index + 1, duration_number(&number.raw)?)?;
            duration = length;
            explicit_after_grace = false;
            atoms.push(RhythmicAtom {
                byte_start: token.byte_start,
                byte_end,
                duration: duration.multiply(scale)?,
                compact: true,
                explicit: true,
            });
            index = last_index + 1;
            continue;
        }
        if token.kind == TokenKind::ChordO {
            let close = events[index + 1..]
                .iter()
                .position(|next| next.kind == TokenKind::ChordC)
                .map(|offset| index + 1 + offset)?;
            let written = note_duration(&events[close].raw);
            if explicit_after_grace && written.is_none() {
                return None;
            }
            let (length, byte_end, last_index) =
                scaled_duration(events, close + 1, written.unwrap_or(duration))?;
            duration = length;
            explicit_after_grace = false;
            atoms.push(RhythmicAtom {
                byte_start: token.byte_start,
                byte_end,
                duration: duration.multiply(scale)?,
                compact: false,
                explicit: written.is_some(),
            });
            index = last_index + 1;
            continue;
        }
        if matches!(
            token.kind,
            TokenKind::Note | TokenKind::Drum | TokenKind::Rest | TokenKind::Skip
        ) {
            let written = note_duration(&token.raw);
            if explicit_after_grace && written.is_none() {
                return None;
            }
            let (length, byte_end, last_index) =
                scaled_duration(events, index + 1, written.unwrap_or(duration))?;
            duration = length;
            explicit_after_grace = false;
            atoms.push(RhythmicAtom {
                byte_start: token.byte_start,
                byte_end,
                duration: duration.multiply(scale)?,
                compact: token.kind == TokenKind::Skip || token.raw.starts_with('R'),
                explicit: written.is_some(),
            });
            index = last_index + 1;
            continue;
        }
        index += 1;
    }
    if !after_grace_opens.is_empty() || scales.iter().any(|(_, rhythmic_scope)| *rhythmic_scope) {
        return None;
    }
    Some(RhythmScan {
        atoms,
        time_signatures,
    })
}

pub(super) fn implicit_measure_boundaries(
    events: &[Token],
    body_start: usize,
    from: usize,
) -> Option<Vec<usize>> {
    let RhythmScan {
        atoms,
        time_signatures,
    } = rhythmic_atoms(events)?;
    let relative_start = from.checked_sub(body_start)?.checked_add(2)?;
    let tail: Vec<_> = atoms
        .into_iter()
        .filter(|atom| atom.byte_end > relative_start)
        .collect();
    let first_tail = tail.first()?;
    if first_tail.byte_start < relative_start {
        return None;
    }
    let mut measure = MeterFraction::new(1, 1)?;
    for (position, signature) in time_signatures {
        if position < first_tail.byte_start {
            measure = signature;
        } else {
            return None;
        }
    }
    let mut elapsed = MeterFraction::new(0, 1)?;
    let mut boundaries = Vec::new();
    for atom in tail {
        elapsed = elapsed.add(atom.duration)?;
        if elapsed == measure {
            boundaries.push(body_start.checked_add(atom.byte_end)?.checked_sub(2)?);
            elapsed = MeterFraction::new(0, 1)?;
        } else if elapsed.exceeds(measure) {
            return None;
        }
    }
    (elapsed.numerator == 0 && !boundaries.is_empty()).then_some(boundaries)
}

pub(super) fn fits_in_one_measure(events: &[Token], from: usize) -> Option<bool> {
    let start = events.partition_point(|token| token.byte_start < from);
    let tail = &events[start..];
    let scan = rhythmic_atoms(tail)?;
    let first = scan.atoms.first()?;
    if !first.explicit {
        return None;
    }
    let mut measure = MeterFraction::new(1, 1)?;
    if let Some(time) = events[..start]
        .iter()
        .rposition(|token| token.command() == Some("time"))
    {
        let signature = events[time + 1..].iter().find(|token| !token.trivia())?;
        measure = fraction(&signature.raw)?;
    }
    for &(position, signature) in &scan.time_signatures {
        if position >= first.byte_start {
            return None;
        }
        measure = signature;
    }
    let length = scan
        .atoms
        .into_iter()
        .try_fold(MeterFraction::new(0, 1)?, |sum, atom| {
            sum.add(atom.duration)
        })?;
    Some(!length.exceeds(measure))
}

/// Split an explicitly bounded source interval at complete measures. A single
/// full-bar rest or skip can be the source for several consecutive measures.
pub(super) fn scaled_measure_boundaries(
    events: &[Token],
    from: usize,
    to: usize,
) -> Option<Vec<(usize, u32)>> {
    let start = events.partition_point(|token| token.byte_start < from);
    let end = events.partition_point(|token| token.byte_end <= to);
    let scan = rhythmic_atoms(events.get(start..end)?)?;
    let first = scan.atoms.first()?;
    if !first.explicit {
        return None;
    }
    let previous = events[..start]
        .iter()
        .rposition(|token| token.mode == Mode::Music && token.command() == Some("time"));
    let mut meter = previous
        .map(|time| fraction(&events[time + 1..].iter().find(|t| !t.trivia())?.raw))
        .unwrap_or_else(|| MeterFraction::new(1, 1))?;
    let explicitly_timed = previous.is_some() || !scan.time_signatures.is_empty();
    for (position, signature) in scan.time_signatures {
        if position >= first.byte_start {
            return None;
        }
        meter = signature;
    }
    let zero = MeterFraction::new(0, 1)?;
    let mut elapsed = zero;
    let mut boundaries = Vec::new();
    for atom in scan.atoms {
        if atom.duration.exceeds(meter) {
            if !explicitly_timed || !atom.compact || elapsed != zero {
                return None;
            }
            let ratio = atom
                .duration
                .multiply(MeterFraction::new(meter.denominator, meter.numerator)?)?;
            if ratio.denominator != 1 {
                return None;
            }
            boundaries.push((atom.byte_end, u32::try_from(ratio.numerator).ok()?));
        } else {
            elapsed = elapsed.add(atom.duration)?;
            if elapsed.exceeds(meter) {
                return None;
            }
            if elapsed == meter {
                boundaries.push((atom.byte_end, 1));
                elapsed = zero;
            }
        }
    }
    match boundaries.last_mut() {
        Some(last) if elapsed == zero => last.0 = to,
        None if elapsed != zero => boundaries.push((to, 1)),
        _ => return None,
    }
    Some(boundaries)
}

/// Exact durations, including inherited values and tuplet scaling.
pub(super) fn event_durations(events: &[Token]) -> Option<Vec<(usize, usize, u64, u64)>> {
    Some(
        scan_rhythm(events, Scan::EventDurations)?
            .atoms
            .into_iter()
            .map(|a| {
                (
                    a.byte_start,
                    a.byte_end,
                    a.duration.numerator,
                    a.duration.denominator,
                )
            })
            .collect(),
    )
}
