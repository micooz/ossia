use crate::{tokenize, Mode, SourceMap, Token, TokenKind};
use ossia_types::LocationCapability;
use std::collections::HashSet;

use super::rhythm;
use super::VoiceRegion;

pub(crate) struct Syntax {
    pub(crate) tokens: Vec<Token>,
    pub(crate) close: Vec<Option<usize>>,
    pub(crate) depth: Vec<usize>,
    pub(crate) malformed: bool,
}

impl Syntax {
    pub(crate) fn new(source: &str) -> Self {
        let tokens: Vec<_> = tokenize(source)
            .into_iter()
            .filter(|t| !t.trivia())
            .collect();
        let mut close = vec![None; tokens.len()];
        let mut depth = vec![0; tokens.len()];
        let mut stack: Vec<usize> = Vec::new();
        let mut malformed = false;
        for (i, t) in tokens.iter().enumerate() {
            depth[i] = stack.len();
            if t.raw == "{" || t.raw == "<<" {
                stack.push(i);
            } else if t.raw == "}" || t.raw == ">>" {
                if let Some(open) = stack.pop() {
                    if (tokens[open].raw == "{") != (t.raw == "}") {
                        malformed = true;
                    } else {
                        close[open] = Some(i);
                    }
                } else {
                    malformed = true;
                }
            }
        }
        malformed |= !stack.is_empty();
        Self {
            tokens,
            close,
            depth,
            malformed,
        }
    }

    // Cross-voice arcs can use a separate voice with invisible anchors.
    // Hidden notes in a performing voice still represent real attacks.
    pub(super) fn note_events(&self) -> usize {
        let t = &self.tokens;
        let mut count = 0;
        let mut i = 0;
        while i < t.len() {
            if matches!(t[i].command(), Some("new" | "context"))
                && t.get(i + 1).is_some_and(|v| v.raw == "Voice")
            {
                if let Some(end) = self.silent_anchor_end(i) {
                    i = end + 1;
                    continue;
                }
            }
            if matches!(t[i].kind, TokenKind::Note | TokenKind::Drum) {
                count += 1;
            }
            i += 1;
        }
        count
    }

    fn silent_anchor_end(&self, start: usize) -> Option<usize> {
        let t = &self.tokens;
        let body = self.context_body(start, t.len())?;
        let end = self.close[body]?;
        let removed = t[start..body].windows(2).any(|pair| {
            pair[0].command() == Some("remove") && pair[1].raw.trim_matches('"') == "Note_performer"
        });
        (removed
            && t.get(body + 1)?.command() == Some("hideNotes")
            && !t[body..end]
                .iter()
                .any(|item| item.command() == Some("unHideNotes")))
        .then_some(end)
    }

    pub(crate) fn expression(&self, from: usize, limit: usize) -> Option<(usize, usize)> {
        let t = self.tokens.get(from)?;
        if t.raw == "{" || t.raw == "<<" {
            return self.close[from]
                .filter(|&c| c < limit)
                .map(|c| (from, c + 1));
        }
        if matches!(t.command(), Some("new" | "context")) {
            let body = self.context_body(from, limit)?;
            return self.expression(body, limit).map(|(_, end)| (from, end));
        }
        if matches!(
            t.command(),
            Some(
                "relative"
                    | "fixed"
                    | "absolute"
                    | "transpose"
                    | "chordmode"
                    | "notemode"
                    | "drummode"
                    | "drums"
                    | "lyricmode"
                    | "repeat"
            )
        ) {
            for j in from + 1..limit {
                if self.tokens[j].raw == "="
                    || self.tokens[j].raw == "}"
                    || self.tokens[j].raw == ">>"
                {
                    break;
                }
                if self.tokens[j].raw == "{" || self.tokens[j].raw == "<<" {
                    return self.close[j].filter(|&c| c < limit).map(|c| (j, c + 1));
                }
            }
            return None;
        }
        (t.kind == TokenKind::Cmd).then_some((from, from + 1))
    }

