use super::{rhythm, ScoreIndex};
use crate::{pitch, tokenize, SourceMap, Token, TokenKind};
use ossia_types::{AnalysisStatus, DifferenceKind, MeasureDifference, MeasureRange};
use similar::{capture_diff_slices, Algorithm, DiffTag};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

// A bar keeps the printed staff and ordered voice contents, never source variable names.
type Bar = BTreeMap<usize, Vec<Rc<Vec<String>>>>;

fn is_event(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Note | TokenKind::Rest | TokenKind::Drum | TokenKind::ChordO | TokenKind::Skip
    )
}

fn track_spanners(
    tokens: &[Token],
    spans: &mut BTreeMap<&'static str, &'static str>,
    continuing: &mut HashMap<usize, Vec<&'static str>>,
) {
    // Carry spanners into every measure they cover, including intermediate bars.
    for token in tokens {
        if token.trivia() {
            continue;
        }
        if !spans.is_empty() && is_event(token.kind) {
            continuing.insert(
                token.byte_start,
                spans.values().copied().collect::<Vec<_>>(),
            );
            spans.remove("tie");
        }
        match token.raw.as_str() {
            "(" => {
                spans.insert("slur", "(");
            }
            ")" => {
                spans.remove("slur");
            }
            r"\(" => {
                spans.insert("phrase", r"\(");
            }
            r"\)" => {
                spans.remove("phrase");
            }
            "~" => {
                spans.insert("tie", "~");
            }
            r"\sustainOn" => {
                spans.insert("pedal", "pedal");
            }
            r"\sustainOff" => {
                spans.remove("pedal");
            }
            r"\<" | r"\>" => {
                spans.insert(
                    "hairpin",
                    if token.raw == r"\<" {
                        "crescendo"
                    } else {
                        "diminuendo"
                    },
                );
            }
            r"\!" | r"\mf" | r"\mp" | r"\sfz" | r"\fp" => {
                spans.remove("hairpin");
            }
            _ if token
                .command()
                .is_some_and(|s| !s.is_empty() && s.chars().all(|c| c == 'p' || c == 'f')) =>
            {
                spans.remove("hairpin");
            }
            _ => {}
        }
    }
}

struct Events {
    normalized: HashMap<usize, String>,
    durations: HashMap<usize, (usize, u64, u64)>,
    continuing: HashMap<usize, Vec<&'static str>>,
    expanded: HashMap<usize, u64>,
}

fn measure_content(
    tokens: &[Token],
    span: ossia_types::SourceSpan,
    events: &Events,
    complete: &mut bool,
) -> Vec<String> {
    let Events {
        normalized,
        durations,
        continuing,
        expanded,
    } = events;
    let from = tokens.partition_point(|t| t.byte_start < span.byte_start);
    let mut content = Vec::new();
    let mut chord_member = None;
    let mut skip_to = 0;
    let mut first_event = true;
    for token in tokens[from..]
        .iter()
        .take_while(|t| t.byte_start < span.byte_end)
    {
        if token.byte_start < skip_to
            || token.trivia()
            || matches!(token.kind, TokenKind::Bar | TokenKind::Brace)
            || matches!(
                token.command(),
                Some(
                    "break"
                        | "noBreak"
                        | "pageBreak"
                        | "noPageBreak"
                        | "pageTurn"
                        | "noPageTurn"
                        | "allowBreak"
                )
            )
        {
            continue;
        }
        // Member pitches are normalized at the chord opener. Keep the
        // attachment point of a partial tie distinct from a whole-chord tie.
        if let Some(member) = &mut chord_member {
            match token.kind {
                TokenKind::ChordC => chord_member = None,
                TokenKind::Note | TokenKind::Drum => *member += 1,
                TokenKind::Tie => content.push(format!("tie@{member}")),
                _ => {
                    *complete &= token.kind != TokenKind::Scheme;
                    content.push(token.raw.clone());
                }
            }
            continue;
        }
        if first_event && is_event(token.kind) {
            first_event = false;
            if let Some(active) = continuing.get(&token.byte_start) {
                content.push(format!("continuing{active:?}"));
            }
        }
        if let (Some(event), Some(&(end_byte, n, d))) = (
            normalized.get(&token.byte_start),
            durations.get(&token.byte_start),
        ) {
            chord_member = (token.kind == TokenKind::ChordO).then_some(0usize);
            let rest = if token.raw.starts_with('R') { "R" } else { "" };
            // A compressed rest is printed once but occupies several measures.
            let count = expanded.get(&span.byte_start).copied().unwrap_or(1);
            let duration = if count > 1 && (rest == "R" || token.kind == TokenKind::Skip) {
                skip_to = end_byte;
                let denom = u128::from(d) * u128::from(count);
                let (mut a, mut b) = (u128::from(n), denom);
                while b != 0 {
                    (a, b) = (b, a % b);
                }
                (u128::from(n) / a, denom / a)
            } else {
                (u128::from(n), u128::from(d))
            };
            content.push(format!("{rest}{event}{duration:?}"));
        } else {
            if token.kind == TokenKind::Scheme {
                *complete = false;
            }
            content.push(token.raw.clone());
        }
    }
    content
}

