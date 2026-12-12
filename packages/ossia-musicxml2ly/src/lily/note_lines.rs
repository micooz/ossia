//! Post-events for trills, slides and glissandi. All markup text is quoted.
use super::*;
use crate::expressions::OrnamentKind;
use crate::notation::Placement;
use crate::spanner::{NoteLine, Spanner, SpannerKind};

#[derive(Clone, Default)]
pub(super) struct Events {
    stop: bool,
    start: String,
    glissando: String,
    single: bool,
}

impl Events {
    pub(super) fn start(&mut self, span: &Spanner, style: NoteLine, single: bool) {
        let mut command = String::new();
        if let Some(rgb) = style.color {
            command.push_str(&format!("-\\tweak color \"#{rgb:06X}\" "));
        }
        if span.kind() == SpannerKind::Glissando {
            let line = match span.line_type() {
                Some("wavy") => "zigzag",
                Some("dashed") => "dashed-line",
                Some("dotted") => "dotted-line",
                _ => "line",
            };
            command.push_str(&format!("-\\tweak style #'{line} "));
            if let Some(label) = span.glissando.as_ref().and_then(|g| g.label.as_deref()) {
                command.push_str(&format!(
                    "-\\tweak bound-details.left.text \\markup \\small \\italic {} ",
                    string_literal(label)
                ));
            }
            command.push_str("\\glissando ");
            self.glissando = command;
        } else {
            if !style.trill_mark {
                command.push_str("-\\tweak bound-details.left.text ##f ");
            } else if style.trill_color.is_some() || style.color.is_some() {
                let rgb = style.trill_color.unwrap_or_default();
                command.push_str(&format!("-\\tweak bound-details.left.text \\markup \\with-color \"#{rgb:06X}\" \\musicglyph \"scripts.trill\" "));
            }
            if span.placement() == Some(Placement::Below) {
                command.push('_');
            }
            command.push_str("\\startTrillSpan ");
            self.start = command;
            self.single = single;
        }
    }

    pub(super) fn stop(&mut self) {
        self.stop = true;
    }

    pub(super) fn prepare(&self, written: &mut StreamElement) {
        if !self.start.is_empty() {
            // The spanner carries the trill glyph. Retain a standalone trill
            // when a malformed or unsupported span was left out at import.
            let marks = match written {
                StreamElement::Note(n) => Some(n.expressions_mut()),
                StreamElement::Chord(c) => Some(c.expressions_mut()),
                StreamElement::Unpitched(n) => Some(n.written_mut().expressions_mut()),
                StreamElement::PercussionChord(c) => Some(c.written_mut().expressions_mut()),
                _ => None,
            };
            if let Some(marks) = marks {
                marks.retain(
                    |e| !matches!(e, Expression::Ornament(o) if o.kind() == OrnamentKind::Trill),
                );
            }
        }
    }

    pub(super) fn append(&self, converter: &mut Converter<'_>) -> Result<()> {
        for command in [
            if self.stop { "\\stopTrillSpan " } else { "" },
            self.start.as_str(),
            self.glissando.as_str(),
            if self.single {
                "<>\\stopTrillSpan "
            } else {
                ""
            },
        ] {
            if !command.is_empty() {
                let event = converter.embedded(command);
                converter.append_to_context(event)?;
            }
        }
        Ok(())
    }
}
