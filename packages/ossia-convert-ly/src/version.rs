use ossia_score::{Mode, TokenKind};
use std::ops::Range;

/// Read consistent top-level three-part declarations, ignoring comments and strings.
pub fn declared_version(source: &str) -> Result<([u32; 3], String), String> {
    inspect(source, |_| {})
}

pub(super) fn update(source: &mut String, version: &str) -> Result<(), String> {
    let mut ranges = vec![];
    inspect(source, |range| ranges.push(range))?;
    for range in ranges.into_iter().rev() {
        source.replace_range(range, version);
    }
    Ok(())
}

fn inspect(
    source: &str,
    mut record: impl FnMut(Range<usize>),
) -> Result<([u32; 3], String), String> {
    let mut tokens = ossia_score::tokenize(source)
        .into_iter()
        .filter(|t| !matches!(t.kind, TokenKind::Ws | TokenKind::Comment));
    let mut found = None;
    while let Some(t) = tokens.next() {
        if t.mode != Mode::Top || t.kind != TokenKind::Cmd || t.raw != "\\version" {
            continue;
        }
        let v = tokens
            .next()
            .filter(|t| t.kind == TokenKind::String)
            .ok_or("Invalid LilyPond version declaration. Use a quoted three-part version.")?;
        let value = &v.raw[1..v.raw.len() - 1];
        let mut parts = value.split('.');
        let mut version = [0; 3];
        for part in &mut version {
            *part = parts.next()
                .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| {
                    format!("Invalid LilyPond version {value}. Use a three-part version such as 2.24.0.")
                })?;
        }
        if parts.next().is_some() {
            return Err(format!("Invalid LilyPond version {value}."));
        }
        if found.as_ref().is_some_and(|(prior, _)| *prior != version) {
            return Err(
                "Conflicting LilyPond version declarations. Provide one consistent version.".into(),
            );
        }
        record(v.byte_start + 1..v.byte_end - 1);
        found = Some((version, value.to_owned()));
    }
    found.ok_or_else(|| {
        "Missing LilyPond version declaration. Check the source version and add a valid \\version declaration.".into()
    })
}
