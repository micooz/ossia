use super::{unsupported_token, Measure, StaffVoices, Syntax, VoiceRegion};
use crate::{SourceMap, TokenKind};
use ossia_types::{LocationCapability, SourceSpan};
use std::collections::{BTreeMap, HashMap, HashSet};

// Converted measures have an explicit staff-level bar after the parallel
// music and directions branches. MusicXML can leave a single voice unnamed.
pub(super) fn voices(
    source: &str,
    syntax: &Syntax,
    open: usize,
    end: usize,
    staff: usize,
) -> Option<(Vec<VoiceRegion>, Vec<u32>)> {
    let t = &syntax.tokens;
    // Generated ensemble MIDI wraps the sequential staff in parallel
    // instrument and pedal voices. Only unwrap those silent controls.
    let (open, end) = if t[open].raw == "<<" {
        let mut at = open + 1;
        while t.get(at)?.command() == Some("new")
            && t.get(at + 1)?.raw == "Voice"
            && t.get(at + 2)?.raw == "{"
        {
            let close = syntax.close[at + 2]?;
            if t[at + 3..close].iter().any(|token| {
                matches!(
                    token.kind,
                    TokenKind::Note | TokenKind::Drum | TokenKind::Rest | TokenKind::Scheme
                ) || token
                    .command()
                    .is_some_and(|cmd| !matches!(cmd, "set" | "omit" | "sustainOn" | "sustainOff"))
            }) {
                return None;
            }
            at = close + 1;
        }
        if at == open + 1 || syntax.close[at]? != end - 2 {
            return None;
        }
        (at, end - 1)
    } else {
        (open, end)
    };
    if t[open].raw != "{" {
        return None;
    }
    let base = syntax.depth[open] + 1;
    let map = SourceMap::new(source);
    let mut by_name: BTreeMap<String, Vec<(u32, SourceSpan, SourceSpan)>> = BTreeMap::new();
    let mut used = HashSet::new();
    let mut number = 1u32;
    let mut segment_count = 0;
    let mut context_parent = None;
    let mut stack: Vec<usize> = Vec::new();
    let mut timing_only = Vec::new();
    let mut has_skip = false;
    // The scan only moves forward. Keep the end of the current directions
    // expression instead of searching all preceding bars for every markup.
    let mut directions_end = 0;
    let mut repeats = Vec::new();
    let mut position = open + 1;
    while position < end - 1 {
        if t[position].command() == Some("addlyrics") {
            let (_, limit) = syntax.expression(position + 1, end)?;
            position = limit;
            continue;
        }
        if t[position].command() == Some("repeat") {
            if syntax.depth[position] != base
                || !repeats.is_empty()
                || t.get(position + 1)?.raw != "volta"
                || t.get(position + 2)?
                    .raw
                    .parse::<u32>()
                    .ok()
                    .filter(|count| *count > 0)
                    .is_none()
                || t.get(position + 3)?.raw != "{"
            {
                return None;
            }
            repeats.push(syntax.close[position + 3]?);
            position += 3;
            continue;
        }
        if repeats.last() == Some(&position) {
            if segment_count > 0 {
                number = number.checked_add(1)?;
                has_skip = false;
                segment_count = 0;
                context_parent = None;
                used.clear();
            }
            repeats.pop();
        }
        // A braced markup in a directions voice is display data. Its
        // commands and quoted meter lists do not advance the music cursor.
        if position < directions_end && t[position].command() == Some("markup") {
            let mut body = position + 1;
            while matches!(t.get(body)?.command(), Some("vcenter" | "line" | "concat")) {
                body += 1;
            }
            if t.get(body)?.raw == "{" {
                let close = syntax.close[body]?;
                if close >= directions_end {
                    return None;
                }
                position = close + 1;
                continue;
            }
        }
        if unsupported_token(&t[position]) {
            return None;
        }
        if matches!(
            t[position].command(),
            Some("relative" | "transpose" | "times" | "tuplet" | "change")
        ) {
            return None;
        }
        if t[position].command().is_some_and(|cmd| {
            !crate::pitch::known_command(cmd)
                && !matches!(cmd, "new" | "context" | "with" | "markup")
        }) {
            return None;
        }
        if syntax.depth[position] == base + repeats.len() && t[position].command() == Some("bar") {
            if segment_count == 0 {
                if !has_skip {
                    return None;
                }
                timing_only.push(number);
            }
            has_skip = false;
            if t.get(position + 1)?.kind != TokenKind::String {
                return None;
            }
            number = number.checked_add(1)?;
            segment_count = 0;
            context_parent = None;
            used.clear();
            position += 2;
            continue;
        }
        if t[position].command() == Some("new")
            && t.get(position + 1)
                .is_some_and(|token| matches!(token.raw.as_str(), "Voice" | "DrumVoice"))
        {
            let body = syntax.context_body(position, end)?;
            let (_, limit) = syntax.expression(body, end)?;
            directions_end = directions_end.max(limit);
        }
        let named = t[position].command() == Some("context")
            && t.get(position + 1)
                .is_some_and(|x| matches!(x.raw.as_str(), "Voice" | "DrumVoice"))
            && t.get(position + 2).is_some_and(|x| x.raw == "=");
        let anonymous = t[position].raw == "{"
            && syntax.depth[position] == base + repeats.len() + 1
            && anonymous_music(syntax, position);
        if named || anonymous {
            let (label, body) = if named {
                let label = t.get(position + 3)?.raw.trim_matches('"');
                let body = syntax.context_body(position, end)?;
                // A directions voice can be shared across bars for pedal events.
                if label
                    .strip_prefix("ossia-directions-")
                    .is_some_and(|id| id.parse::<usize>().is_ok())
                {
                    let (_, limit) = syntax.expression(body, end)?;
                    directions_end = directions_end.max(limit);
                    position = body;
                    continue;
                }
                if !label.starts_with("ossia-voice-") {
                    return None;
                }
                (label, body)
            } else {
                ("implicit", position)
            };
            let (brace, limit) = syntax.expression(body, end)?;
            if brace != body || t[brace].raw != "{" {
                return None;
            }
            let parent = *stack.last()?;
            if let Some(previous) = context_parent {
                if parent != previous || t[parent].raw != "<<" {
                    return None;
                }
            }
            context_parent = Some(parent);
            if !used.insert(label.to_owned()) {
                return None;
            }
            if t[brace + 1..limit - 1].iter().any(|token| {
                (unsupported_token(token) && !literal_pair(token))
                    || token.command().is_some_and(|cmd| {
                        cmd == "bar"
                            || (!crate::pitch::known_command(cmd)
                                && !matches!(
                                    cmd,
                                    "markup"
                                        | "grace"
                                        | "acciaccatura"
                                        | "appoggiatura"
                                        | "slashedGrace"
                                ))
                    })
            }) {
                return None;
            }
            let span = map.span(t[brace].byte_start, t[limit - 1].byte_end).ok()?;
            let measure_span = map.span(t[brace].byte_end, t[limit - 1].byte_start).ok()?;
            by_name
                .entry(label.to_owned())
                .or_default()
                .push((number, span, measure_span));
            segment_count += 1;
            position = limit;
            continue;
        }
        if t[position].kind == TokenKind::ChordO
            && position < directions_end
            && t.get(position + 1)
                .is_some_and(|next| next.kind == TokenKind::ChordC)
        {
            position += 2;
            continue;
        }
        if matches!(
            t[position].kind,
            TokenKind::Note | TokenKind::Drum | TokenKind::Rest | TokenKind::ChordO
        ) {
            return None;
        }
        if t[position].kind == TokenKind::Skip || t[position].command() == Some("skip") {
            if position >= directions_end {
                return None;
            }
            has_skip = true;
        }
        if t[position].raw == "{" || t[position].raw == "<<" {
            stack.push(position);
        } else if t[position].raw == "}" || t[position].raw == ">>" {
            stack.pop()?;
        }
        position += 1;
    }
    if segment_count != 0 || number == 1 || by_name.is_empty() || !repeats.is_empty() {
        return None;
    }
    Some((
        by_name
            .into_iter()
            .map(|(label, fragments)| {
                let music_fragments: Vec<_> = fragments.iter().map(|(_, span, _)| *span).collect();
                let measures: Vec<_> = fragments
                    .into_iter()
                    .map(|(n, _, span)| Measure {
                        measure_start: n,
                        measure_end: n,
                        span,
                    })
                    .collect();
                let first = music_fragments[0];
                let last = *music_fragments.last().unwrap();
                VoiceRegion {
                    name: format!("@segmented:{staff}:{label}"),
                    span: map.span(first.byte_start, last.byte_end).unwrap(),
                    music_span: first,
                    music_fragments,
                    measure_groups: vec![measures.clone()],
                    measures,
                    capability: LocationCapability::Measure,
                    reason: None,
                }
            })
            .collect(),
        timing_only,
    ))
}

