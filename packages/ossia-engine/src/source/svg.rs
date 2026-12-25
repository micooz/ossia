use super::{interaction, Derived};
use crate::io_error;
use ossia_score::SourceMap;
use ossia_types::{AppError, ErrorCode};

/// Share source indexes across all pages of one render.
pub(crate) fn svg_normalizer<'a>(
    derived: &'a Derived,
    original: &'a str,
) -> impl Fn(&str) -> Result<String, AppError> + 'a {
    let links = regex::Regex::new(r"^textedit://(.+):([0-9]+):([0-9]+):([0-9]+)$").unwrap();
    let derived_map = SourceMap::new(&derived.text);
    let original_map = SourceMap::new(original);
    let source_index = ossia_score::ElementSourceIndex::new(original);
    move |svg| {
        let input = normalize_svg_colors(svg)?;
        use quick_xml::{
            events::{BytesStart, Event},
            Reader, Writer,
        };
        let mut overflow = ossia_score::overfull_page(&input, &derived_map);
        let mut reader = Reader::from_str(&input);
        let mut writer = Writer::new(Vec::new());
        loop {
            let event = match reader.read_event() {
                Ok(event) => event,
                Err(error) => {
                    return Err(AppError {
                        code: ErrorCode::InvalidInput,
                        message: "engine produced malformed SVG".into(),
                        detail: Some(serde_json::json!({
                            "error": error.to_string(),
                            "position": reader.buffer_position(),
                        })),
                    });
                }
            };
            match event {
                Event::Start(e) | Event::Empty(e) => {
                    let empty = input
                        .as_bytes()
                        .get(reader.buffer_position().saturating_sub(2) as usize)
                        == Some(&b'/');
                    let name = e.name().as_ref().to_owned();
                    let mut node = BytesStart::new(name);
                    let mut attrs = Vec::new();
                    for attr in e.attributes() {
                        let attr =
                            attr.map_err(|_| AppError::invalid("malformed SVG attribute"))?;
                        let key = attr.key.as_ref().to_owned();
                        let mut value = attr
                            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                            .map_err(|_| AppError::invalid("malformed SVG attribute"))?
                            .into_owned();
                        if matches!(key.as_str(), "href" | "xlink:href")
                            && (value.starts_with("ossia:") || value.starts_with("ossia-hit:"))
                        {
                            attrs.extend(
                                interaction::attributes(
                                    &value,
                                    derived,
                                    &original_map,
                                    &derived_map,
                                    &source_index,
                                )
                                .ok_or_else(|| {
                                    AppError::invalid("invalid interactive SVG origin")
                                })?,
                            );
                            continue;
                        }
                        if matches!(key.as_str(), "href" | "xlink:href")
                            && value.starts_with("textedit://")
                        {
                            let mut normalized = None;
                            if let Some(c) = links.captures(&value) {
                                let file = c[1].replace('\\', "/");
                                if file.rsplit('/').next() == Some("score.ly") {
                                    if let (Ok(line), Ok(char_offset)) =
                                        (c[2].parse(), c[3].parse())
                                    {
                                        if let Some(byte) = derived_map
                                            .anchor_byte(line, char_offset)
                                            .and_then(|b| derived.original_byte(b))
                                        {
                                            if let Ok(p) = original_map.position(byte) {
                                                let line_start = original[..byte]
                                                    .rfind('\n')
                                                    .map_or(0, |b| b + 1);
                                                let display = original[line_start..byte]
                                                    .chars()
                                                    .fold(1, |n, c| {
                                                        if c == '\t' {
                                                            n + 8 - (n - 1) % 8
                                                        } else {
                                                            n + 1
                                                        }
                                                    });
                                                normalized = Some(format!(
                                                    "textedit://score.ly:{}:{}:{}",
                                                    p.line,
                                                    p.column - 1,
                                                    display
                                                ));
                                            }
                                        }
                                    }
                                }
                            }
                            // Standard-library and inserted-text anchors must not point into user source.
                            let Some(link) = normalized else {
                                continue;
                            };
                            value = link;
                        }
                        attrs.push((key, value));
                    }
                    if e.name().as_ref() == "svg" {
                        if let Some((paper, bounds)) = overflow.take() {
                            expand_page(&mut attrs, paper, bounds);
                        }
                    }
                    for (key, value) in &attrs {
                        node.push_attribute((key.as_str(), value.as_str()));
                    }
                    writer
                        .write_event(if empty {
                            Event::Empty(node)
                        } else {
                            Event::Start(node)
                        })
                        .map_err(io_error)?;
                }
                Event::Eof => break,
                other => writer.write_event(other).map_err(io_error)?,
            }
        }
        String::from_utf8(writer.into_inner())
            .map_err(|_| AppError::new(ErrorCode::InvalidEncoding, "SVG is not UTF-8"))
    }
}

