use crate::events::Event;
use ossia_score::SourceMap;
use ossia_types::{Diagnostic, Severity};

pub(super) struct Warnings<'a> {
    pub items: Vec<Diagnostic>,
    map: SourceMap<'a>,
}

impl<'a> Warnings<'a> {
    pub fn new(source: &'a str) -> Self {
        Self {
            items: Vec::new(),
            map: SourceMap::new(source),
        }
    }

    pub fn omit(&mut self, event: &Event, reason: &str) {
        self.report(event, &format!("Omitted {reason}"));
    }

    pub fn report(&mut self, event: &Event, message: &str) {
        let (location, position) = match event.position.as_slice() {
            [line, column] => {
                let col = column.saturating_add(1);
                (
                    format!("line {line}, column {col}"),
                    self.map
                        .display_byte(*line, col)
                        .and_then(|byte| self.map.position(byte).ok()),
                )
            }
            _ => (format!("tick {}", event.time), None),
        };
        self.items.push(Diagnostic {
            severity: Severity::Warning,
            message: format!("{message} (voice {}, {location})", event.id),
            raw_position: None,
            position,
        });
    }
}
