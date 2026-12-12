//! Emit hairpins in the playing voice so LilyPond interpolates velocities
//! between its explicit dynamics, including those attached to grace notes.
use super::*;
use crate::notation::Placement;
use crate::spanner::{Hairpin, SpannerKind};

#[derive(Clone, Default)]
pub(super) struct Events {
    before: String,
    delayed: Vec<(FloatType, String)>,
    stop: bool,
}

impl Events {
    fn add(&mut self, delay: FloatType, command: String) {
        if delay == 0.0 {
            self.before.push_str(&format!("<>{command} "));
        } else {
            self.delayed.push((delay, command));
        }
    }

    pub(super) fn start(&mut self, kind: SpannerKind, side: Option<Placement>, style: Hairpin) {
        let mut command = String::new();
        if let Some(rgb) = style.color {
            command.push_str(&format!("-\\tweak color \"#{rgb:06X}\" "));
        }
        if style.circled_tip {
            command.push_str("-\\tweak circled-tip ##t ");
        }
        if style.spread != 15.0 {
            // Hairpin.height is half the opening in staff spaces.
            command.push_str(&format!("-\\tweak height #{} ", style.spread / 20.0));
        }
        command.push(if side == Some(Placement::Above) {
            '^'
        } else {
            '_'
        });
        command.push_str(if kind == SpannerKind::Crescendo {
            "\\<"
        } else {
            "\\>"
        });
        self.add(style.start_delay, command)
    }

    pub(super) fn end(&mut self, style: Hairpin) {
        if let Some(delay) = style.stop_delay {
            self.add(delay, "\\!".into())
        } else {
            self.stop = true;
        }
    }

    pub(super) fn open(
        &self,
        converter: &mut Converter<'_>,
        duration: Option<&Duration>,
    ) -> Result<()> {
        if !self.before.is_empty() {
            let mark = converter.embedded(self.before.clone());
            converter.append_to_context(mark)?;
        }
        if !self.delayed.is_empty() {
            // A printed tuplet scales both the note and the parallel skip
            // created by \after. An inline duration multiplier scales only
            // the note, so its delay stays in sounding time.
            let scale = match duration {
                Some(d) if converter.tuplet_depth > 0 && d.quarter_length() > 0.0 => {
                    d.quarter_length_no_tuplets() / d.quarter_length()
                }
                _ => 1.0,
            };
            let mut prefix = String::new();
            for (delay, command) in &self.delayed {
                let length = scaled_duration(delay * scale)?;
                prefix.push_str(&format!("\\after {length} {command} "));
            }
            let mark = converter.embedded(format!("{prefix}{{ "));
            converter.append_to_context(mark)?;
        }
        Ok(())
    }

    pub(super) fn close(&self, converter: &mut Converter<'_>) -> Result<()> {
        if !self.delayed.is_empty() {
            let mark = converter.embedded("} ");
            converter.append_to_context(mark)?;
        }
        if self.stop {
            let mark = converter.embedded("<>\\! ");
            converter.append_to_context(mark)?;
        }
        Ok(())
    }
}