    /// Half-open token ranges for the direct branches of simultaneous music.
    pub(crate) fn branches(&self, open: usize) -> Option<Vec<(usize, usize)>> {
        let end = self.close[open]?;
        let mut start = open + 1;
        let mut ranges = Vec::new();
        for i in open + 1..end {
            if self.depth[i] == self.depth[open] + 1 && self.tokens[i].command() == Some("\\") {
                if i == start {
                    return None;
                }
                ranges.push((start, i));
                start = i + 1;
            }
        }
        if start == end {
            return None;
        }
        if !ranges.is_empty() {
            ranges.push((start, end));
            return Some(ranges);
        }
        // Without voice separators each top-level expression runs in parallel.
        // Skip its entire body so sequential groups inside it stay in one voice.
        while start < end {
            let token = &self.tokens[start];
            let next = match token.kind {
                TokenKind::Note | TokenKind::Drum | TokenKind::Skip | TokenKind::Rest => start + 1,
                TokenKind::ChordO => {
                    start
                        + 1
                        + self.tokens[start..end]
                            .iter()
                            .position(|t| t.kind == TokenKind::ChordC)?
                }
                _ => {
                    let (_, next) = self.expression(start, end)?;
                    if next == start + 1 {
                        return None;
                    }
                    next
                }
            };
            ranges.push((start, next));
            start = next;
        }
        Some(ranges)
    }

    pub(crate) fn context_body(&self, from: usize, limit: usize) -> Option<usize> {
        let mut body = from.checked_add(2)?;
        if self.tokens.get(body).is_some_and(|token| token.raw == "=") {
            body = body.checked_add(2)?;
        }
        if self.tokens.get(body).and_then(Token::command) == Some("with") {
            body = self.expression(body + 1, limit)?.1;
        }
        (body < limit).then_some(body)
    }
}

#[derive(Clone)]
pub(crate) struct Assignment {
    pub(crate) name: String,
    pub(crate) start: usize,
    pub(crate) rhs: usize,
    pub(crate) open: usize,
    pub(crate) end: usize,
}

pub(crate) fn unsupported_token(t: &Token) -> bool {
    matches!(
        t.command(),
        Some("chordmode" | "repeat" | "unfoldRepeats" | "relative-includes" | "lyricmode")
    ) || (t.kind == TokenKind::Scheme
        && (t.raw.starts_with("#(")
            || t.raw.starts_with("$(")
            || t.raw.starts_with("#{")
            || t.raw.starts_with("#'(")))
}

