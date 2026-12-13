use super::{unsupported_token, Measure, Syntax, VoiceRegion};
use crate::{SourceMap, TokenKind};
use ossia_types::{LocationCapability, SourceSpan};
use std::collections::{BTreeMap, HashSet};

// music21 emits one named Voice expression per measure and uses an explicit
// staff-level bar after each parallel group. Refuse other structures rather than
// inferring a measure timeline from an arbitrary sequence of contexts.
pub(super) fn voices(
    source: &str,
    syntax: &Syntax,
    open: usize,
    end: usize,
    staff: usize,
) -> Option<Vec<VoiceRegion>> {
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
    let mut metadata_voices = Vec::new();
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
                segment_count = 0;
                context_parent = None;
                used.clear();
            }
            repeats.pop();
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
            if segment_count == 0 || t.get(position + 1)?.kind != TokenKind::String {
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
            metadata_voices.push(body..limit);
        }
        if t[position].command() == Some("context")
            && t.get(position + 1)
                .is_some_and(|x| matches!(x.raw.as_str(), "Voice" | "DrumVoice"))
            && t.get(position + 2).is_some_and(|x| x.raw == "=")
        {
            let parent = *stack.last()?;
            if let Some(previous) = context_parent {
                if parent != previous || t[parent].raw != "<<" {
                    return None;
                }
            }
            context_parent = Some(parent);
            let label = t.get(position + 3)?.raw.trim_matches('"');
            if !label.starts_with("ossia-voice-") || !used.insert(label.to_owned()) {
                return None;
            }
            let body = syntax.context_body(position, end)?;
            let (brace, limit) = syntax.expression(body, end)?;
            if brace != body || t[brace].raw != "{" {
                return None;
            }
            if t[brace + 1..limit - 1].iter().any(|token| {
                unsupported_token(token)
                    || token.command().is_some_and(|cmd| {
                        matches!(cmd, "bar" | "change")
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
            && metadata_voices
                .iter()
                .any(|range| range.contains(&position))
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
        if (t[position].kind == TokenKind::Skip || t[position].command() == Some("skip"))
            && !metadata_voices
                .iter()
                .any(|range| range.contains(&position))
        {
            return None;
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
    Some(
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
                    name: format!("@music21:{staff}:{label}"),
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
    )
}