fn bars(index: &ScoreIndex) -> (Vec<Bar>, bool) {
    let source = index.source();
    let map = SourceMap::new(source);
    let tokens = tokenize(source);
    let mut complete = index.measure_count().is_ok();
    let mut normalized = HashMap::new();
    let mut durations = HashMap::new();
    let mut continuing = HashMap::new();
    let mut expanded = HashMap::new();
    let used = index
        .staves
        .iter()
        .flat_map(|s| &s.voices)
        .collect::<HashSet<_>>();
    for voice in index.voices.iter().filter(|v| used.contains(&v.name)) {
        let mut spans = BTreeMap::new();
        for m in voice.indexed_measures() {
            if m.measure_end > m.measure_start {
                expanded.insert(
                    m.span.byte_start,
                    u64::from(m.measure_end - m.measure_start) + 1,
                );
            }
        }
        for span in voice.music_spans() {
            let start = tokens.partition_point(|t| t.byte_start < span.byte_start);
            let end = tokens.partition_point(|t| t.byte_start < span.byte_end);
            track_spanners(&tokens[start..end], &mut spans, &mut continuing);
            if let Some(atoms) = rhythm::event_durations(&tokens[start..end]) {
                for (byte, end, n, d) in atoms {
                    durations.insert(byte, (end, n, d));
                }
            } else {
                complete = false;
            }
            let Ok(result) = pitch::resolve_pitches_with_tokens(source, *span, &tokens, &map)
            else {
                complete = false;
                continue;
            };
            complete &= result.unsupported.is_none();
            for event in result.events {
                let members = event
                    .members
                    .iter()
                    // A forced accidental changes the printed note without changing its pitch.
                    .map(|m| (m.di, m.alter, m.midi, m.raw.contains('!')))
                    .collect::<Vec<_>>();
                normalized.insert(
                    event.span.byte_start,
                    format!("{:?}{:?}{members:?}", event.voice, event.kind),
                );
            }
        }
    }
    let events = Events {
        normalized,
        durations,
        continuing,
        expanded,
    };
    let sequence = index.rendered_measure_sequence();
    let mut bars = Vec::<Bar>::new();
    let mut content_cache = HashMap::new();
    for staff in &index.staves {
        let mut add = |start: u32, end: u32, span: ossia_types::SourceSpan| {
            // A numeric bar comment can specify an arbitrarily large range.
            if start == 0 || end < start || end > 100_000 {
                complete = false;
                return;
            }
            let content = content_cache
                .entry((span.byte_start, span.byte_end))
                .or_insert_with(|| Rc::new(measure_content(&tokens, span, &events, &mut complete)));
            bars.resize_with(bars.len().max(end as usize), Bar::new);
            for bar in &mut bars[start as usize - 1..end as usize] {
                bar.entry(staff.staff_index)
                    .or_default()
                    .push(content.clone());
            }
        };
        if !sequence.is_empty() {
            for (i, bar) in sequence.iter().enumerate() {
                for m in &bar.measures {
                    add(i as u32 + 1, i as u32 + 1, m.span);
                }
            }
        } else {
            for name in &staff.voices {
                if let Some(voice) = index.voice(name) {
                    for m in voice
                        .indexed_measures()
                        .filter(|m| !index.display.split.contains(&m.span.byte_start))
                    {
                        add(m.measure_start, m.measure_end, m.span);
                    }
                }
            }
            if let Some(display) = index.display.by_staff.get(&staff.staff_index) {
                for m in display {
                    add(m.measure_start, m.measure_end, m.span);
                }
            }
        }
    }
    (bars, complete)
}