pub(crate) fn region(
    source: &str,
    name: String,
    range: std::ops::Range<usize>,
    rhs: usize,
    open: usize,
    syntax: &Syntax,
    decorations: &HashSet<String>,
) -> VoiceRegion {
    let std::ops::Range { start, end } = range;
    let map = SourceMap::new(source);
    let tokens = &syntax.tokens;
    let byte_end = tokens[end - 1].byte_end;
    let span = map.span(tokens[start].byte_start, byte_end).unwrap();
    let music_span = map.span(tokens[rhs].byte_start, byte_end).unwrap();
    let body_start = if tokens[open].raw == "{" {
        tokens[open].byte_end
    } else {
        tokens[open].byte_start
    };
    let body_end = if tokens[end - 1].raw == "}" {
        tokens[end - 1].byte_start
    } else {
        byte_end
    };
    let drums = tokens[rhs..end].iter().any(|t| t.kind == TokenKind::Drum);
    let mut repeat_boundaries = RepeatBoundaries::default();
    let mut reason = None;
    for i in rhs..end {
        let token = &tokens[i];
        if token.mode == Mode::Text || !unsupported_token(token) {
            continue;
        }
        if token.command() == Some("repeat") {
            if let Some((start, close)) = volta_body(syntax, i, end) {
                repeat_boundaries.starts.insert(tokens[start].byte_end);
                repeat_boundaries.ends.insert(tokens[close].byte_start);
                continue;
            }
        }
        reason.get_or_insert_with(|| format!("unsupported music structure: {}", token.raw));
    }
    if (rhs..end).any(|i| {
        let t = &tokens[i];
        t.mode != Mode::Text
            && t.command().is_some_and(|cmd| {
                !(crate::pitch::known_command(cmd)
                    || matches!(
                        cmd,
                        "markup"
                            | "normal-text"
                            | "concat"
                            | "compressMMRests"
                            | "notemode"
                            | "skip"
                            | "repeat"
                            | "grace"
                            | "acciaccatura"
                            | "appoggiatura"
                            | "slashedGrace"
                    )
                    || (i > rhs
                        && tokens[i - 1].command() == Some("markup")
                        && crate::lexer::text_command(cmd)
                        && tokens
                            .get(i + 1)
                            .is_some_and(|arg| arg.kind == TokenKind::String))
                    || crate::pitch::safe_stem_direction_alias(source, cmd)
                    || decorations.contains(cmd))
            })
    }) {
        reason.get_or_insert("unresolved music command or variable".into());
    }
    let mut measure_groups = Vec::new();
    let base_depth = syntax.depth[open].saturating_add(1);
    let simultaneous =
        (open + 1..end - 1).find(|&i| tokens[i].raw == "<<" && syntax.depth[i] == base_depth);
    // A temporary split shares the surrounding bar. Only a standalone
    // parallel expression has independently numbered branches.
    let is_boundary = |t: &Token| t.kind == TokenKind::Bar || t.command() == Some("bar");
    let standalone = simultaneous.filter(|&seq| {
        let Some(close) = syntax.close[seq] else {
            return true;
        };
        // A single outer bar check can close unequal parallel branches.
        // The shorter branches need not fill the measure on their own.
        if tokens[close + 1..end - 1].iter().any(is_boundary)
            && !tokens[seq + 1..close].iter().any(is_boundary)
        {
            return false;
        }
        tokens[open + 1..seq]
            .iter()
            .chain(&tokens[close + 1..end - 1])
            .all(|token| !is_music_event(token))
    });
    if let Some(seq) = standalone {
        if let Some(branches) = syntax.branches(seq) {
            for (start, end) in branches {
                let Some((body_start, body_end)) = expression_body(tokens, syntax, start, end)
                else {
                    reason.get_or_insert(
                        "simultaneous music branch is not a music expression".into(),
                    );
                    break;
                };
                let (measures, branch_reason) = parse_measure_body(
                    source,
                    body_start,
                    body_end,
                    &map,
                    &repeat_boundaries,
                    drums,
                );
                if let Some(branch_reason) = branch_reason {
                    reason.get_or_insert(branch_reason);
                }
                measure_groups.push(measures);
            }
        } else {
            reason.get_or_insert("unsupported simultaneous music branches".into());
        }
        if measure_groups.is_empty() {
            measure_groups.push(Vec::new());
        }
    } else {
        // Counting bar checks in parallel branches serially would shift every
        // subsequent measure. Require outer boundaries for inline splits.
        if (open + 1..end - 1)
            .filter(|&i| syntax.depth[i] == base_depth && tokens[i].raw == "<<")
            .any(|i| {
                syntax.close[i].is_none_or(|close| tokens[i + 1..close].iter().any(is_boundary))
            })
        {
            reason.get_or_insert("nested measure boundaries in inline simultaneous music".into());
        }
        let (measures, body_reason) = parse_measure_body(
            source,
            body_start,
            body_end,
            &map,
            &repeat_boundaries,
            drums,
        );
        if let Some(body_reason) = body_reason {
            reason.get_or_insert(body_reason);
        }
        measure_groups.push(measures);
    }
    if reason.is_some() {
        measure_groups.iter_mut().for_each(Vec::clear);
    }
    let measures = measure_groups.iter().flatten().cloned().collect();
    VoiceRegion {
        name,
        span,
        music_span,
        music_fragments: Vec::new(),
        measures,
        measure_groups,
        capability: if reason.is_some() {
            LocationCapability::AnchorOnly
        } else {
            LocationCapability::Measure
        },
        reason,
    }
}

#[derive(Default)]
struct RepeatBoundaries {
    starts: HashSet<usize>,
    ends: HashSet<usize>,
}

