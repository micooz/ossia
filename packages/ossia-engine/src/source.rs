use crate::failure;
use ossia_score::SourceMap;
use ossia_types::{AppError, ErrorCode, InputFormat, RenderFormat};
use std::{ops::Range, path::Path};

#[cfg(test)]
#[path = "../tests/source.rs"]
mod tests;

#[derive(Debug, Clone)]
struct Lexeme {
    raw: String,
    range: Range<usize>,
}

mod interaction;
mod scanner;
mod scores;
mod svg;
mod version;
use scanner::scan;
pub(crate) use svg::{normalize_svg_colors, svg_normalizer};
pub(crate) use version::check_version;

/// Static single-file validation is a dependency boundary, not a Scheme sandbox.
pub(crate) fn validate(source: &str, engine_root: &Path, version: &str) -> Result<(), AppError> {
    let tokens = match scan(source) {
        Ok(tokens) => tokens,
        Err(error @ scanner::ScanError::RestrictedCommand(_)) => return Err(error.into_app_error()),
        // Syntax failures remain repairable; use the lossless lexer for literal dependencies.
        Err(_) => ossia_score::tokenize(source)
            .into_iter()
            .filter(|t| {
                !matches!(
                    t.kind,
                    ossia_score::TokenKind::Ws | ossia_score::TokenKind::Comment
                )
            })
            .map(|t| Lexeme {
                raw: t.raw,
                range: t.byte_start..t.byte_end,
            })
            .collect(),
    };
    for (i, token) in tokens.iter().enumerate() {
        if token.raw == "\\include" {
            let value = tokens
                .get(i + 1)
                .ok_or_else(|| AppError::unsupported("dynamic or incomplete include"))?;
            let Some(name) = value
                .raw
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
            else {
                return Err(AppError::unsupported("dynamic include is not supported"));
            };
            let standard = engine_root.join("share/lilypond").join(version).join("ly");
            let file = crate::cache::confined(&standard, name)
                .map_err(|_| AppError::unsupported("external include is not supported"))?;
            if !file.is_file() {
                return Err(AppError::unsupported(
                    "include is not an engine standard-library file",
                ));
            }
        }
        if matches!(
            token.raw.as_str(),
            "\\epsfile" | "\\image" | "\\include-string" | "\\verbatim-file"
        ) {
            return Err(AppError::unsupported(
                "external file dependency is not supported",
            ));
        }
    }
    Ok(())
}

pub(crate) fn strip_musicxml_source_paths(input: &[u8]) -> Vec<u8> {
    let Ok(text) = std::str::from_utf8(input) else {
        return input.to_vec();
    };
    static SOURCE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static SOURCE_FILE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let source = SOURCE.get_or_init(|| {
        regex::Regex::new(r"(?s)<source>.*?</source>\s*").expect("valid source element regex")
    });
    let source_file = SOURCE_FILE.get_or_init(|| {
        regex::Regex::new(
            r#"(?s)<miscellaneous-field\b[^>]*\bname\s*=\s*"source-file"[^>]*>.*?</miscellaneous-field>\s*"#,
        )
        .expect("valid source-file field regex")
    });
    let without_source = source.replace_all(text, "");
    source_file
        .replace_all(&without_source, "")
        .into_owned()
        .into_bytes()
}

#[derive(Debug)]
struct Edit {
    range: Range<usize>,
    replacement: String,
    maps_to_original: bool,
}

#[derive(Debug)]
pub(crate) struct Derived {
    pub text: String,
    // Derived byte intervals mapped to original byte intervals. Inserted text has no source position.
    segments: Vec<(Range<usize>, Option<Range<usize>>)>,
}
impl Derived {
    pub fn original_byte(&self, derived: usize) -> Option<usize> {
        for (dst, src) in &self.segments {
            if dst.contains(&derived) {
                let src = src.as_ref()?;
                // A directed articulation anchors on its prefix. Only its start
                // maps to the original mark when the prefix is synthesized.
                return (dst.len() == src.len() || derived == dst.start)
                    .then_some(src.start + derived - dst.start);
            }
        }
        if derived == self.text.len() {
            return self
                .segments
                .last()
                .and_then(|(_, src)| src.as_ref().map(|r| r.end));
        }
        None
    }
}