// Preserve the physical scale of LilyPond's millimeter-sized paper as
// well as the coordinates shared by the page, hits and playhead.
fn expand_page(
    attrs: &mut [(String, String)],
    paper: ossia_score::BBox,
    bounds: ossia_score::BBox,
) {
    let width = bounds.x1 - bounds.x0;
    let height = bounds.y1 - bounds.y0;
    for (key, value) in attrs {
        let scale = match key.as_str() {
            "viewBox" => {
                *value = format!("{} {} {width} {height}", bounds.x0, bounds.y0);
                continue;
            }
            "width" => width / (paper.x1 - paper.x0),
            "height" => height / (paper.y1 - paper.y0),
            _ => continue,
        };
        if scale != 1. {
            if let Some(mm) = value.strip_suffix("mm").and_then(|v| v.parse::<f64>().ok()) {
                *value = format!("{}mm", mm * scale);
            }
        }
    }
}

/// Rewrite CSS color functions that SVG rasterizers reject, such as LilyPond's
/// percentage alpha (`rgba(100%, 100%, 100%, 100.0000%)`).
pub(crate) fn normalize_svg_colors(svg: &str) -> Result<String, AppError> {
    use quick_xml::{events::Event, Reader, Writer};
    let mut reader = Reader::from_str(svg);
    let mut writer = Writer::new(Vec::new());
    loop {
        let event = match reader.read_event() {
            Ok(event) => event,
            Err(error) => {
                return Err(AppError {
                    code: ErrorCode::InvalidInput,
                    message: "engine produced malformed SVG".into(),
                    detail: Some(serde_json::json!({
                        "error": error.to_string(),
                        "position": reader.buffer_position(),
                    })),
                });
            }
        };
        match event {
            Event::Start(element) => write_color_element(&mut writer, &element, false)?,
            Event::Empty(element) => write_color_element(&mut writer, &element, true)?,
            Event::Eof => break,
            other => writer.write_event(other).map_err(io_error)?,
        }
    }
    String::from_utf8(writer.into_inner())
        .map_err(|_| AppError::new(ErrorCode::InvalidEncoding, "SVG is not UTF-8"))
}

fn write_color_element(
    writer: &mut quick_xml::Writer<Vec<u8>>,
    element: &quick_xml::events::BytesStart<'_>,
    empty: bool,
) -> Result<(), AppError> {
    use quick_xml::events::{BytesStart, Event};
    let mut node = BytesStart::new(element.name().as_ref().to_owned());
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|_| AppError::invalid("malformed SVG attribute"))?;
        let key = attribute.key.as_ref().to_owned();
        let mut value = attribute
            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
            .map_err(|_| AppError::invalid("malformed SVG attribute"))?
            .into_owned();
        if matches!(
            key.as_str(),
            "color" | "fill" | "stroke" | "stop-color" | "flood-color" | "lighting-color"
        ) {
            if let Some(normalized) = normalize_color_value(&value) {
                value = normalized;
            }
        }
        node.push_attribute((key.as_str(), value.as_str()));
    }
    writer
        .write_event(if empty {
            Event::Empty(node)
        } else {
            Event::Start(node)
        })
        .map_err(io_error)
}

/// Normalize a percentage alpha channel to the numeric form understood by SVG
/// rasterizers. Returns `None` for values that already parse.
fn normalize_color_value(value: &str) -> Option<String> {
    let open = value.find('(')?;
    let function = value[..open].trim();
    if !function.eq_ignore_ascii_case("rgb") && !function.eq_ignore_ascii_case("rgba") {
        return None;
    }
    let inner = value[open + 1..].trim().strip_suffix(')')?.trim();
    let separated = inner.replace('/', " ");
    let parts = separated
        .split(|c: char| c == ',' || c.is_ascii_whitespace())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    if parts.len() != 4 {
        return None;
    }
    let percent = parts[3].strip_suffix('%')?.parse::<f64>().ok()?;
    if !percent.is_finite() {
        return None;
    }
    let alpha = (percent / 100.0).clamp(0.0, 1.0);
    Some(format!(
        "rgba({}, {}, {}, {})",
        parts[0],
        parts[1],
        parts[2],
        format_alpha(alpha)
    ))
}

fn format_alpha(alpha: f64) -> String {
    format!("{alpha:.4}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

#[cfg(test)]
#[path = "../../tests/source/svg.rs"]
mod tests;