fn volta_body(syntax: &Syntax, repeat: usize, limit: usize) -> Option<(usize, usize)> {
    let start = repeat + 3;
    let [kind, count, open] = syntax.tokens.get(repeat + 1..=start)? else {
        return None;
    };
    if !matches!(kind.raw.as_str(), "volta" | "\"volta\"")
        || count.raw.parse::<u32>().ok()? < 2
        || open.raw != "{"
    {
        return None;
    }
    let close = syntax.close[start].filter(|close| *close < limit)?;
    // Folded sections use explicit bar checks to establish their internal boundaries.
    syntax.tokens[start + 1..close]
        .iter()
        .enumerate()
        .any(|(i, token)| {
            token.kind == TokenKind::Bar && syntax.depth[start + 1 + i] == syntax.depth[start] + 1
        })
        .then_some((start, close))
}

fn expression_body(
    tokens: &[Token],
    syntax: &Syntax,
    start: usize,
    end: usize,
) -> Option<(usize, usize)> {
    let first = (start..end).find(|&i| !tokens[i].trivia())?;
    let last = (start..end).rev().find(|&i| !tokens[i].trivia())?;
    if tokens[first].raw == "{" && tokens[last].raw == "}" {
        if syntax.close[first] != Some(last) {
            return None;
        }
        return Some((tokens[first].byte_end, tokens[last].byte_start));
    }
    Some((tokens[first].byte_start, tokens[last].byte_end))
}

fn is_music_event(t: &Token) -> bool {
    t.mode == Mode::Music
        && matches!(
            t.kind,
            TokenKind::Note
                | TokenKind::Drum
                | TokenKind::Rest
                | TokenKind::Skip
                | TokenKind::ChordO
        )
}

fn parse_measure_body(
    source: &str,
    body_start: usize,
    body_end: usize,
    map: &SourceMap<'_>,
    repeats: &RepeatBoundaries,
    drums: bool,
) -> (Vec<super::Measure>, Option<String>) {
    let body = &source[body_start..body_end];
    let events = crate::lexer::tokenize_music(&format!("{{ {body} }}"), drums);
    let mut measures: Vec<super::Measure> = Vec::new();
    let mut reason = None;
    let mut from = body_start;
    let mut next = 1u32;
    // The temporary brace puts plain inline context bodies into music mode. Offsets shift by two bytes.
    let mut has_music = false;
    let mut trailing_music = false;
    let mut marked = HashSet::new();
    let has_pickup = events
        .iter()
        .any(|token| token.command() == Some("partial"));
    let mut marker_offset = None;
    for (index, t) in events.iter().enumerate() {
        if t.byte_start < 2 || t.byte_end > body.len() + 2 {
            continue;
        }
        let token_start = body_start + t.byte_start - 2;
        let token_end = body_start + t.byte_end - 2;
        if repeats.starts.contains(&token_end) {
            if has_music {
                reason.get_or_insert("repeat starts without an explicit measure boundary".into());
            } else {
                from = token_end;
            }
        }
        let closes_repeat = repeats.ends.contains(&token_start);
        if closes_repeat
            && has_music
            && rhythm::fits_in_one_measure(&events[..index], from - body_start + 2) != Some(true)
        {
            reason.get_or_insert("repeat ends without a reliable measure boundary".into());
        }
        if is_music_event(t) {
            has_music = true;
            trailing_music = true;
        }
        // Printed numbers can be repeated or offset by a pickup in folded music.
        if t.kind == TokenKind::Comment && t.mode == Mode::Music && repeats.starts.is_empty() {
            let marker = t.raw.strip_prefix('%').unwrap_or("").trim();
            if !marker.is_empty()
                && marker.bytes().all(|b| b.is_ascii_digit())
                && marker.parse::<u32>().is_err()
            {
                reason.get_or_insert("measure marker exceeds supported range".into());
            }
            if let Some(n) = t
                .raw
                .strip_prefix('%')
                .and_then(|s| s.trim().parse::<u32>().ok())
            {
                if let Some(last) = measures.last_mut() {
                    let offset = *marker_offset.get_or_insert_with(|| {
                        u32::from(has_pickup && n.checked_add(1) == Some(last.measure_start))
                    });
                    let Some(n) = n.checked_add(offset) else {
                        reason.get_or_insert("measure marker exceeds supported range".into());
                        continue;
                    };
                    if n < last.measure_start {
                        reason.get_or_insert("non-monotonic measure marker".into());
                    } else {
                        last.measure_end = n;
                        next = n.saturating_add(1);
                        marked.insert(last.span.byte_start);
                        let end = body_start + t.byte_end - 2;
                        last.span = map.span(last.span.byte_start, end).unwrap();
                        from = end;
                    }
                }
            }
        }
        let boundary = if closes_repeat {
            Some(t.byte_start)
        } else if t.kind == TokenKind::Bar && t.mode == Mode::Music {
            Some(t.byte_end)
        } else if t.command() == Some("bar") && t.mode != Mode::Text {
            Some(
                events[index + 1..]
                    .iter()
                    .find(|next| !next.trivia())
                    .map_or(t.byte_end, |next| next.byte_end),
            )
        } else {
            None
        };
        if let Some(boundary) = boundary.filter(|_| has_music) {
            let to = body_start + boundary - 2;
            measures.push(super::Measure {
                measure_start: next,
                measure_end: next,
                span: map.span(from, to).unwrap(),
            });
            next = next.saturating_add(1);
            from = to;
            trailing_music = false;
            has_music = false;
        }
        if closes_repeat {
            from = token_end;
        }
    }
    if trailing_music && has_music {
        if let Some(boundaries) = rhythm::implicit_measure_boundaries(&events, body_start, from) {
            for boundary in boundaries {
                measures.push(super::Measure {
                    measure_start: next,
                    measure_end: next,
                    span: map.span(from, boundary).unwrap(),
                });
                next = next.saturating_add(1);
                from = boundary;
            }
            trailing_music = false;
        }
    }
    if measures.is_empty() || trailing_music {
        reason.get_or_insert("music without explicit complete measure boundaries".into());
    }
    let measures = expand_scaled_measures(&events, body_start, map, measures, &marked)
        .unwrap_or_else(|| {
            reason.get_or_insert("ambiguous multiplied rest or skip".into());
            Vec::new()
        });
    (measures, reason)
}