/// Preserve direct source coordinates for compiler passes using an include wrapper.
pub(crate) fn unchanged(source: &str) -> Derived {
    Derived {
        text: source.into(),
        segments: vec![(0..source.len(), Some(0..source.len()))],
    }
}

pub(crate) const DEFAULT_VISUAL_LAYOUT: &str = r#"#(define (ossia-check-width staff)
   (let* ((sys (ly:grob-system staff))
          (right (cdr (ly:grob-extent staff sys X)))
          (width (ly:output-def-lookup (ly:grob-layout staff) 'line-width)))
     (when (> right (+ width (ly:staff-symbol-line-thickness staff)))
       (define (bound side)
         (ly:moment-main (ly:grob-property (ly:spanner-bound sys side) 'when)))
       (ly:message "ossia-overfull ~a ~a" (bound LEFT) (bound RIGHT)))))
\layout {
  \context { \Staff \override StaffSymbol.after-line-breaking = #ossia-check-width }
  \context {
    \Voice
    \override TupletNumber.avoid-slur = #'outside
    \override TupletNumber.slur-padding = #0.5
    \override TupletNumber.whiteout = ##t
  }
}"#;

pub(crate) fn derive(
    source: &str,
    format: RenderFormat,
    anchors: bool,
) -> Result<Derived, AppError> {
    derive_layout(source, format, anchors, "")
}

pub(crate) fn derive_layout(
    source: &str,
    format: RenderFormat,
    anchors: bool,
    reflow: &str,
) -> Result<Derived, AppError> {
    let tokens = scan(source);
    let mut edits = Vec::new();
    let omitted_score = match &tokens {
        Ok(tokens) => scores::omitted_score(tokens, format),
        Err(_) => None,
    };
    let preamble = source.len() - source.trim_start_matches('\u{feff}').len();
    if format != RenderFormat::Midi {
        edits.push(Edit {
            range: preamble..preamble,
            replacement: format!("{DEFAULT_VISUAL_LAYOUT}\n{reflow}"),
            maps_to_original: false,
        });
        for at in ossia_score::automatic_staccatos(source) {
            edits.push(Edit {
                range: at..at,
                replacement: r"-\tweak direction #ly:script-interface::calc-direction ".into(),
                maps_to_original: true,
            });
        }
    }
    if format == RenderFormat::Svg && anchors {
        edits.extend(interaction::edits(source, preamble));
    }
    if format != RenderFormat::Midi && ossia_score::is_jianpu_source(source) {
        let tokens = tokens.as_ref().map_err(|_| {
            AppError::unsupported("Jianpu requires source with an inspectable LilyPond structure")
        })?;
        let prohibited = tokens.windows(2).find_map(|pair| {
            if omitted_score
                .as_ref()
                .is_some_and(|range| range.contains(&pair[0].range.start))
            {
                return None;
            }
            let feature = match (pair[0].raw.as_str(), pair[1].raw.as_str()) {
                ("\\new" | "\\context", "TabStaff") => "the TabStaff context",
                ("\\new" | "\\context", "DrumStaff") => "the DrumStaff context",
                _ => return None,
            };
            Some((pair[0].range.start, feature))
        });
        if let Some((byte, feature)) = prohibited {
            return Err(AppError {
                code: ErrorCode::UnsupportedSource,
                message: format!("Jianpu layout does not support {feature}"),
                detail: SourceMap::new(source)
                    .position(byte)
                    .ok()
                    .map(|position| serde_json::json!({"position": position})),
            });
        }
        edits.push(Edit {
            range: preamble..preamble,
            replacement: format!(
                "#(define ossia-jianpu-svg {})\n{}\n",
                if format == RenderFormat::Svg && anchors {
                    "#t"
                } else {
                    "#f"
                },
                include_str!("jianpu.ily")
            ),
            maps_to_original: false,
        });
    }
    if let Ok(tokens) = &tokens {
        {
            let override_command = if anchors {
                "\\pointAndClickOff"
            } else {
                "\\pointAndClickOn"
            };
            for token in tokens.iter().filter(|t| t.raw == override_command) {
                // Whitespace preserves all original scalar and display-column offsets.
                edits.push(Edit {
                    range: token.range.clone(),
                    replacement: " ".repeat(token.range.len()),
                    maps_to_original: true,
                });
            }
        }
    } else if source.contains(if anchors {
        "\\pointAndClickOff"
    } else {
        "\\pointAndClickOn"
    }) {
        return Err(AppError::unsupported(
            "cannot safely override point-and-click in opaque source",
        ));
    }
    if matches!(format, RenderFormat::Svg | RenderFormat::Pdf)
        && !tokens
            .as_ref()
            .is_ok_and(|tokens| tokens.iter().any(|token| token.raw == "tagline"))
    {
        edits.push(Edit {
            range: source.len()..source.len(),
            replacement: "\n\\paper { tagline = ##f }\n".into(),
            maps_to_original: false,
        });
    }
    if format == RenderFormat::Midi {
        let tokens = tokens.map_err(scanner::ScanError::into_app_error)?;
        let tokens: Vec<_> = tokens
            .into_iter()
            .filter(|token| {
                !omitted_score
                    .as_ref()
                    .is_some_and(|range| range.contains(&token.range.start))
            })
            .collect();
        edits.extend(chord_name_edits(&tokens));
        let scores: Vec<_> = tokens
            .iter()
            .enumerate()
            .filter(|(_, t)| t.raw == "\\score")
            .collect();
        if tokens.iter().any(|t| {
            matches!(
                t.raw.as_str(),
                "\\book" | "\\bookpart" | "\\bookOutputName" | "\\bookOutputSuffix"
            )
        }) {
            return Err(AppError::unsupported(
                "playback does not support LilyPond \\book or \\bookpart structures",
            ));
        }
        if scores.len() != 1 {
            return Err(AppError::unsupported(
                "MIDI requires one unambiguous explicit score",
            ));
        }
        let start = scores[0].0 + 1;
        if tokens.get(start).map(|t| t.raw.as_str()) != Some("{") {
            return Err(AppError::unsupported("MIDI requires a literal score block"));
        }
        let mut depth = 0;
        let mut end = None;
        let mut midi = false;
        for (i, token) in tokens.iter().enumerate().skip(start) {
            if depth == 1 && token.raw == "\\midi" {
                if tokens.get(i + 1).map(|t| t.raw.as_str()) != Some("{") {
                    return Err(AppError::unsupported("MIDI block is not literal"));
                }
                midi = true;
            }
            if token.raw == "{" {
                depth += 1;
            }
            if token.raw == "}" {
                depth -= 1;
                if depth == 0 {
                    end = Some(token.range.start);
                    break;
                }
            }
        }
        let end = end.ok_or_else(|| AppError::unsupported("unbalanced score block"))?;
        if !midi {
            edits.push(Edit {
                range: end..end,
                replacement: "\n\\midi {}\n".into(),
                maps_to_original: false,
            });
        }
    }
    if let Some(range) = omitted_score {
        edits.retain(|edit| !(edit.range.start >= range.start && edit.range.end <= range.end));
        edits.push(Edit {
            range,
            replacement: String::new(),
            maps_to_original: false,
        });
    }
    edits.sort_by_key(|e| e.range.start);
    let mut text = String::new();
    let mut segments = Vec::new();
    let mut previous = 0;
    for edit in edits {
        if edit.range.start < previous {
            return Err(failure("source-map", "overlapping source derivations"));
        }
        let begin = text.len();
        text.push_str(&source[previous..edit.range.start]);
        segments.push((begin..text.len(), Some(previous..edit.range.start)));
        let begin = text.len();
        text.push_str(&edit.replacement);
        segments.push((
            begin..text.len(),
            edit.maps_to_original.then_some(edit.range.clone()),
        ));
        previous = edit.range.end;
    }
    let begin = text.len();
    text.push_str(&source[previous..]);
    segments.push((begin..text.len(), Some(previous..source.len())));
    Ok(Derived { text, segments })
}

fn chord_name_edits(tokens: &[Lexeme]) -> Vec<Edit> {
    let mut edits = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].raw != "ChordNames"
            || i == 0
            || !matches!(tokens[i - 1].raw.as_str(), "\\context" | "\\new")
        {
            i += 1;
            continue;
        }
        let start = i - 1;
        let mut open = i + 1;
        if tokens.get(open).map(|token| token.raw.as_str()) == Some("=") {
            open += 1;
            if tokens
                .get(open)
                .is_none_or(|token| !token.raw.starts_with('"'))
            {
                i += 1;
                continue;
            }
            open += 1;
        }
        if tokens.get(open).map(|token| token.raw.as_str()) == Some("\\with") {
            open += 1;
            let Some(close) = matching_brace(tokens, open) else {
                i += 1;
                continue;
            };
            open = close + 1;
        }
        let close = if tokens.get(open).map(|token| token.raw.as_str()) == Some("{") {
            let Some(close) = matching_brace(tokens, open) else {
                i += 1;
                continue;
            };
            close
        } else if let Some(name) = tokens
            .get(open)
            .and_then(|token| token.raw.strip_prefix('\\'))
        {
            if !tokens.windows(3).any(|assignment| {
                assignment[0].raw == name
                    && assignment[1].raw == "="
                    && matches!(assignment[2].raw.as_str(), "{" | "<<" | "\\chordmode")
            }) {
                i += 1;
                continue;
            }
            open
        } else {
            i += 1;
            continue;
        };
        edits.push(Edit {
            range: tokens[start].range.start..tokens[close].range.end,
            replacement: String::new(),
            maps_to_original: false,
        });
        i = close + 1;
    }
    edits
}

fn matching_brace(tokens: &[Lexeme], open: usize) -> Option<usize> {
    if tokens.get(open).map(|token| token.raw.as_str()) != Some("{") {
        return None;
    }
    let mut depth = 0;
    for (i, token) in tokens.iter().enumerate().skip(open) {
        match token.raw.as_str() {
            "{" => depth += 1,
            "}" => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

pub(crate) fn validate_render_structure(source: &str) -> Result<(), AppError> {
    if let Ok(tokens) = scan(source) {
        if tokens.iter().filter(|t| t.raw == "\\score").count() > 1
            || tokens.iter().filter(|t| t.raw == "\\book").count() > 1
            || tokens.iter().any(|t| t.raw == "\\bookpart")
        {
            return Err(AppError::unsupported(
                "multiple score/book outputs are not uniquely attributable",
            ));
        }
    }
    Ok(())
}

pub(crate) fn normalize_conversion(
    text: &str,
    scratch: &Path,
    format: InputFormat,
) -> Result<String, AppError> {
    // Converter input is always relative; remove absolute scratch prefixes if a tool still emits one.
    let text = text
        .replace(&scratch.to_string_lossy().to_string(), "<input>")
        .replace(&scratch.to_string_lossy().replace('\\', "/"), "<input>");
    if format != InputFormat::MusicXml {
        return Ok(text);
    }
    // musicxml2ly --midi creates a second score; activate its single-score template instead.
    let midi = regex::Regex::new(
        r"(?m)^([ \t]*)% To create MIDI output, uncomment the following line:\r?\n[ \t]*% (\\midi \{ \\tempo 4 = [0-9]+(?:\.[0-9]+)? \})[ \t]*\r?$",
    ).unwrap();
    if midi.captures_iter(&text).count() != 1 {
        return Err(AppError::unsupported(
            "unexpected musicxml2ly MIDI template",
        ));
    }
    let mut text = midi.replace(&text, "$1$2").into_owned();
    // musicxml2ly emits `\slashed` for slashed grace groups without a
    // following note, although LilyPond names that function `\slashedGrace`.
    let commands: Vec<_> = ossia_score::tokenize(&text)
        .into_iter()
        .filter(|token| token.raw == "\\slashed")
        .map(|token| token.byte_start..token.byte_end)
        .collect();
    for range in commands.into_iter().rev() {
        text.replace_range(range, "\\slashedGrace");
    }
    Ok(text)
}
