use crate::{source, ErrorCode, RenderFormat};

#[test]
fn svg_links_map_original_unicode_and_never_map_library_files() {
    let original = "\\pointAndClickOff\r\n\\score { { \\mark \\markup { \"中文😀\" }\tc'1 } }\r\n";
    let derived = source::derive(original, RenderFormat::Midi, true).unwrap();
    let byte = derived.text.find("c'1").unwrap();
    let p = ossia_score::SourceMap::new(&derived.text)
        .position(byte)
        .unwrap();
    let start = derived.text[..byte].rfind('\n').unwrap() + 1;
    let column = derived.text[start..byte].chars().fold(1, |n, c| {
        if c == '\t' {
            n + 8 - (n - 1) % 8
        } else {
            n + 1
        }
    });
    let svg = format!("<svg xmlns:xlink='http://www.w3.org/1999/xlink'><a xlink:href='textedit:///private/tmp/job/score.ly:{}:{}:{}'><text>A &amp; B</text></a><a xlink:href='textedit:///engine/english.ly:1:0:1'/></svg>",p.line,p.column-1,column);
    let normalized = source::svg_normalizer(&derived, original)(&svg).unwrap();
    assert!(normalized.contains(&format!(
        "textedit://score.ly:{}:{}:{}",
        p.line,
        p.column - 1,
        column
    )));
    assert!(!normalized.contains("/private/tmp") && !normalized.contains("english.ly"));
}

#[test]
fn svg_percentage_alpha_is_normalized_without_rewriting_other_content() {
    let original = "\\score { { c'1 } }\n";
    let derived = source::derive(original, RenderFormat::Svg, true).unwrap();
    let svg = r#"<svg><g color="rgba(100%, 100%, 100%, 100.0000%)"><rect fill="rgb(100% 100% 100% / 50%)"/><rect fill="rgba(255, 255, 255, 1)"/></g><text>rgba(1, 2, 3, 50%)</text></svg>"#;
    let normalized = source::svg_normalizer(&derived, original)(svg).unwrap();
    assert!(normalized.contains(r#"color="rgba(100%, 100%, 100%, 1)""#));
    assert!(normalized.contains(r#"fill="rgba(100%, 100%, 100%, 0.5)""#));
    assert!(normalized.contains(r#"fill="rgba(255, 255, 255, 1)""#));
    assert!(normalized.contains("rgba(1, 2, 3, 50%)"));
}

#[test]
fn malformed_svg_reports_parser_position() {
    let original = "\\score { { c'1 } }\n";
    let derived = source::derive(original, RenderFormat::Svg, true).unwrap();
    let error = source::svg_normalizer(&derived, original)("<svg><g></a></svg>").unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidInput);
    assert_eq!(error.message, "engine produced malformed SVG");
    let detail = error.detail.unwrap();
    assert!(detail["position"].is_number());
    assert!(detail["error"]
        .as_str()
        .is_some_and(|error| !error.is_empty()));
}

#[test]
fn interactive_note_metadata_preserves_pitch_and_musical_moments() {
    let original = "\\score { { c'4 } }\n";
    let derived = source::derive(original, RenderFormat::Svg, true).unwrap();
    let svg = r#"<svg><a href="ossia:NoteHead:0:-1:-1:head::related:60.5,3,16,-1,8"><path d="M0 0h1v1h-1z"/></a></svg>"#;
    let normalized = source::svg_normalizer(&derived, original)(svg).unwrap();
    assert!(normalized.contains(r#"data-ossia-note="60.5,3,16,-1,8""#));
    assert!(normalized.contains(r#"data-ossia-id="head""#));
    assert!(normalized.contains(r#"data-ossia-related="related""#));
}

#[test]
fn interactive_rest_metadata_preserves_start_and_duration() {
    let original = "\\score { { r1 } }\n";
    let derived = source::derive(original, RenderFormat::Svg, true).unwrap();
    let svg =
        r#"<svg><a href="ossia:Rest:0:-1:-1:rest::::5,1,1,1"><path d="M0 0h1v1h-1z"/></a></svg>"#;
    let normalized = source::svg_normalizer(&derived, original)(svg).unwrap();
    assert!(normalized.contains(r#"data-ossia-timing="5,1,1,1""#));
    assert!(!normalized.contains("data-ossia-note="));
}

#[test]
fn overfull_staff_expands_the_svg_without_rescaling_its_coordinates() {
    let original = "\\score { { c'1 } }";
    let derived = source::derive(original, RenderFormat::Svg, true).unwrap();
    let normalize = source::svg_normalizer(&derived, original);
    let svg = r#"<svg width="200mm" height="300mm" viewBox="0 0 100 150"><g transform="translate(10, 5)"><line x1="0" x2="120" y1="0" y2="0"/><line x1="0" x2="120" y1="1" y2="1"/><line x1="0" x2="120" y1="2" y2="2"/></g></svg>"#;
    let normal = svg.replace("120", "80");
    assert_eq!(normalize(&normal).unwrap(), normal);
    let wide = normalize(svg).unwrap();
    assert!(wide.contains(r#"viewBox="0 0 131 150""#), "{wide}");
    assert!(wide.contains(r#"width="262mm""#));
    assert_eq!(normalize(&wide).unwrap(), wide);
}
