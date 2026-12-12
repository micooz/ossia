//! Render figures in parallel with the music, leaving the note cursor untouched.
use super::{Result, Stream, StreamElement, scaled_duration};

fn alteration(value: &str) -> &'static str {
    match value {
        "sharp" | "plus" => "+",
        "flat" => "-",
        "natural" => "!",
        "double-sharp" | "sharp-sharp" => "++",
        "flat-flat" | "double-flat" => "--",
        "slash" => "/",
        "backslash" => "\\",
        _ => "",
    }
}

pub(super) fn track(measure: &Stream) -> Result<Option<String>> {
    let mut figures = measure
        .events()
        .iter()
        .filter_map(|event| {
            if let StreamElement::FiguredBass {
                figures,
                brackets,
                length,
            } = event.element()
            {
                Some((event.offset(), figures, *brackets, *length))
            } else {
                None
            }
        })
        .peekable();
    let mut cursor = 0.0;
    let mut track = String::new();
    let end = measure.end_offset();
    while let Some((at, group, brackets, length)) = figures.next() {
        let next = figures.peek().map_or(end, |entry| entry.0);
        let duration = length.unwrap_or(next - at).min(next - at);
        if duration <= 0.0 || group.is_empty() {
            continue;
        }
        if at > cursor + 1e-9 {
            track.push_str(&format!("s{} ", scaled_duration(at - cursor)?));
        }
        let symbols = group
            .iter()
            .map(|figure| {
                let number = figure
                    .number
                    .map_or_else(|| "_".to_string(), |n| n.to_string());
                format!(
                    "{number}{}{}",
                    alteration(&figure.prefix),
                    alteration(&figure.suffix)
                )
            })
            .collect::<Vec<_>>()
            .join(" ");
        let symbols = if brackets {
            format!("[{symbols}]")
        } else {
            symbols
        };
        track.push_str(&format!("<{symbols}>{} ", scaled_duration(duration)?));
        cursor = at + duration;
    }
    Ok((!track.is_empty()).then_some(track))
}
