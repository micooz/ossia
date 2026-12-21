use super::{index_with_syntax, StaffKind, Syntax, Token, TokenKind};
use std::collections::BTreeMap;

#[cfg(test)]
#[path = "../../tests/index/staccato.rs"]
mod tests;

/// Byte offsets of unplaced dots in generated voice groups where only one
/// voice contains music. The spare slots keep their polyphonic style even
/// when they contain just spacers. Leave hand-written voice choices intact.
pub fn automatic_staccatos(source: &str) -> Vec<usize> {
    if !source.contains("ossia-voice-") || !(source.contains(r"\staccato") || source.contains("-."))
    {
        return Vec::new();
    }
    let syntax = Syntax::new(source);
    let index = index_with_syntax(source, &syntax);
    if index.measure_count().is_err() {
        return Vec::new();
    }
    let tokens = &syntax.tokens;
    let mut positions = Vec::new();
    for staff in &index.staves {
        if staff.kind != StaffKind::Notation || staff.voices.len() < 2 {
            continue;
        }
        let mut bars = BTreeMap::<_, Vec<&[Token]>>::new();
        for voice in staff.voices.iter().filter_map(|name| index.voice(name)) {
            // Only the converter's segmented contexts have music fragments.
            if voice.music_fragments.is_empty() {
                continue;
            }
            for bar in &voice.measures {
                let start = tokens.partition_point(|t| t.byte_start < bar.span.byte_start);
                let end = tokens.partition_point(|t| t.byte_start < bar.span.byte_end);
                bars.entry(bar.measure_start)
                    .or_default()
                    .push(&tokens[start..end]);
            }
        }
        // A change of staff may add a real second voice at the destination.
        if let Some(moved) = index.display.by_staff.get(&staff.staff_index) {
            for bar in moved {
                bars.remove(&bar.measure_start);
            }
        }
        for voices in bars.values().filter(|voices| voices.len() > 1) {
            let mut active = voices.iter().filter(|voice| !spacers_only(voice));
            if let (Some(voice), None) = (active.next(), active.next()) {
                collect_dots(voice, &mut positions);
            }
        }
    }
    positions
}

fn voice_style(t: &Token) -> bool {
    matches!(
        t.command(),
        Some("voiceOne" | "voiceTwo" | "voiceThree" | "voiceFour")
    )
}

// Prove the whole branch is padding. Unrecognized pitches, nested music and
// visible rests must never disappear just because another beat is a skip.
fn spacers_only(voice: &[Token]) -> bool {
    let mut found = false;
    let mut i = 0;
    while let Some(t) = voice.get(i) {
        let remaining = &voice[i..];
        let starts = |pattern: &[&str]| {
            remaining
                .iter()
                .map(|t| t.raw.as_str())
                .take(pattern.len())
                .eq(pattern.iter().copied())
        };
        if i == 0 && voice_style(t) {
            i += 1;
        } else if starts(&[r"\revert", "Rest.staff", "-", "position"]) {
            i += 4;
        } else if t.command() == Some("ottava")
            && remaining.get(1).is_some_and(|value| {
                value
                    .raw
                    .strip_prefix('#')
                    .is_some_and(|n| n.parse::<i32>().is_ok())
            })
        {
            i += 2;
        } else if starts(&[r"\override", "NoteColumn.horizontal", "-", "shift", "="])
            && remaining
                .get(5)
                .is_some_and(|t| t.kind == TokenKind::Scheme)
            || starts(&[r"\once", r"\omit", "DynamicText", "<", ">"])
                && remaining
                    .get(5)
                    .and_then(Token::command)
                    .is_some_and(crate::pitch::dynamic_command)
        {
            i += 6;
        } else if t.kind == TokenKind::Skip || matches!(t.raw.as_str(), "s" | r"\skip") {
            found = true;
            i += 1;
            if voice.get(i).is_some_and(|t| t.kind == TokenKind::Num) {
                i += 1;
            }
            while voice.get(i).is_some_and(|t| t.kind == TokenKind::Star)
                && voice.get(i + 1).is_some_and(|t| t.kind == TokenKind::Num)
            {
                i += 2;
            }
        } else {
            return false;
        }
    }
    found
}