fn expand_scaled_measures(
    events: &[Token],
    body_start: usize,
    map: &SourceMap<'_>,
    measures: Vec<super::Measure>,
    marked: &HashSet<usize>,
) -> Option<Vec<super::Measure>> {
    let tokens = events.iter().filter(|t| !t.trivia()).collect::<Vec<_>>();
    let scaled = tokens
        .windows(2)
        .filter(|w| {
            matches!(w[0].kind, TokenKind::Rest | TokenKind::Skip)
                && w[0].mode == Mode::Music
                && w[1].kind == TokenKind::Star
        })
        .map(|w| w[0].byte_start)
        .collect::<Vec<_>>();
    if scaled.is_empty() {
        return Some(measures);
    }
    let mut result = Vec::new();
    let mut next = 1u32;
    for measure in measures {
        let mut from = measure.span.byte_start;
        let to = measure.span.byte_end;
        let start = from - body_start + 2;
        let end = to - body_start + 2;
        let scaled_here = scaled
            .get(scaled.partition_point(|byte| *byte < start))
            .is_some_and(|byte| *byte < end);
        if scaled_here && !marked.contains(&from) {
            for (boundary, count) in rhythm::scaled_measure_boundaries(events, start, end)? {
                let boundary = body_start + boundary - 2;
                let last = next.checked_add(count - 1)?;
                result.push(super::Measure {
                    measure_start: next,
                    measure_end: last,
                    span: map.span(from, boundary).ok()?,
                });
                next = last.checked_add(1)?;
                from = boundary;
            }
        } else {
            let last = if marked.contains(&from) {
                measure.measure_end
            } else {
                next
            };
            if last < next {
                return None;
            }
            result.push(super::Measure {
                measure_start: next,
                measure_end: last,
                span: measure.span,
            });
            next = last.checked_add(1)?;
        }
    }
    Some(result)
}