// Accept only a single sequential music branch followed by a directions
// voice. The main scan still checks that the latter contains no notes.
fn anonymous_music(syntax: &Syntax, open: usize) -> bool {
    let t = &syntax.tokens;
    if t[open - 1].raw != "<<" {
        return false;
    }
    let Some(close) = syntax.close[open] else {
        return false;
    };
    let next = close + 1;
    t.get(next).and_then(crate::Token::command) == Some("new")
        && t.get(next + 1).is_some_and(|v| v.raw == "Voice")
        && t.get(next + 2).is_some_and(|v| v.raw == "{")
        && syntax.close[next + 2].is_some_and(|end| Some(end + 1) == syntax.close[open - 1])
        && !t[open + 1..close].iter().any(|v| {
            v.kind == TokenKind::Bar
                || v.raw == "<<"
                || matches!(v.command(), Some("context" | "new"))
        })
        && t[open + 1..close].iter().any(|v| {
            matches!(
                v.kind,
                TokenKind::Note | TokenKind::Drum | TokenKind::Rest | TokenKind::Skip
            )
        })
}

// Keep a logical voice intact for pitch analysis, ties and playback. Only
// staff-wide selections follow the notes to their printed staff.
#[derive(Debug, Clone, Default)]
pub(super) struct DisplaySpans {
    pub split: HashSet<usize>,
    pub by_staff: HashMap<usize, Vec<Measure>>,
}