fn similarity(a: &Bar, b: &Bar) -> usize {
    a.values()
        .flatten()
        .flat_map(|voice| voice.iter())
        .zip(b.values().flatten().flat_map(|voice| voice.iter()))
        .filter(|(x, y)| x == y)
        .count()
}

/// Align printed measures and group consecutive changes affecting the same staves.
/// A missing side points at the next measure, or one past the end of the score.
pub fn compare_measures(
    left: &ScoreIndex,
    right: &ScoreIndex,
) -> (AnalysisStatus, Vec<MeasureDifference>) {
    let (a, ca) = bars(left);
    let (b, cb) = bars(right);
    if a.is_empty() || b.is_empty() {
        return (AnalysisStatus::Unavailable, vec![]);
    }
    let mut differences: Vec<MeasureDifference> = Vec::new();
    for op in capture_diff_slices(Algorithm::Myers, &a, &b) {
        if op.tag() == DiffTag::Equal {
            continue;
        }
        let mut x = op.old_range();
        let mut y = op.new_range();
        while !x.is_empty() || !y.is_empty() {
            let i = x.start;
            let j = y.start;
            // A replacement can contain insertions next to edited bars. Prefer the
            // closest ordered match without allocating a quadratic alignment table.
            let pair = if !x.is_empty() && !y.is_empty() {
                similarity(&a[i], &b[j])
            } else {
                0
            };
            let left_only =
                y.is_empty() || (x.len() > y.len() && similarity(&a[i + 1], &b[j]) > pair);
            let right_only =
                x.is_empty() || (y.len() > x.len() && similarity(&a[i], &b[j + 1]) > pair);
            let l = (!right_only).then(|| &a[i]);
            let r = (!left_only).then(|| &b[j]);
            let kind = if left_only {
                DifferenceKind::LeftOnly
            } else if right_only {
                DifferenceKind::RightOnly
            } else {
                DifferenceKind::Modified
            };
            let staves = (0..left.staves.len().max(right.staves.len()))
                .filter(|k| l.and_then(|v| v.get(k)) != r.and_then(|v| v.get(k)))
                .collect::<Vec<_>>();
            if !right_only {
                x.start += 1;
            }
            if !left_only {
                y.start += 1;
            }
            let range = |n: usize| MeasureRange {
                start: n as u32 + 1,
                end: n as u32 + 1,
            };
            if let Some(last) = differences.last_mut().filter(|last| {
                last.kind == kind
                    && last.staves == staves
                    && last.left.end + u32::from(!right_only) == range(i).start
                    && last.right.end + u32::from(!left_only) == range(j).start
            }) {
                last.left.end = range(i).end;
                last.right.end = range(j).end;
            } else {
                differences.push(MeasureDifference {
                    kind,
                    left: range(i),
                    right: range(j),
                    staves,
                });
            }
        }
    }
    (
        if ca && cb {
            AnalysisStatus::Complete
        } else {
            AnalysisStatus::Partial
        },
        differences,
    )
}

/// Map only unambiguous, unchanged printed bars. An identical score may contain repeats,
/// but when material changes a duplicate motif alone is not a reliable anchor.
pub fn matching_measures(left: &ScoreIndex, right: &ScoreIndex) -> HashMap<u32, u32> {
    let (a, complete_a) = bars(left);
    let (b, complete_b) = bars(right);
    if !complete_a || !complete_b {
        return HashMap::new();
    }
    if a == b {
        return (1..=a.len() as u32).map(|n| (n, n)).collect();
    }
    let unique = |bars: Vec<Bar>| {
        let mut by_contents = HashMap::new();
        for (i, bar) in bars.into_iter().enumerate() {
            by_contents
                .entry(bar)
                .and_modify(|entry| *entry = None)
                .or_insert(Some(i as u32 + 1));
        }
        by_contents
    };
    let new = unique(b);
    unique(a)
        .into_iter()
        .filter_map(|(bar, old)| Some((old?, (*new.get(&bar)?)?)))
        .collect()
}