// Parse one attachment, including chained tweaks. The second result records
// an explicit side or callback; color and other visual tweaks do not set it.
pub(crate) fn staccato_suffix(tokens: &[Token], start: usize) -> Option<(usize, bool)> {
    let mut i = start;
    let mut directed = false;
    loop {
        let prefix = tokens.get(i)?.raw.as_str();
        if matches!(prefix, "^" | "_" | "-") {
            directed |= prefix != "-";
            i += 1;
        }
        let t = tokens.get(i)?;
        if matches!(t.raw.as_str(), r"-\tweak" | r"\tweak") {
            let key = tokens.get(i + 1)?.raw.as_str();
            directed |= matches!(key, "direction" | "Script.direction");
            // The lexer splits hyphenated property names, e.g. extra-offset.
            i += 2;
            while tokens.get(i)?.raw == "-" && tokens.get(i + 1)?.kind == TokenKind::Ident {
                i += 2;
            }
            i += 1;
        } else {
            return (matches!(
                t.raw.as_str(),
                r"\staccato" | r"-\staccato" | "-." | r"\staccatissimo" | r"-\staccatissimo"
            ) || (i > start && t.raw == "."))
                .then_some((i + 1, directed));
        }
    }
}

// Some written onsets have no MIDI pitch in the index. They still consume
// a one-time override. Do not turn them into ordinary semitone pitches.
fn opaque_onset(t: &Token) -> bool {
    if t.kind != TokenKind::Ident {
        return false;
    }
    let name = t
        .raw
        .trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ',' | '\'' | '!'));
    name == "q"
        || (matches!(name.as_bytes().first(), Some(b'a'..=b'g'))
            && matches!(&name[1..], "eh" | "ih" | "eseh" | "isih"))
}

fn collect_dots(voice: &[Token], positions: &mut Vec<usize>) {
    if !voice.first().is_some_and(voice_style)
        || voice.iter().skip(1).any(|t| {
            t.kind == TokenKind::Seq
                || voice_style(t)
                || matches!(t.command(), Some("oneVoice" | "change"))
        })
    {
        return;
    }
    let mut persistent = false;
    let mut once = false;
    let mut active = false;
    let mut i = 1;
    while let Some(t) = voice.get(i) {
        if matches!(t.command(), Some("override" | "revert"))
            && voice.get(i + 1).is_some_and(|key| {
                matches!(
                    key.raw.as_str(),
                    "Script.direction" | "Voice.Script.direction"
                )
            })
        {
            if voice[i - 1].command() == Some("once") {
                once = true;
            } else {
                persistent = t.command() == Some("override");
            }
        }
        if t.kind == TokenKind::ChordO {
            if voice.get(i + 1).is_some_and(|end| end.raw == ">") {
                i += 2;
                continue;
            }
            // Chord members share a single onset, including for a once override.
            while i < voice.len() && voice[i].kind != TokenKind::ChordC {
                i += 1;
            }
            if i == voice.len() {
                return;
            }
        }
        if matches!(
            t.kind,
            TokenKind::Note | TokenKind::Rest | TokenKind::Skip | TokenKind::ChordO
        ) || opaque_onset(t)
            || matches!(t.raw.as_str(), "r" | "R" | "s" | r"\skip")
        {
            active = std::mem::take(&mut once) || persistent;
        }
        if let Some((end, directed)) = staccato_suffix(voice, i) {
            // An opaque event may own a mark even without a recognized pitch.
            if std::mem::take(&mut once) {
                active = true;
            }
            if !active && !directed && !voice[end - 1].raw.ends_with("staccatissimo") {
                positions.push(t.byte_start);
            }
            i = end;
        } else {
            i += 1;
        }
    }
}