// A converted voice can move to a sibling staff and back within its measure.
// Resolve targets after walking the score, since the sibling may be declared later.
pub(super) fn display_spans(
    source: &str,
    syntax: &Syntax,
    voices: &[VoiceRegion],
    staves: &[StaffVoices],
    timing_only: &[(usize, u32)],
) -> Option<DisplaySpans> {
    let mut display = DisplaySpans::default();
    let tokens = &syntax.tokens;
    if !tokens.iter().any(|t| t.command() == Some("change")) {
        return timing_only.is_empty().then_some(display);
    }
    let map = SourceMap::new(source);
    let segmented: HashMap<_, _> = voices
        .iter()
        .filter(|v| !v.music_fragments.is_empty())
        .map(|v| (&v.name, v))
        .collect();
    for home in staves {
        for voice in home.voices.iter().filter_map(|name| segmented.get(name)) {
            for measure in &voice.measures {
                display.split_measure(&map, syntax, measure, home, staves)?;
            }
        }
    }
    // A timing skip in the control voice provides no selectable music.
    // Require a real source span arriving from another staff for every such bar.
    for &(staff, number) in timing_only {
        if !display
            .by_staff
            .get(&staff)?
            .iter()
            .any(|m| m.measure_start == number)
        {
            return None;
        }
    }
    Some(display)
}

impl DisplaySpans {
    fn split_measure(
        &mut self,
        map: &SourceMap<'_>,
        syntax: &Syntax,
        measure: &Measure,
        home: &StaffVoices,
        staves: &[StaffVoices],
    ) -> Option<()> {
        let tokens = &syntax.tokens;
        let start = tokens.partition_point(|t| t.byte_start < measure.span.byte_start);
        let end = tokens.partition_point(|t| t.byte_start < measure.span.byte_end);
        if !tokens[start..end]
            .iter()
            .any(|t| t.command() == Some("change"))
        {
            return Some(());
        }
        let group = home.piano_group?;
        self.split.insert(measure.span.byte_start);
        let mut staff = home;
        let mut from = start;
        let mut tuplets = Vec::new();
        for i in start..=end {
            // Tuplets preserve sequential order. Keep their braces out of the
            // separate selection spans and reject changes in other nested music.
            let change = i < end && tokens[i].command() == Some("change");
            let open = i < end && matches!(tokens[i].command(), Some("tuplet" | "times"));
            let close = tuplets.last() == Some(&i);
            if i < end && !change && !open && !close {
                continue;
            }
            // Voice setup can precede a move before the first rhythmic event.
            // It must not create a selection of its own on the home staff.
            if from < i
                && tokens[from..i].iter().any(|t| {
                    matches!(
                        t.kind,
                        TokenKind::Note | TokenKind::Drum | TokenKind::Rest | TokenKind::Skip
                    ) || t.command() == Some("skip")
                })
            {
                let span = map
                    .span(tokens[from].byte_start, tokens[i - 1].byte_end)
                    .ok()?;
                self.by_staff
                    .entry(staff.staff_index)
                    .or_default()
                    .push(Measure {
                        span,
                        ..measure.clone()
                    });
            }
            if i == end {
                break;
            }
            if close {
                tuplets.pop();
                from = i + 1;
                continue;
            }
            if syntax.depth[i] != syntax.depth[start] + tuplets.len() {
                return None;
            }
            if open {
                let brace = i + 2;
                if brace >= end || tokens[i + 1].kind != TokenKind::Num || tokens[brace].raw != "{"
                {
                    return None;
                }
                tuplets.push(syntax.close[brace].filter(|&close| close < end)?);
                from = brace + 1;
                continue;
            }
            if i + 3 >= end
                || tokens[i + 1].raw != "Staff"
                || tokens[i + 2].raw != "="
                || !matches!(tokens[i + 3].kind, TokenKind::Ident | TokenKind::String)
            {
                return None;
            }
            let label = tokens[i + 3].raw.trim_matches('"');
            let mut targets = staves
                .iter()
                .filter(|s| s.piano_group == Some(group) && s.label.as_deref() == Some(label));
            staff = targets.next()?;
            if targets.next().is_some() {
                return None;
            }
            from = i + 4;
        }
        (staff.staff_index == home.staff_index).then_some(())
    }
}

#[cfg(test)]
#[path = "../../tests/index/segmented.rs"]
mod tests;

// A quoted numeric pair such as an extra-offset is inert. Keep computed
// values and embedded music opaque to the segmented voice index.
fn literal_pair(token: &crate::Token) -> bool {
    let Some(pair) = token
        .raw
        .strip_prefix("#'(")
        .and_then(|s| s.strip_suffix(')'))
    else {
        return false;
    };
    let mut fields = pair.split_whitespace();
    let number = |field: &str| field.parse::<f64>().is_ok_and(f64::is_finite);
    fields.next().is_some_and(number)
        && fields.next() == Some(".")
        && fields.next().is_some_and(number)
        && fields.next().is_none()
}
