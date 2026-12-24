use super::*;

#[path = "conversion/diagnostics.rs"]
mod diagnostics;
#[path = "conversion/directions.rs"]
mod directions;
#[path = "conversion/graces.rs"]
mod graces;
#[path = "conversion/hairpins.rs"]
mod hairpins;
#[path = "conversion/instruments.rs"]
mod instruments;
#[path = "conversion/lyrics_and_figures.rs"]
mod lyrics_and_figures;
#[path = "conversion/note_lines.rs"]
mod note_lines;
#[path = "conversion/octave_lines.rs"]
mod octave_lines;
#[path = "conversion/rhythm.rs"]
mod rhythm;

fn convert_part(measures: &str) -> String {
    let xml = format!(
        r#"<score-partwise><part-list><score-part id="P1"><part-name>Music</part-name></score-part></part-list>
        <part id="P1">{measures}</part></score-partwise>"#
    );
    convert(&xml, Options::default())
        .unwrap()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
